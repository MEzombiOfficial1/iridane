use std::ffi::c_void;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION};
use windows::Win32::System::IO::DeviceIoControl;

const DRIVES: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Processor,
    Graphics,
    Drive,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub part: Part,
    pub name: String,
    pub heat: f32,
}

fn real(heat: f32) -> bool {
    heat > 1. && heat < 130.
}

fn shared(name: PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let mapping = OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?;
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        let mut copy = None;
        if !view.Value.is_null() {
            let mut region = MEMORY_BASIC_INFORMATION::default();
            if VirtualQuery(Some(view.Value), &mut region, size_of_val(&region)) > 0 {
                copy = Some(std::slice::from_raw_parts(view.Value as *const u8, region.RegionSize).to_vec());
            }
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(mapping);
        copy
    }
}

fn number(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn label(data: &[u8]) -> String {
    data.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

fn afterburner(data: &[u8]) -> Option<f32> {
    if number(data, 0)? != u32::from_be_bytes(*b"MAHM") {
        return None;
    }
    let (from, count, size) = (number(data, 8)? as usize, number(data, 12)? as usize, number(data, 16)? as usize);
    (0..count.min(512)).find_map(|n| {
        let entry = data.get(from + n * size..)?;
        let heat = f32::from_bits(number(entry, 1300)?);
        (label(entry.get(..260)?) == "CPU temperature" && real(heat)).then_some(heat)
    })
}

fn core_temp(data: &[u8]) -> Option<f32> {
    let count = number(data, 1536)?.checked_mul(number(data, 1540)?)?.min(256) as usize;
    let (fahrenheit, below) = (*data.get(2684)? != 0, *data.get(2685)? != 0);
    let limit = number(data, 1024)? as f32;
    let cores = (0..count).filter_map(|n| Some(f32::from_bits(number(data, 1544 + n * 4)?)));
    let heat = cores.map(|t| if below { limit - t } else { t }).map(|t| if fahrenheit { (t - 32.) / 1.8 } else { t }).fold(0., f32::max);
    real(heat).then_some(heat)
}

fn hwinfo(data: &[u8]) -> Option<f32> {
    let (from, size, count) = (number(data, 32)? as usize, number(data, 36)? as usize, number(data, 40)? as usize);
    let entries = (0..count.min(4096)).filter_map(|n| {
        let entry = data.get(from + n * size..)?;
        let heat = f64::from_le_bytes(entry.get(284..292)?.try_into().ok()?) as f32;
        (number(entry, 0)? == 1 && real(heat)).then(|| (label(&entry[12..140]), heat))
    });
    let entries: Vec<_> = entries.collect();
    ["CPU (Tctl/Tdie)", "CPU Package", "CPU Die (average)", "CPU"].iter().find_map(|name| entries.iter().find(|e| e.0 == *name).map(|e| e.1))
}

fn processor() -> Option<f32> {
    shared(w!("Global\\HWiNFO_SENS_SM2"))
        .and_then(|d| hwinfo(&d))
        .or_else(|| shared(w!("CoreTempMappingObjectEx")).and_then(|d| core_temp(&d)))
        .or_else(|| shared(w!("MAHMSharedMemory")).and_then(|d| afterburner(&d)))
}

unsafe fn query<T>(adapter: u32, kind: KMTQUERYADAPTERINFOTYPE, value: &mut T) -> bool {
    let mut ask = D3DKMT_QUERYADAPTERINFO { hAdapter: adapter, Type: kind, pPrivateDriverData: value as *mut T as *mut c_void, PrivateDriverDataSize: size_of::<T>() as u32 };
    D3DKMTQueryAdapterInfo(&mut ask).is_ok()
}

pub fn graphics() -> Vec<Reading> {
    let mut list = [D3DKMT_ADAPTERINFO::default(); 16];
    let mut found = D3DKMT_ENUMADAPTERS2 { NumAdapters: list.len() as u32, pAdapters: list.as_mut_ptr() };
    if unsafe { D3DKMTEnumAdapters2(&mut found) }.is_err() {
        return vec![];
    }
    let mut seen: Vec<LUID> = vec![];
    let mut readings = vec![];
    for adapter in &list[..found.NumAdapters as usize] {
        let mut now = D3DKMT_ADAPTER_PERFDATA::default();
        let mut about = D3DKMT_ADAPTERREGISTRYINFO::default();
        unsafe {
            let heat = if query(adapter.hAdapter, KMTQAITYPE_ADAPTERPERFDATA, &mut now) { now.Temperature as f32 / 10. } else { 0. };
            if real(heat) && !seen.contains(&adapter.AdapterLuid) {
                query(adapter.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut about);
                let name = PWSTR(about.AdapterString.as_mut_ptr()).to_string().unwrap_or_default();
                readings.push(Reading { part: Part::Graphics, name, heat });
                seen.push(adapter.AdapterLuid);
            }
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter.hAdapter });
        }
    }
    readings
}

fn property(drive: HANDLE, id: STORAGE_PROPERTY_ID) -> Option<Vec<u8>> {
    let ask = STORAGE_PROPERTY_QUERY { PropertyId: id, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
    let mut answer = vec![0_u8; 1024];
    let mut size = 0;
    unsafe { DeviceIoControl(drive, IOCTL_STORAGE_QUERY_PROPERTY, Some(&ask as *const _ as *const c_void), size_of_val(&ask) as u32, Some(answer.as_mut_ptr() as *mut c_void), 1024, Some(&mut size), None) }.ok()?;
    answer.truncate(size as usize);
    Some(answer)
}

fn drive(index: u32) -> Option<Reading> {
    let path: Vec<u16> = format!("\\\\.\\PhysicalDrive{index}\0").encode_utf16().collect();
    let drive = unsafe { CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()?;
    let (heat, about) = (property(drive, StorageDeviceTemperatureProperty), property(drive, StorageDeviceProperty));
    let _ = unsafe { CloseHandle(drive) };
    let heat = heat?;
    let count = u16::from_le_bytes(heat.get(12..14)?.try_into().ok()?);
    let heat = i16::from_le_bytes(heat.get(26..28)?.try_into().ok()?) as f32;
    let name = about.and_then(|a| a.get(number(&a, 16)? as usize..).map(label)).unwrap_or_default();
    (count > 0 && real(heat)).then(|| Reading { part: Part::Drive, name: name.trim().into(), heat })
}

pub fn read() -> Vec<Reading> {
    let processor = processor().map(|heat| Reading { part: Part::Processor, name: "CPU".into(), heat });
    processor.into_iter().chain(graphics()).chain((0..DRIVES).filter_map(drive)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(data: &mut [u8], at: usize, value: &[u8]) {
        data[at..at + value.len()].copy_from_slice(value);
    }

    #[test]
    fn afterburner_gives_the_processor() {
        let mut data = vec![0; 32 + 1324 * 2];
        for (at, value) in [(0, 0x4d41484d_u32), (8, 32), (12, 2), (16, 1324)] {
            write(&mut data, at, &value.to_le_bytes());
        }
        for (n, name, heat) in [(0, "GPU temperature", 50_f32), (1, "CPU temperature", 61.5)] {
            write(&mut data, 32 + n * 1324, name.as_bytes());
            write(&mut data, 32 + n * 1324 + 1300, &heat.to_le_bytes());
        }
        assert_eq!(afterburner(&data), Some(61.5));
        assert_eq!(afterburner(&data[..40]), None);
    }

    #[test]
    fn core_temp_picks_the_hottest_core() {
        let mut data = vec![0; 2700];
        write(&mut data, 1024, &95_u32.to_le_bytes());
        write(&mut data, 1536, &2_u32.to_le_bytes());
        write(&mut data, 1540, &1_u32.to_le_bytes());
        write(&mut data, 1544, &40_f32.to_le_bytes());
        write(&mut data, 1548, &52_f32.to_le_bytes());
        assert_eq!(core_temp(&data), Some(52.));
        data[2685] = 1;
        assert_eq!(core_temp(&data), Some(55.));
    }

    #[test]
    fn hwinfo_prefers_the_real_die_heat() {
        let mut data = vec![0; 48 + 460 * 2];
        for (at, value) in [(32, 48_u32), (36, 460), (40, 2)] {
            write(&mut data, at, &value.to_le_bytes());
        }
        for (n, name, heat) in [(0, "CPU", 44_f64), (1, "CPU (Tctl/Tdie)", 58.)] {
            write(&mut data, 48 + n * 460, &1_u32.to_le_bytes());
            write(&mut data, 48 + n * 460 + 12, name.as_bytes());
            write(&mut data, 48 + n * 460 + 284, &heat.to_le_bytes());
        }
        assert_eq!(hwinfo(&data), Some(58.));
    }
}
