use crate::{
    region::{Point, Region},
    volume::{index, COUNT, SIZE},
};
use flate2::read::GzDecoder;
use std::{collections::BTreeMap, env, error::Error, fs, io::Read, path::PathBuf};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Color = [u8; 3];
const COLORS: [Color; 12] = [
    [248, 126, 98],
    [89, 193, 217],
    [175, 147, 250],
    [246, 192, 83],
    [125, 210, 162],
    [233, 120, 176],
    [103, 145, 252],
    [222, 202, 147],
    [174, 204, 95],
    [228, 139, 63],
    [117, 203, 196],
    [213, 155, 213],
];

#[derive(Default)]
pub struct Options {
    pub atlas: Option<String>,
    pub labels: Option<String>,
    pub region: Option<String>,
    pub network: Option<String>,
    pub radius: Option<u8>,
    pub grid: Option<Vec<u16>>,
}

struct Label {
    name: String,
    color: Color,
    network: String,
}
type Table = BTreeMap<u16, Label>;

fn table(text: &str) -> Result<Table> {
    let mut labels = Table::new();
    for line in text
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').map(str::trim).collect();
        if matches!(fields[0], "index" | "id") {
            continue;
        }
        if !matches!(fields.len(), 2 | 5 | 6)
            || fields[1].is_empty()
            || line.chars().any(|ch| ch.is_control() && ch != '\t')
        {
            return Err("Expected TSV: index, name, optional red/green/blue and network".into());
        }
        let id = fields[0].parse::<u16>()?;
        if id == 0 {
            continue;
        }
        let color = if fields.len() >= 5 {
            [fields[2].parse()?, fields[3].parse()?, fields[4].parse()?]
        } else {
            COLORS[labels.len() % COLORS.len()]
        };
        let label = Label {
            name: fields[1].into(),
            color,
            network: fields.get(5).unwrap_or(&"").to_string(),
        };
        if labels.insert(id, label).is_some() {
            return Err(format!("Duplicate atlas ID {id}").into());
        }
    }
    Ok(labels)
}

fn cache() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("BRAINTERM_ATLASES") {
        return Ok(dir.into());
    }
    Ok(PathBuf::from(env::var_os("HOME").ok_or("Set BRAINTERM_ATLASES")?).join(".cache/brainterm"))
}

fn preset(name: &str) -> bool {
    matches!(name, "aal" | "power264" | "yeo7" | "yeo17")
        || (1..=10).any(|size| name == format!("schaefer{}00", size))
}

impl Options {
    pub fn resolve(&self, scan: Option<&str>) -> Result<Option<Region>> {
        if self.network.is_some() && self.region.is_some() {
            return Err("Select either --network or --region".into());
        }
        if self.radius.is_some() && self.atlas.as_deref() != Some("power264") {
            return Err("--radius applies to power264".into());
        }
        let Some(name) = self.atlas.as_deref() else {
            if self.labels.is_some() || self.network.is_some() {
                return Err("Supply --atlas first".into());
            }
            if scan.is_some() && self.region.is_some() {
                return Err(
                    "--region only works with the built-in atlas or a matching custom --atlas"
                        .into(),
                );
            }

            return self.region.as_deref().map(Region::load).transpose();
        };
        if self.network.as_deref() == Some("") || self.region.as_deref() == Some("") {
            return Err("Empty selection".into());
        }
        let (grid, mut labels) = if preset(name) {
            if scan.is_some() || self.labels.is_some() {
                return Err(
                    "Presets require the built-in demo. Use a registered label file with your scan"
                        .into(),
                );
            }
            let dir = cache()?;
            let required = |file: String| -> Result<PathBuf> {
                let path = dir.join(file);
                if !path.is_file() {
                    return Err(format!("Missing {name}: call brainterm.prepare('{name}')").into());
                }
                Ok(path)
            };
            if name == "power264" {
                power(
                    &fs::read_to_string(required("power_2011.csv".into())?)?,
                    self.radius.unwrap_or(5),
                )?
            } else {
                let mut bytes = Vec::new();
                GzDecoder::new(fs::File::open(required(format!("{name}.grid.gz"))?)?)
                    .take((COUNT * 2 + 1) as u64)
                    .read_to_end(&mut bytes)?;
                if bytes.len() != COUNT * 2 {
                    return Err("Invalid atlas cache size".into());
                }
                let grid = bytes
                    .chunks_exact(2)
                    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                    .collect();
                (
                    grid,
                    table(&fs::read_to_string(required(format!("{name}.tsv"))?)?)?,
                )
            }
        } else {
            let grid = self
                .grid
                .as_ref()
                .ok_or("Unknown atlas or missing custom grid")?;
            if grid.len() != COUNT || scan.is_none() {
                return Err("Custom labels require a matching MRI".into());
            }
            let labels = table(self.labels.as_deref().unwrap_or(""))?;
            (grid.clone(), labels)
        };
        let mut present = vec![false; 65536];
        for &id in &grid {
            present[id as usize] = true
        }
        labels.retain(|id, _| present[*id as usize]);
        for (id, _) in present
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, exists)| **exists)
        {
            labels.entry(id as u16).or_insert_with(|| Label {
                name: format!("label-{id}"),
                color: COLORS[(id - 1) % COLORS.len()],
                network: String::new(),
            });
        }
        let mut colors = vec![None; 65536];
        for (id, label) in labels {
            let bilateral = label.name.trim_end_matches("_L").trim_end_matches("_R");
            if let Some(query) = &self.region {
                if !query.eq_ignore_ascii_case(&label.name)
                    && !query.eq_ignore_ascii_case(bilateral)
                    && query != &id.to_string()
                {
                    continue;
                }
            }
            if self
                .network
                .as_ref()
                .is_some_and(|network| !network.eq_ignore_ascii_case(&label.network))
            {
                continue;
            }
            colors[id as usize] = Some(if self.region.is_some() {
                [255, 145, 56]
            } else {
                label.color
            });
        }
        let points = points(&grid, &colors);
        if points.is_empty() {
            return Err("No matching voxels. Check the region name or label ID".into());
        }
        let title = if preset(name) { name } else { "custom" };
        Ok(Some(Region {
            name: title.into(),
            points,
        }))
    }
}

fn points(grid: &[u16], colors: &[Option<Color>]) -> Vec<Point> {
    let mut result = Vec::new();
    for (at, &id) in grid.iter().enumerate() {
        let Some(color) = colors[id as usize] else {
            continue;
        };
        let pos = [
            at / (SIZE[1] * SIZE[2]),
            at / SIZE[2] % SIZE[1],
            at % SIZE[2],
        ];
        let mut point = [128u8; 6];
        for axis in 0..3 {
            let stride = [SIZE[1] * SIZE[2], SIZE[2], 1][axis];
            point[axis] = pos[axis] as u8;
            let low = pos[axis] > 0 && grid[at - stride] == id;
            let high = pos[axis] + 1 < SIZE[axis] && grid[at + stride] == id;
            point[axis + 3] = (128 + 72 * (low as i16 - high as i16)) as u8;
        }
        result.push(Point {
            geometry: point,
            id,
            color: Some(color),
        });
    }
    result
}

fn power(csv: &str, radius: u8) -> Result<(Vec<u16>, Table)> {
    if !(1..=12).contains(&radius) {
        return Err("Power radius must be 1 to 12 mm".into());
    }
    let mut grid = vec![0u16; COUNT];
    let mut distances = vec![255u8; COUNT];
    let mut labels = Table::new();
    let radius = i32::from(radius);
    for line in csv.lines().skip(1) {
        let values = line
            .split(',')
            .map(|v| v.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let [id, x, y, z]: [i32; 4] = values.try_into().map_err(|_| "Invalid Power CSV")?;
        if !(1..=264).contains(&id)
            || !(-98..=98).contains(&x)
            || !(-134..=98).contains(&y)
            || !(-72..=116).contains(&z)
        {
            return Err("Invalid Power coordinate or ID".into());
        }
        let center = [x + 98, y + 134, z + 72];
        labels.insert(
            id as u16,
            Label {
                name: format!("ROI-{id}"),
                color: [255, 176, 68],
                network: String::new(),
            },
        );
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                for dz in -radius..=radius {
                    let distance = dx * dx + dy * dy + dz * dz;
                    if distance > radius * radius {
                        continue;
                    }
                    let coords = [
                        (center[0] + dx) as usize,
                        (center[1] + dy) as usize,
                        (center[2] + dz) as usize,
                    ];
                    if (0..3).any(|axis| coords[axis] >= SIZE[axis]) {
                        continue;
                    }
                    let at = index(coords[0], coords[1], coords[2]);
                    if distance < distances[at] as i32 {
                        grid[at] = id as u16;
                        distances[at] = distance as u8;
                    }
                }
            }
        }
    }
    if labels.len() != 264 {
        return Err("Expected 264 distinct Power nodes".into());
    }
    Ok((grid, labels))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_table() {
        let labels = table("index\tname\n4101\tHippocampus_L\t211\t56\t19\tLimbic").unwrap();
        assert_eq!(labels[&4101].network, "Limbic");
        assert_eq!(labels[&4101].color, [211, 56, 19]);
        assert!(table("1\ta\n1\tb").is_err());
        assert!(table("2\tname\t300\t2\t0").is_err());
    }
    #[test]
    fn sphere_coordinates_and_extent() {
        let mut csv = String::from("ROI,X,Y,Z\n");
        for id in 1..=264 {
            csv.push_str(&format!("{id},{},0,0\n", if id == 1 { -25 } else { 25 }));
        }
        let (grid, _) = power(&csv, 3).unwrap();
        assert_eq!(grid[index(73, 134, 72)], 1);
        assert_eq!(grid[index(76, 134, 72)], 1);
        assert_eq!(grid[index(77, 134, 72)], 0);
        assert_eq!(grid[index(123, 134, 72)], 2);
        assert!(power(&csv, 0).is_err());
    }
    #[test]
    fn reject_unregistered_overlay() {
        let options = Options {
            atlas: Some("yeo17".into()),
            ..Options::default()
        };
        assert!(options.resolve(Some("subject.nii")).is_err());
    }
}
