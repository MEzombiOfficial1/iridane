use crate::effects::{HIGH, WIDE};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, ImageReader, Limits};
use std::collections::HashMap;
use std::io::{BufReader, Error, Result};
use std::sync::{Arc, LazyLock, Mutex};

const MOST: usize = 600;

type Cells = Vec<[f32; 3]>;

#[derive(Default)]
struct Film {
    frames: Vec<(f64, Arc<Cells>)>,
    length: f64,
}

static FILMS: LazyLock<Mutex<HashMap<String, Arc<Film>>>> = LazyLock::new(Default::default);

fn shrink(image: &DynamicImage) -> Arc<Cells> {
    let small = image.thumbnail_exact(WIDE as u32, HIGH as u32).to_rgba8();
    Arc::new(small.pixels().map(|p| [0, 1, 2].map(|c| p.0[c] as f32 * p.0[3] as f32 / 65025.)).collect())
}

fn load(path: &str) -> Result<Film> {
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(8192), Some(8192));
    let mut film = Film::default();
    if path.to_lowercase().ends_with(".gif") {
        let decoder = GifDecoder::new(BufReader::new(std::fs::File::open(path)?)).map_err(Error::other)?;
        for frame in decoder.into_frames().take(MOST) {
            let frame = frame.map_err(Error::other)?;
            let (top, bottom) = frame.delay().numer_denom_ms();
            film.length += (top as f64 / bottom.max(1) as f64 / 1000.).max(0.02);
            film.frames.push((film.length, shrink(&DynamicImage::ImageRgba8(frame.into_buffer()))));
        }
    } else {
        let mut reader = ImageReader::open(path)?.with_guessed_format()?;
        reader.limits(limits);
        film.length = 1.;
        film.frames.push((1., shrink(&reader.decode().map_err(Error::other)?)));
    }
    Ok(film)
}

pub fn frame(path: &str, time: f64) -> Option<Arc<Cells>> {
    if path.is_empty() {
        return None;
    }
    let film = {
        let mut films = FILMS.lock().unwrap();
        match films.get(path) {
            Some(film) => film.clone(),
            None => {
                films.insert(path.into(), Default::default());
                let path = path.to_string();
                std::thread::spawn(move || {
                    if let Ok(film) = load(&path) {
                        FILMS.lock().unwrap().insert(path, Arc::new(film));
                    }
                });
                return None;
            }
        }
    };
    if film.frames.is_empty() {
        return None;
    }
    let at = time.rem_euclid(film.length);
    let index = film.frames.partition_point(|f| f.0 <= at).min(film.frames.len() - 1);
    Some(film.frames[index].1.clone())
}

#[test]
fn pictures_shrink_to_the_grid() {
    let file = std::env::temp_dir().join(format!("iridane-{}.gif", std::process::id()));
    let mut out = std::fs::File::create(&file).unwrap();
    let mut encoder = image::codecs::gif::GifEncoder::new(&mut out);
    for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
        encoder.encode_frame(image::Frame::from_parts(image::RgbaImage::from_pixel(64, 36, image::Rgba(color)), 0, 0, image::Delay::from_numer_denom_ms(500, 1))).unwrap();
    }
    drop(encoder);
    let film = load(file.to_str().unwrap()).unwrap();
    assert_eq!((film.frames.len(), film.length, film.frames[0].1.len()), (2, 1., WIDE * HIGH));
    assert!(film.frames[0].1[100][0] > 0.9 && film.frames[1].1[100][2] > 0.9);
    std::fs::remove_file(file).unwrap();
}
