use flate2::read::GzDecoder;
use nalgebra::Vector3;
use std::{error::Error, io::Read};

pub const SIZE: [usize; 3] = [197, 233, 189];
pub const CENTER: [i32; 3] = [98, 118, 80];
pub const COUNT: usize = 197 * 233 * 189;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Volume {
    pub region: Option<crate::region::Region>,
    pub maps: Option<crate::maps::Maps>,
    pub surface: Vec<u8>,
    pub(crate) data: Vec<u8>,
    pub label: String,
}

pub fn index(x: usize, y: usize, z: usize) -> usize {
    (x * SIZE[1] + y) * SIZE[2] + z
}

impl Volume {
    pub fn demo() -> Result<Self> {
        let mut data = Vec::new();
        GzDecoder::new(&include_bytes!("../atlas.gz")[..]).read_to_end(&mut data)?;
        if data.len() != COUNT || !include_bytes!("../brain.bin").len().is_multiple_of(7) {
            return Err("Invalid atlas size".into());
        }
        Ok(Self {
            region: None,
            maps: None,
            surface: include_bytes!("../brain.bin").to_vec(),
            data,
            label: "ICBM 152".into(),
        })
    }

    pub fn from_grid(data: Vec<u8>, threshold: u8) -> Result<Self> {
        if data.len() != COUNT || threshold == 0 {
            return Err("Invalid grid size or threshold".into());
        }
        let mut surface = Vec::new();
        let strides = [SIZE[1] * SIZE[2], SIZE[2], 1];
        for x in 21..=175 {
            for y in 41..=195 {
                for z in 3..=157 {
                    let at = index(x, y, z);
                    if data[at] < threshold
                        || strides.iter().all(|&stride| {
                            data[at - stride] >= threshold && data[at + stride] >= threshold
                        })
                    {
                        continue;
                    }
                    let normal = Vector3::from_fn(|axis, _| {
                        let delta = 2 * strides[axis];
                        data[at - delta] as f32 - data[at + delta] as f32
                    })
                    .try_normalize(0.01)
                    .unwrap_or_default();
                    surface.extend([x as u8, y as u8, z as u8]);
                    surface.extend(normal.iter().map(|v| (128. + 126. * v) as u8));
                    surface.push(140);
                }
            }
        }
        if surface.is_empty() {
            return Err("No visible surface; lower --threshold".into());
        }
        Ok(Self {
            region: None,
            maps: None,
            surface,
            data,
            label: "NIfTI".into(),
        })
    }

    pub fn slice(&self, axis: usize, offset: i32) -> Vec<[u8; 4]> {
        let mut points = Vec::new();
        let mut pos = [0; 3];
        let first = (axis + 1) % 3;
        let second = (axis + 2) % 3;
        pos[axis] = (CENTER[axis] + offset) as usize;
        for row in 0..SIZE[first] {
            pos[first] = row;
            for col in 0..SIZE[second] {
                pos[second] = col;
                let value = self.data[index(pos[0], pos[1], pos[2])];
                if value > 0 {
                    points.push([pos[0] as u8, pos[1] as u8, pos[2] as u8, value]);
                }
            }
        }
        points
    }
}
