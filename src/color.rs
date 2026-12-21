use std::fmt::Write;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ColorMode {
    Truecolor,
    Indexed,
}

impl ColorMode {
    pub(crate) fn detect() -> Self {
        let env = |key| std::env::var(key).unwrap_or_default();
        Self::select(
            &env("BRAINTERM_COLOR"),
            &env("TERM_PROGRAM"),
            &env("COLORTERM"),
            &env("TERM"),
        )
    }

    fn select(preference: &str, program: &str, color_term: &str, term: &str) -> Self {
        match preference {
            "truecolor" => return Self::Truecolor,
            "256" => return Self::Indexed,
            _ => {}
        }
        // Apple Terminal may inherit COLORTERM from another shell.
        if program == "Apple_Terminal" {
            return Self::Indexed;
        }
        if color_term.eq_ignore_ascii_case("truecolor")
            || color_term.eq_ignore_ascii_case("24bit")
            || term.ends_with("-direct")
            || matches!(program, "iTerm.app" | "WezTerm" | "vscode" | "ghostty")
        {
            return Self::Truecolor;
        }
        if term.ends_with("256color") {
            Self::Indexed
        } else {
            // Keep the original renderer when the terminal provides no hints.
            Self::Truecolor
        }
    }

    pub(crate) fn write_pair(self, out: &mut String, top: [u8; 3], bottom: [u8; 3]) {
        match self {
            Self::Truecolor => {
                let [r, g, b] = top;
                let [u, v, w] = bottom;
                write!(out, "\x1b[38;2;{r};{g};{b};48;2;{u};{v};{w}m").unwrap();
            }
            Self::Indexed => {
                write!(out, "\x1b[38;5;{};48;5;{}m", indexed(top), indexed(bottom)).unwrap();
            }
        }
    }
}

// The xterm palette has a 6 × 6 × 6 colour cube and 24 greys.
// Choose the nearest of the two, avoiding user-defined entries 0–15.
fn indexed(rgb: [u8; 3]) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let cube = rgb.map(|v| (0..6).min_by_key(|&i| LEVELS[i].abs_diff(v)).unwrap());
    let grey = ((rgb.map(i32::from).iter().sum::<i32>() / 3 - 3) / 10).clamp(0, 23) as u8;
    let distance = |other: [u8; 3]| {
        rgb.iter()
            .zip(other)
            .map(|(&a, b)| i32::from(a.abs_diff(b)).pow(2))
            .sum::<i32>()
    };
    if distance([8 + 10 * grey; 3]) < distance(cube.map(|i| LEVELS[i])) {
        232 + grey
    } else {
        (16 + 36 * cube[0] + 6 * cube[1] + cube[2]) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::{
        indexed,
        ColorMode::{self, Indexed, Truecolor},
    };

    #[test]
    fn terminal_capabilities_and_overrides() {
        for (pref, program, hint, term, expected) in [
            ("", "Apple_Terminal", "", "xterm-256color", Indexed),
            ("", "Apple_Terminal", "truecolor", "xterm-256color", Indexed),
            ("", "", "", "screen-256color", Indexed),
            ("", "", "truecolor", "xterm-256color", Truecolor),
            ("", "", "24bit", "tmux-256color", Truecolor),
            ("", "iTerm.app", "", "xterm-256color", Truecolor),
            ("", "", "", "xterm-direct", Truecolor),
            ("", "", "", "", Truecolor),
            ("256", "iTerm.app", "truecolor", "", Indexed),
            ("truecolor", "Apple_Terminal", "", "", Truecolor),
        ] {
            assert_eq!(ColorMode::select(pref, program, hint, term), expected);
        }
    }

    #[test]
    fn upper_and_lower_pixels_keep_their_order() {
        let mut out = String::new();
        Truecolor.write_pair(&mut out, [255, 0, 0], [0, 0, 255]);
        assert_eq!(out, "\x1b[38;2;255;0;0;48;2;0;0;255m");
        out.clear();
        Indexed.write_pair(&mut out, [255, 0, 0], [0, 0, 255]);
        assert_eq!(out, "\x1b[38;5;196;48;5;21m");
    }

    #[test]
    fn preserves_black_white_and_grey_ramp() {
        assert_eq!(indexed([0; 3]), 16);
        assert_eq!(indexed([255; 3]), 231);
        for i in 0..24 {
            assert_eq!(indexed([8 + i * 10; 3]), 232 + i);
        }
    }
}
