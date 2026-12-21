mod atlas;
mod color;
mod export;
mod maps;
mod region;
mod volume;
use color::ColorMode;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, terminal,
};
mod bindings;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::io::{self, Write};
use std::time::{Duration, Instant};
use volume::{Volume, CENTER};

const FRAMES: usize = 96;
struct View {
    frame: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    spin: bool,
    axis: Option<usize>,
    offset: i32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            frame: 0,
            yaw: 0.,
            pitch: 0.30,
            zoom: 1.,
            spin: true,
            axis: None,
            offset: 0,
        }
    }
}
impl View {
    fn key(&mut self, key: KeyCode) -> bool {
        use KeyCode::*;
        match key {
            Esc | Char('q') => return false,
            Char(' ') => self.spin = !self.spin,
            Char('r') => *self = Self::default(),
            Char('+' | '=') => self.zoom = (self.zoom * 1.12).min(3.),
            Char('-') => self.zoom = (self.zoom / 1.12).max(0.45),
            Left | Right => {
                self.spin = false;
                self.yaw += if key == Right { 0.12 } else { -0.12 };
            }
            Up | Down => {
                self.spin = false;
                self.pitch =
                    (self.pitch + if key == Up { 0.1 } else { -0.1 }).clamp(-FRAC_PI_2, FRAC_PI_2);
            }
            Char('c') => {
                self.spin = false;
                self.axis = match self.axis {
                    None => Some(0),
                    Some(0) => Some(1),
                    Some(1) => Some(2),
                    _ => None,
                };
                self.offset = 0;
                self.yaw = if self.axis == Some(1) { FRAC_PI_2 } else { 0. };
                self.pitch = if self.axis == Some(2) { FRAC_PI_2 } else { 0. };
            }
            Char('[' | ']') if self.axis.is_some() => {
                self.offset = (self.offset + if key == Char(']') { 2 } else { -2 }).clamp(-70, 70)
            }
            _ => {}
        }
        true
    }
    fn tick(&mut self) {
        if self.spin {
            self.yaw = (self.yaw + TAU / FRAMES as f32) % TAU;
        }
    }
}

fn raster(volume: &Volume, view: &View, width: usize, height: usize) -> Vec<[u8; 3]> {
    let (sin, cos) = view.yaw.sin_cos();
    let (tilt, level) = view.pitch.sin_cos();
    let scale = (width as f32 / 194.).min(height as f32 / 185.) * view.zoom;
    let mut pixels = vec![[16u8, 17, 21]; width * height];
    let mut depths = vec![f32::NEG_INFINITY; width * height];
    let size = (scale * 1.12).ceil() as i32;
    let project = |point: &[u8]| {
        let lateral = point[0] as f32 - CENTER[0] as f32;
        let anterior = point[1] as f32 - CENTER[1] as f32;
        let superior = point[2] as f32 - CENTER[2] as f32;
        let near = cos * lateral + sin * anterior;
        let col = (width as f32 * 0.5 + scale * (cos * anterior - sin * lateral)).floor() as i32;
        let row = (height as f32 * 0.5 - scale * (level * superior - tilt * near)).floor() as i32;
        let depth = level * near + tilt * superior;
        (row, col, depth)
    };
    let draw = |point: &[u8],
                color: [u8; 3],
                pixels: &mut [[u8; 3]],
                depths: &mut [f32],
                mut layer: Option<(&mut [u16], u16)>| {
        let (row, col, depth) = project(point);
        for py in row.max(0)..(row + size).min(height as i32) {
            for px in col.max(0)..(col + size).min(width as i32) {
                let index = py as usize * width + px as usize;
                if depth >= depths[index] {
                    depths[index] = depth;
                    pixels[index] = color;
                    if let Some((ids, id)) = &mut layer {
                        ids[index] = *id;
                    }
                }
            }
        }
    };
    for point in volume.surface.chunks_exact(7) {
        if let Some(axis) = view.axis {
            if point[axis] as i32 >= CENTER[axis] + view.offset {
                continue;
            }
        }
        let right = (point[3] as f32 - 128.) / 126.;
        let front = (point[4] as f32 - 128.) / 126.;
        let top = (point[5] as f32 - 128.) / 126.;
        let facing = cos * right + sin * front;
        let light = 0.38 * facing - 0.45 * (cos * front - sin * right) + 0.8 * top;
        let ambient = point[6] as f32 / 255.;
        let intensity = (0.21 + 0.79 * light.max(0.)) * (ambient * 1.6).min(1.);
        draw(
            point,
            [
                (35. + 219. * intensity) as u8,
                (34. + 207. * intensity) as u8,
                (44. + 180. * intensity) as u8,
            ],
            &mut pixels,
            &mut depths,
            None,
        );
    }

    if let Some(axis) = view.axis {
        for voxel in volume.slice(axis, view.offset) {
            let value = voxel[3];
            draw(
                &voxel,
                [value.saturating_sub(10), value, value.saturating_add(12)],
                &mut pixels,
                &mut depths,
                None,
            );
        }
    }
    for row in 1..height - 1 {
        for col in 1..width - 1 {
            let index = row * width + col;
            let neighbors = [
                index - 1,
                index + 1,
                index - width,
                index + width,
                index - width - 1,
                index - width + 1,
                index + width - 1,
                index + width + 1,
            ];
            let nearer = neighbors
                .iter()
                .copied()
                .filter(|&other| depths[other] > depths[index] + 12.);
            let count = nearer.clone().count();
            if count >= 6 {
                pixels[index] = std::array::from_fn(|channel| {
                    (nearer
                        .clone()
                        .map(|other| u16::from(pixels[other][channel]))
                        .sum::<u16>()
                        / count as u16) as u8
                });
            }
        }
    }
    if let Some(region) = &volume.region {
        let mut overlay = vec![[0u8; 3]; pixels.len()];
        let mut foreground = vec![f32::NEG_INFINITY; pixels.len()];
        let mut ids = vec![0u16; pixels.len()];
        for sample in &region.points {
            let point = &sample.geometry;
            if view
                .axis
                .is_some_and(|axis| point[axis] as i32 > CENTER[axis] + view.offset)
            {
                continue;
            }
            let [right, front, top] =
                [point[3], point[4], point[5]].map(|value| (value as f32 - 128.) / 126.);
            let light = (0.5 * (cos * right + sin * front) - 0.4 * (cos * front - sin * right)
                + 0.76 * top)
                .clamp(0., 1.);
            let color = if let Some(rgb) = sample.color {
                rgb.map(|value| (value as f32 * (0.87 + 0.23 * light)) as u8)
            } else {
                [
                    (211. + 44. * light) as u8,
                    (56. + 150. * light) as u8,
                    (16. + 87. * light) as u8,
                ]
            };
            draw(
                point,
                color,
                &mut overlay,
                &mut foreground,
                Some((&mut ids, sample.id)),
            );
        }
        for (index, pixel) in pixels.iter_mut().enumerate() {
            if *pixel == [16, 17, 21] && !foreground[index].is_finite() {
                continue;
            }
            let shade = pixel[1] as f32;
            let context = [15. + 0.36 * shade, 18. + 0.41 * shade, 25. + 0.49 * shade];
            let opacity = if !foreground[index].is_finite() {
                0.
            } else if depths[index] - foreground[index] < 1. {
                1.
            } else {
                0.92 - 0.22 * ((depths[index] - foreground[index]) / 110.).min(1.)
            };
            let boundary = |other: usize| ids[other] != 0 && ids[other] != ids[index];
            let edge = ids[index] != 0
                && ((index % width != 0 && boundary(index - 1))
                    || (index >= width && boundary(index - width)));
            let contrast = if edge {
                0.58
            } else if region
                .points
                .first()
                .is_some_and(|sample| sample.color.is_some())
            {
                0.68 + shade / 420.
            } else {
                1.
            };
            *pixel = std::array::from_fn(|channel| {
                ((1. - opacity) * context[channel]
                    + opacity * overlay[index][channel] as f32 * contrast) as u8
            });
        }
    }
    if let Some(maps) = &volume.maps {
        maps.paint(view, &mut pixels, width, size, project);
    }
    pixels
}

fn render(volume: &Volume, view: &View, width: usize, height: usize, color: ColorMode) -> String {
    let pixels = raster(volume, view, width, height);
    let mut out = String::from("\x1b[H");
    for row in (0..height).step_by(2) {
        if row != 0 {
            out.push_str("\r\n");
        }
        let mut last = None;
        for col in 0..width {
            let index = row * width + col;
            let pair = (pixels[index], pixels[index + width]);
            if last != Some(pair) {
                color.write_pair(&mut out, pair.0, pair.1);
                last = Some(pair);
            }
            out.push('▀');
        }
    }
    out.push_str("\x1b[0m");
    out
}

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn interactive(volume: &Volume) -> io::Result<()> {
    let color = ColorMode::detect();
    terminal::enable_raw_mode()?;
    let _guard = Screen;
    let mut output = io::stdout();
    execute!(output, terminal::EnterAlternateScreen, cursor::Hide)?;
    let mut view = View::default();
    let movie = volume.maps.as_ref().filter(|m| m.frames > 1);
    let mut playing = movie.is_some();
    view.spin = !playing;
    let mut previous_size = None;
    loop {
        let started = Instant::now();
        let (cols, rows) = terminal::size()?;
        if previous_size != Some((cols, rows)) {
            execute!(output, terminal::Clear(terminal::ClearType::All))?;
            previous_size = Some((cols, rows));
        }
        if cols < 30 || rows < 10 {
            execute!(
                output,
                cursor::MoveTo(0, 0),
                terminal::Clear(terminal::ClearType::All)
            )?;
            write!(output, "Resize to 30x10 or larger")?;
        } else {
            let width = usize::from(cols.min(192));
            let height = usize::from((rows - 2).min(96)) * 2;
            let mode = view
                .axis
                .map(|axis| {
                    format!(
                        "{} {:+}",
                        ["sagittal", "coronal", "axial"][axis],
                        view.offset
                    )
                })
                .unwrap_or("surface".into());
            let status = if let Some(movie) = movie {
                format!(
                    "{} | {}/{} | {} | {}",
                    volume.label,
                    view.frame + 1,
                    movie.frames,
                    mode,
                    if playing { "play" } else { "paused" }
                )
            } else {
                format!(
                    "{} | {} | {:.0}% | {}",
                    volume.label,
                    mode,
                    view.zoom * 100.,
                    if view.spin { "spin" } else { "paused" }
                )
            };
            let help = if movie.is_some() && width >= 76 {
                "space play/pause  , . step  s spin  arrows rotate  c cut  [ ] move  q quit"
            } else if movie.is_some() {
                "space play  , . step  q quit"
            } else if width >= 76 {
                "arrows rotate   +/- zoom   space spin   c cut   [ ] move   r reset   q quit"
            } else {
                "c cut  [] move  r reset  q"
            };
            write!(
                output,
                "{}\r\n\x1b[K{:.width$}\r\n\x1b[K{:.width$}",
                render(volume, &view, width, height, color),
                status,
                help
            )?;
        }
        output.flush()?;
        let delay = movie.map_or(65, |m| u64::from(m.delay) * 10);
        let wait = Duration::from_millis(delay);
        let wait = if playing {
            wait.saturating_sub(started.elapsed())
        } else {
            wait
        };
        if cols >= 30 && rows >= 10 && (view.spin || playing) && !event::poll(wait)? {
            if let Some(m) = movie.filter(|_| playing) {
                view.frame = (view.frame + 1) % m.frames;
            }
            view.tick();
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Release {
                continue;
            }
            if let Some(m) = movie {
                match key.code {
                    KeyCode::Char(' ') => {
                        playing = !playing;
                        continue;
                    }
                    KeyCode::Char('s') => {
                        view.spin = !view.spin;
                        continue;
                    }
                    KeyCode::Char(',' | '.') => {
                        playing = false;
                        let step = if key.code == KeyCode::Char(',') {
                            m.frames - 1
                        } else {
                            1
                        };
                        view.frame = (view.frame + step) % m.frames;
                        continue;
                    }
                    KeyCode::Char('r') => {
                        view = View::default();
                        view.spin = false;
                        playing = true;
                        continue;
                    }
                    _ => {}
                }
            }
            if (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
                || !view.key(key.code)
            {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls() {
        let mut view = View::default();
        view.key(KeyCode::Right);
        assert!(!view.spin);
        view.key(KeyCode::Char('+'));
        assert!(view.zoom > 1.);
        for axis in [Some(0), Some(1), Some(2), None] {
            view.key(KeyCode::Char('c'));
            assert_eq!(view.axis, axis);
        }
        view.key(KeyCode::Char('r'));
        assert!(view.spin);
        assert_eq!(view.zoom, 1.);
        assert!(!view.key(KeyCode::Char('q')));
    }
    #[test]
    fn slice_limits_and_pause() {
        let mut view = View::default();
        view.key(KeyCode::Char(' '));
        view.tick();
        assert_eq!(view.yaw, 0.);
        view.key(KeyCode::Char('c'));
        for _ in 0..100 {
            view.key(KeyCode::Char('['));
        }
        assert_eq!(view.offset, -70);
        for _ in 0..100 {
            view.key(KeyCode::Char(']'));
        }
        assert_eq!(view.offset, 70);
    }
    #[test]
    fn atlas() {
        let volume = Volume::demo().unwrap();
        let mut view = View::default();
        let first = render(&volume, &view, 80, 44, ColorMode::Truecolor);
        assert_eq!(first.matches('▀').count(), 80 * 22);
        let indexed = render(&volume, &view, 80, 44, ColorMode::Indexed);
        assert_eq!(indexed.matches('▀').count(), 80 * 22);
        for (frame, expected, excluded) in [(&first, "2", "5"), (&indexed, "5", "2")] {
            assert!(frame.contains(&format!("\x1b[38;{expected};")));
            assert!(frame.contains(&format!(";48;{expected};")));
            assert!(!frame.contains(&format!("\x1b[38;{excluded};")));
            assert!(frame.ends_with("\x1b[0m"));
        }
        view.tick();
        assert_ne!(first, render(&volume, &view, 80, 44, ColorMode::Truecolor));
        for axis in 0..3 {
            assert!(volume.slice(axis, 0).len() > 1000);
            view.key(KeyCode::Char('c'));
            assert_ne!(first, render(&volume, &view, 80, 44, ColorMode::Truecolor));
        }
    }

    #[test]
    fn sagittal_cut_clips_highlights() {
        let mut volume = Volume::demo().unwrap();
        volume.region = Some(region::Region::load("hippocampus").unwrap());
        let mut view = View::default();
        view.key(KeyCode::Char('c'));
        let midline = render(&volume, &view, 152, 144, ColorMode::Truecolor);
        let points = &mut volume.region.as_mut().unwrap().points;
        points.retain(|point| i32::from(point.geometry[0]) <= CENTER[0]);
        assert!(!points.is_empty());
        assert_eq!(
            midline,
            render(&volume, &view, 152, 144, ColorMode::Truecolor)
        );
        volume.region.as_mut().unwrap().points.clear();
        assert_ne!(
            midline,
            render(&volume, &view, 152, 144, ColorMode::Truecolor)
        );
    }
}
