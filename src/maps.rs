use crate::{
    volume::{CENTER, COUNT, SIZE},
    View,
};

struct Sample {
    xyz: [u8; 3],
    index: u32,
}

/// One index per anatomical voxel, shared by all frames. Values are
/// signed, symmetrically scaled by the caller, with zero transparent.
pub struct Maps {
    samples: Vec<Sample>,
    values: Vec<u8>,
    pub frames: usize,
    pub delay: u16,
}

impl Maps {
    pub fn new(
        anatomy: &[u8],
        threshold: u8,
        lookup: &[u8],
        values: &[u8],
        frames: usize,
        delay: u16,
    ) -> Result<Self, &'static str> {
        if anatomy.len() != COUNT
            || lookup.len() != COUNT * 4
            || frames == 0
            || values.is_empty()
            || !values.len().is_multiple_of(frames)
            || delay == 0
        {
            return Err("Invalid overlay dimensions or timing");
        }
        let stride = values.len() / frames;
        let mut samples = Vec::new();
        for (i, bytes) in lookup.chunks_exact(4).enumerate() {
            let label = u32::from_le_bytes(bytes.try_into().unwrap());
            if label == 0 || anatomy[i] < threshold {
                continue;
            }
            if label as usize > stride {
                return Err("Overlay index out of bounds");
            }
            samples.push(Sample {
                xyz: [
                    (i / SIZE[2] / SIZE[1]) as u8,
                    (i / SIZE[2] % SIZE[1]) as u8,
                    (i % SIZE[2]) as u8,
                ],
                index: label - 1,
            });
        }
        Ok(Self {
            samples,
            values: values.to_vec(),
            frames,
            delay,
        })
    }

    pub fn paint(
        &self,
        view: &View,
        pixels: &mut [[u8; 3]],
        width: usize,
        size: i32,
        project: impl Fn(&[u8]) -> (i32, i32, f32),
    ) {
        let height = pixels.len() / width;
        let stride = self.values.len() / self.frames;
        let frame = &self.values[view.frame * stride..][..stride];
        let mut peaks = vec![0i8; pixels.len()];
        for sample in &self.samples {
            let value = frame[sample.index as usize] as i8;
            let p = sample.xyz;
            // A cut shows exactly the selected plane, never a projection
            // through the remaining half of the brain.
            if value == 0
                || view
                    .axis
                    .is_some_and(|a| p[a] as i32 != CENTER[a] + view.offset)
            {
                continue;
            }
            let (row, col, _) = project(&p);
            for r in row.max(0)..(row + size).min(height as i32) {
                for c in col.max(0)..(col + size).min(width as i32) {
                    let peak = &mut peaks[r as usize * width + c as usize];
                    if value.unsigned_abs() > peak.unsigned_abs() {
                        *peak = value;
                    }
                }
            }
        }
        for (pixel, v) in pixels.iter_mut().zip(peaks) {
            if *pixel == [16, 17, 21] && v == 0 {
                continue;
            }
            let grey = pixel[1] as f32;
            let base = [grey * 0.55 + 9., grey * 0.61 + 10., grey * 0.7 + 13.];
            let t = v.unsigned_abs() as f32 / 127.;
            let color = map_color(v > 0, t);
            let opacity = if v == 0 { 0. } else { 0.55 + 0.42 * t };
            *pixel = std::array::from_fn(|i| (base[i] * (1. - opacity) + color[i] * opacity) as u8);
        }
    }
}

pub(crate) fn map_color(positive: bool, t: f32) -> [f32; 3] {
    if positive {
        [230. + 25. * t, 40. + 184. * t, 45. + 37. * t]
    } else {
        [48. + 44. * t, 68. + 176. * t, 234. + 21. * t]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_separate_signs() {
        for t in [0., 0.5, 1.] {
            let [r, _, b] = map_color(true, t);
            assert!(r > b);
            let [r, _, b] = map_color(false, t);
            assert!(b > r);
        }
    }
    #[test]
    fn rejects_out_of_bounds_lookup() {
        let mut lookup = vec![0; COUNT * 4];
        lookup[0] = 2;
        assert!(Maps::new(&vec![255; COUNT], 1, &lookup, &[1, 2], 2, 10).is_err());
    }
}
