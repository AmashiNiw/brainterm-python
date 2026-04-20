use crate::{raster, View, Volume, FRAMES};
use color_quant::NeuQuant;
use gif::{Encoder, Frame, Repeat};
use std::{borrow::Cow, error::Error, fs::File, io::Write, path::Path};

const WIDTH: usize = 152;
const HEIGHT: usize = 144;
const SCALE: usize = 3;
const OUTPUT_WIDTH: u16 = (WIDTH * SCALE) as u16;
const OUTPUT_HEIGHT: u16 = (HEIGHT * SCALE) as u16;

pub fn encode(volume: &Volume) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut frames = Vec::with_capacity(FRAMES);
    let mut samples = Vec::new();
    let mut view = View::default();
    for frame in 0..FRAMES {
        let pixels = raster(volume, &view, WIDTH, HEIGHT);
        for &[red, green, blue] in pixels.iter().skip(frame % 31).step_by(31) {
            samples.extend([red, green, blue, 255]);
        }
        frames.push(pixels);
        view.tick();
    }
    let palette = NeuQuant::new(1, 256, &samples);
    let mut encoder = Encoder::new(
        Vec::new(),
        OUTPUT_WIDTH,
        OUTPUT_HEIGHT,
        &palette.color_map_rgb(),
    )?;
    encoder.set_repeat(Repeat::Infinite)?;
    let mut indices = Vec::with_capacity(WIDTH * HEIGHT * SCALE * SCALE);
    for pixels in frames {
        indices.clear();
        for row in pixels.chunks_exact(WIDTH) {
            let start = indices.len();
            for &[red, green, blue] in row {
                let index = palette.index_of(&[red, green, blue, 255]) as u8;
                indices.extend([index; SCALE]);
            }
            for _ in 1..SCALE {
                indices.extend_from_within(start..start + WIDTH * SCALE);
            }
        }
        encoder.write_frame(&Frame {
            width: OUTPUT_WIDTH,
            height: OUTPUT_HEIGHT,
            delay: 7,
            buffer: Cow::Borrowed(&indices),
            ..Frame::default()
        })?;
    }
    Ok(encoder.into_inner()?)
}

pub fn save(volume: &Volume, path: &Path) -> Result<(), Box<dyn Error>> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gif"))
    {
        return Err("Choose a filename ending in .gif".into());
    }
    if path.try_exists()? {
        return Err(format!("{} already exists; choose a new filename", path.display()).into());
    }
    let bytes = encode(volume)?;
    let mut file = File::create_new(path)?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error.into());
    }
    Ok(())
}
