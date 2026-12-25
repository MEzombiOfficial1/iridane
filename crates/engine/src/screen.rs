use crate::eye::Color;
use std::time::Duration;
use windows::core::{Interface, Result};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

const REST: u32 = 5;

struct Copy {
    small: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    readable: ID3D11Texture2D,
    width: usize,
    height: usize,
    level: u32,
    format: DXGI_FORMAT,
}

pub struct Screen {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: IDXGIOutputDuplication,
    copy: Option<Copy>,
    linear: [f32; 256],
    pub pixels: Vec<Color>,
    pub size: (usize, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub place: [f32; 4],
}

fn text(wide: &[u16]) -> String {
    String::from_utf16_lossy(&wide[..wide.iter().position(|c| *c == 0).unwrap_or(wide.len())])
}

unsafe fn names() -> Vec<(String, String)> {
    let (mut paths, mut modes) = (0, 0);
    if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != ERROR_SUCCESS {
        return vec![];
    }
    let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
    let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
    if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None) != ERROR_SUCCESS {
        return vec![];
    }
    path.truncate(paths as usize);
    path.iter()
        .filter_map(|p| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&source) as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&target) as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
            let known = DisplayConfigGetDeviceInfo(&mut source.header) == 0 && DisplayConfigGetDeviceInfo(&mut target.header) == 0;
            known.then(|| (text(&source.viewGdiDeviceName), text(&target.monitorFriendlyDeviceName)))
        })
        .collect()
}

pub fn monitors() -> Vec<Monitor> {
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return vec![] };
        let names = names();
        outputs(&factory)
            .into_iter()
            .enumerate()
            .map(|(at, (.., shape))| {
                let known = names.iter().find(|n| n.0 == text(&shape.DeviceName) && !n.1.is_empty());
                let RECT { left, top, right, bottom } = shape.DesktopCoordinates;
                Monitor { name: known.map_or(format!("Monitor {}", at + 1), |n| n.1.clone()), place: [left, top, right - left, bottom - top].map(|v| v as f32) }
            })
            .collect()
    }
}

unsafe fn outputs(factory: &IDXGIFactory1) -> Vec<(IDXGIAdapter1, IDXGIOutput, DXGI_OUTPUT_DESC)> {
    let mut list = vec![];
    for a in 0.. {
        let Ok(adapter) = factory.EnumAdapters1(a) else { break };
        for o in 0.. {
            let Ok(output) = adapter.EnumOutputs(o) else { break };
            if let Ok(shape) = output.GetDesc() {
                if shape.AttachedToDesktop.as_bool() {
                    list.push((adapter.clone(), output, shape));
                }
            }
        }
    }
    list.sort_by_key(|(.., shape)| {
        let RECT { left, top, .. } = shape.DesktopCoordinates;
        ((left, top) != (0, 0), left, top)
    });
    list
}

fn half(value: u16) -> f32 {
    let (exponent, fraction) = ((value >> 10 & 31) as i32, (value & 1023) as f32);
    let size = if exponent == 0 { fraction / 1024. * 2f32.powi(-14) } else { (1. + fraction / 1024.) * 2f32.powi(exponent - 15) };
    if value >> 15 == 1 { 0. } else { size.min(8.) }
}

impl Screen {
    pub fn open(monitor: usize) -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut list = outputs(&factory);
            if list.is_empty() {
                return Err(DXGI_ERROR_NOT_FOUND.into());
            }
            let (adapter, output, _) = list.swap_remove(monitor.min(list.len() - 1));
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (device.unwrap(), context.unwrap());
            let duplication = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
            Ok(Self { device, context, duplication, copy: None, linear: std::array::from_fn(|i| (i as f32 / 255.).powf(2.2)), pixels: vec![], size: (0, 0) })
        }
    }

    unsafe fn prepare(&self, source: &ID3D11Texture2D) -> Result<Copy> {
        let mut shape = D3D11_TEXTURE2D_DESC::default();
        source.GetDesc(&mut shape);
        let levels = 32 - shape.Width.max(shape.Height).leading_zeros();
        let level = REST.min(levels - 1);
        let base = D3D11_TEXTURE2D_DESC {
            MipLevels: 0,
            ArraySize: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            ..shape
        };
        let (width, height) = ((shape.Width >> level).max(1), (shape.Height >> level).max(1));
        let staging = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..base };
        let (mut small, mut readable, mut view) = (None, None, None);
        self.device.CreateTexture2D(&base, None, Some(&mut small))?;
        self.device.CreateTexture2D(&staging, None, Some(&mut readable))?;
        let small = small.unwrap();
        self.device.CreateShaderResourceView(&small, None, Some(&mut view))?;
        Ok(Copy { small, view: view.unwrap(), readable: readable.unwrap(), width: width as usize, height: height as usize, level, format: shape.Format })
    }

    pub fn read(&mut self, wait: Duration) -> Result<bool> {
        unsafe {
            let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.duplication.AcquireNextFrame(wait.as_millis() as u32, &mut info, &mut resource) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                other => other?,
            }
            let done = if info.LastPresentTime == 0 { Ok(false) } else { self.take(resource.unwrap()).map(|_| true) };
            self.duplication.ReleaseFrame()?;
            done
        }
    }

    unsafe fn take(&mut self, resource: IDXGIResource) -> Result<()> {
        let source: ID3D11Texture2D = resource.cast()?;
        if self.copy.is_none() {
            self.copy = Some(self.prepare(&source)?);
        }
        let copy = self.copy.as_ref().unwrap();
        self.context.CopySubresourceRegion(&copy.small, 0, 0, 0, 0, &source, 0, None);
        self.context.GenerateMips(&copy.view);
        self.context.CopySubresourceRegion(&copy.readable, 0, 0, 0, 0, &copy.small, copy.level, None);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        self.context.Map(&copy.readable, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let wide = copy.format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        self.pixels.clear();
        for y in 0..copy.height {
            let row = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
            for x in 0..copy.width {
                self.pixels.push(if wide {
                    let at = row.cast::<u16>().add(x * 4);
                    let color = [0, 1, 2].map(|c| half(*at.add(c)));
                    let over = color[0].max(color[1]).max(color[2]).max(1.);
                    color.map(|c| c / over)
                } else {
                    let at = row.add(x * 4);
                    let order = if copy.format == DXGI_FORMAT_R8G8B8A8_UNORM { [0, 1, 2] } else { [2, 1, 0] };
                    order.map(|c| self.linear[*at.add(c) as usize])
                });
            }
        }
        self.context.Unmap(&copy.readable, 0);
        self.size = (copy.width, copy.height);
        Ok(())
    }
}

#[test]
fn half_floats_decode() {
    assert_eq!([half(0x3c00), half(0x3800), half(0), half(0xbc00)], [1., 0.5, 0., 0.]);
}
