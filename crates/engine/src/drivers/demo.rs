use crate::device::{Driver, Found, Kind, Outcome, Rgb, Shape, Zone};

struct Demo(Vec<Zone>);

impl Driver for Demo {
    fn zones(&self) -> Vec<Zone> {
        self.0.clone()
    }

    fn write(&mut self, _: &[Vec<Rgb>]) -> Outcome {
        Ok(())
    }
}

pub fn devices() -> Vec<Found> {
    let make = |id: &str, name: &str, kind, zones| Found { id: id.into(), name: name.into(), kind, driver: Box::new(Demo(zones)) };
    vec![
        make("demo:board", "Demo Board", Kind::Board, vec![Zone::header("ARGB 1", 120), Zone::header("ARGB 2", 120), Zone::fixed("Board", 6, Shape::Line)]),
        make("demo:keys", "Demo Keyboard", Kind::Keyboard, vec![Zone::fixed("Keys", 126, Shape::grid(21, 6))]),
        make("demo:mouse", "Demo Mouse", Kind::Mouse, vec![Zone::fixed("Lights", 4, Shape::Line)]),
    ]
}
