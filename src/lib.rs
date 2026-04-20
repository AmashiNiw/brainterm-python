mod export;

mod volume;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, terminal,
};
mod bindings;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::io::{self, Write};
use std::time::Duration;
use volume::{Volume, CENTER};

const FRAMES: usize = 96;
struct View {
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
    let draw = |point: &[u8], color: [u8; 3], pixels: &mut [[u8; 3]], depths: &mut [f32]| {
        let lateral = point[0] as f32 - 98.;
        let anterior = point[1] as f32 - 118.;
        let superior = point[2] as f32 - 80.;
        let near = cos * lateral + sin * anterior;
        let col = (width as f32 * 0.5 + scale * (cos * anterior - sin * lateral)).floor() as i32;
        let row = (height as f32 * 0.5 - scale * (level * superior - tilt * near)).floor() as i32;
        let depth = level * near + tilt * superior;
        let size = (scale * 1.12).ceil() as i32;
        for py in row.max(0)..(row + size).min(height as i32) {
            for px in col.max(0)..(col + size).min(width as i32) {
                let index = py as usize * width + px as usize;
                if depth >= depths[index] {
                    depths[index] = depth;
                    pixels[index] = color;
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
    pixels
}

fn render(volume: &Volume, view: &View, width: usize, height: usize) -> String {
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
                use std::fmt::Write;
                let ([red, green, blue], [low, mid, high]) = pair;
                write!(
                    out,
                    "\x1b[38;2;{red};{green};{blue};48;2;{low};{mid};{high}m"
                )
                .unwrap();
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
    terminal::enable_raw_mode()?;
    let _guard = Screen;
    let mut output = io::stdout();
    execute!(output, terminal::EnterAlternateScreen, cursor::Hide)?;
    let mut view = View::default();
    let mut previous_size = None;
    loop {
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
            let status = format!(
                "{} | {} | {:.0}% | {}",
                volume.label,
                mode,
                view.zoom * 100.,
                if view.spin { "spin" } else { "paused" }
            );
            let help = if width >= 76 {
                "arrows rotate   +/- zoom   space spin   c cut   [ ] move   r reset   q quit"
            } else {
                "c cut  [] move  r reset  q"
            };
            write!(
                output,
                "{}\r\n\x1b[K{:.width$}\r\n\x1b[K{:.width$}",
                render(volume, &view, width, height),
                status,
                help
            )?;
        }
        output.flush()?;
        if cols >= 30 && rows >= 10 && view.spin && !event::poll(Duration::from_millis(65))? {
            view.tick();
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Release {
                continue;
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
        let first = render(&volume, &view, 80, 44);
        assert_eq!(first.matches('▀').count(), 80 * 22);
        view.tick();
        assert_ne!(first, render(&volume, &view, 80, 44));
        for axis in 0..3 {
            assert!(volume.slice(axis, 0).len() > 1000);
            view.key(KeyCode::Char('c'));
            assert_ne!(first, render(&volume, &view, 80, 44));
        }
    }
}
