use eframe::egui::{Context, ViewportBuilder};
use serde_json::{json, Value};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};

#[derive(Default)]
pub struct Bounds {
    place: Option<[f32; 4]>,
    maximized: bool,
}

fn file() -> std::path::PathBuf {
    lights::config::folder().join("window.json")
}

pub fn read(saved: &Value) -> (Option<[f32; 2]>, [f32; 2], bool) {
    let number = |key: &str| saved[key].as_f64().filter(|n| n.is_finite()).map(|n| n as f32);
    let size = [number("width").unwrap_or(1320.).clamp(860., 16000.), number("height").unwrap_or(840.).clamp(600., 16000.)];
    let place = number("x").zip(number("y")).map(|(x, y)| [x, y]);
    (place, size, saved["maximized"] == true)
}

fn visible([x, y]: [f32; 2], [width, height]: [f32; 2]) -> bool {
    let area = RECT { left: x as i32 + 40, top: y as i32 + 10, right: (x + width) as i32 - 40, bottom: (y + height.min(60.)) as i32 };
    unsafe { !MonitorFromRect(&area, MONITOR_DEFAULTTONULL).is_invalid() }
}

pub fn restore(builder: ViewportBuilder) -> ViewportBuilder {
    let saved = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let (place, size, maximized) = read(&saved);
    let builder = builder.with_inner_size(size).with_maximized(maximized);
    match place.filter(|p| visible(*p, size)) {
        Some(place) => builder.with_position(place),
        None => builder,
    }
}

impl Bounds {
    pub fn follow(&mut self, ctx: &Context) {
        let (rect, small, full) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.minimized == Some(true), v.maximized == Some(true))
        });
        if small {
            return;
        }
        self.maximized = full;
        if let Some(rect) = rect.filter(|_| !full) {
            let zoom = ctx.zoom_factor();
            self.place = Some([rect.min.x, rect.min.y, rect.width(), rect.height()].map(|n| (n * zoom).round()));
        }
    }

    pub fn save(&self) {
        let mut saved = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        if let Some([x, y, width, height]) = self.place {
            saved["x"] = json!(x);
            saved["y"] = json!(y);
            saved["width"] = json!(width);
            saved["height"] = json!(height);
        }
        saved["maximized"] = json!(self.maximized);
        let _ = std::fs::create_dir_all(lights::config::folder());
        let _ = std::fs::write(file(), saved.to_string());
    }
}

#[test]
fn old_window_files_are_understood() {
    assert_eq!(read(&json!({"x": -1785, "y": 128, "width": 1622, "height": 995})), (Some([-1785., 128.]), [1622., 995.], false));
    assert_eq!(read(&Value::Null), (None, [1320., 840.], false));
    assert_eq!(read(&json!({"width": 5, "height": "x"})).1, [860., 840.]);
}
