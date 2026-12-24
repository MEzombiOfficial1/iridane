use std::ffi::c_void;
use windows::core::{s, w, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type Device = *mut c_void;

pub struct Graphics {
    device: Device,
    heat: unsafe extern "C" fn(Device, u32, *mut u32) -> i32,
    usage: unsafe extern "C" fn(Device, *mut [u32; 2]) -> i32,
}

unsafe fn find<T>(library: HMODULE, name: PCSTR) -> Option<T> {
    GetProcAddress(library, name).map(|f| std::mem::transmute_copy(&f))
}

impl Graphics {
    pub fn open() -> Option<Self> {
        unsafe {
            let library = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let begin: unsafe extern "C" fn() -> i32 = find(library, s!("nvmlInit_v2"))?;
            let pick: unsafe extern "C" fn(u32, *mut Device) -> i32 = find(library, s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let mut device = std::ptr::null_mut();
            if begin() != 0 || pick(0, &mut device) != 0 {
                return None;
            }
            Some(Self { device, heat: find(library, s!("nvmlDeviceGetTemperature"))?, usage: find(library, s!("nvmlDeviceGetUtilizationRates"))? })
        }
    }

    pub fn read(&self) -> Option<(f32, f32)> {
        let (mut heat, mut usage) = (0, [0; 2]);
        let good = unsafe { (self.usage)(self.device, &mut usage) == 0 && (self.heat)(self.device, 0, &mut heat) == 0 };
        good.then_some((usage[0] as f32 / 100., heat as f32))
    }
}
