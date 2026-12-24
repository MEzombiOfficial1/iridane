use crate::effects::{HIGH, WIDE};
use std::time::Duration;
use windows::core::{Interface, Result};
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
}

pub fn monitors() -> usize {
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return 0 };
        outputs(&factory).len()
    }
}

unsafe fn outputs(factory: &IDXGIFactory1) -> Vec<(IDXGIAdapter1, IDXGIOutput)> {
    let mut list = vec![];
    for a in 0.. {
        let Ok(adapter) = factory.EnumAdapters1(a) else { break };
        for o in 0.. {
            let Ok(output) = adapter.EnumOutputs(o) else { break };
            list.push((adapter.clone(), output));
        }
    }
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
            let (adapter, output) = list.swap_remove(monitor.min(list.len() - 1));
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (device.unwrap(), context.unwrap());
            let duplication = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
            Ok(Self { device, context, duplication, copy: None })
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

    pub fn read(&mut self, wait: Duration, out: &mut [[f32; 3]]) -> Result<bool> {
        unsafe {
            let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.duplication.AcquireNextFrame(wait.as_millis() as u32, &mut info, &mut resource) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                other => other?,
            }
            let done = if info.LastPresentTime == 0 { Ok(false) } else { self.take(resource.unwrap(), out).map(|_| true) };
            self.duplication.ReleaseFrame()?;
            done
        }
    }

    unsafe fn take(&mut self, resource: IDXGIResource, out: &mut [[f32; 3]]) -> Result<()> {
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
        let mut sums = vec![([0f32; 3], 0f32); WIDE * HIGH];
        for y in 0..copy.height {
            let row = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
            for x in 0..copy.width {
                let color = if wide {
                    let at = row.cast::<u16>().add(x * 4);
                    [0, 1, 2].map(|c| half(*at.add(c)).min(1.).powf(1. / 2.2))
                } else {
                    let at = row.add(x * 4);
                    let order = if copy.format == DXGI_FORMAT_R8G8B8A8_UNORM { [0, 1, 2] } else { [2, 1, 0] };
                    order.map(|c| *at.add(c) as f32 / 255.)
                };
                let cell = &mut sums[(y * HIGH / copy.height) * WIDE + x * WIDE / copy.width];
                let weight = 0.2 + color.iter().fold(0., |a: f32, b| a.max(*b));
                (0..3).for_each(|c| cell.0[c] += color[c] * weight);
                cell.1 += weight;
            }
        }
        self.context.Unmap(&copy.readable, 0);
        for (cell, (sum, weight)) in out.iter_mut().zip(sums) {
            if weight > 0. {
                *cell = sum.map(|c| c / weight);
            }
        }
        Ok(())
    }
}

pub fn enrich(color: [f32; 3], saturation: f32) -> [f32; 3] {
    let gray = color[0] * 0.299 + color[1] * 0.587 + color[2] * 0.114;
    color.map(|c| (gray + (c - gray) * saturation).clamp(0., 1.).powf(1.25))
}

#[test]
fn half_floats_decode() {
    assert_eq!([half(0x3c00), half(0x3800), half(0), half(0xbc00)], [1., 0.5, 0., 0.]);
}
