use flate2::read::GzDecoder;
use std::{error::Error, io::Read};

const REGIONS: &[(&str, &[u8])] = &[
    ("amygdala", &[18, 54]),
    ("brainstem", &[16]),
    ("caudate", &[11, 50]),
    ("hippocampus", &[17, 53]),
    ("pallidum", &[13, 52]),
    ("putamen", &[12, 51]),
    ("thalamus", &[10, 49]),
];

pub fn names() -> String {
    REGIONS
        .iter()
        .map(|entry| entry.0)
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct Point {
    pub geometry: [u8; 6],
    pub id: u16,
    pub color: Option<[u8; 3]>,
}

pub struct Region {
    pub name: String,
    pub points: Vec<Point>,
}

impl Region {
    pub fn load(query: &str) -> Result<Self, Box<dyn Error>> {
        let &(name, codes) = REGIONS
            .iter()
            .find(|entry| entry.0.eq_ignore_ascii_case(query))
            .ok_or_else(|| {
                format!("Unknown region '{query}'. Use --list-regions for supported names.")
            })?;
        let mut data = Vec::new();
        GzDecoder::new(&include_bytes!("../regions.gz")[..]).read_to_end(&mut data)?;
        let points = data
            .chunks_exact(7)
            .filter(|record| codes.contains(&record[0]))
            .map(|record| Point {
                geometry: record[1..].try_into().unwrap(),
                id: record[0] as u16,
                color: None,
            })
            .collect();
        Ok(Self {
            name: name.to_owned(),
            points,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_label_is_present() {
        for &(name, _) in REGIONS {
            let region = Region::load(name).unwrap();
            assert!(region.points.len() > 1000);
            assert!(region.points.iter().all(|point| (0..3)
                .all(|axis| usize::from(point.geometry[axis]) < crate::volume::SIZE[axis])));
        }
    }
    #[test]
    fn hippocampi_match_reference_positions() {
        let region = Region::load("Hippocampus").unwrap();
        for (left, expected) in [(true, [70., 112., 59.]), (false, [125., 112., 59.])] {
            let points: Vec<_> = region
                .points
                .iter()
                .filter(|point| (point.geometry[0] < 98) == left)
                .collect();
            assert!((4000..5000).contains(&points.len()));
            for (axis, target) in expected.iter().enumerate() {
                let center = points
                    .iter()
                    .map(|point| point.geometry[axis] as f32)
                    .sum::<f32>()
                    / points.len() as f32;
                assert!((center - target).abs() < 1.);
            }
        }
    }
}
