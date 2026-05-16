use crate::{atlas, export, interactive, raster, region, View, Volume};
use pyo3::{
    exceptions::{PyRuntimeError, PyValueError},
    prelude::*,
    types::PyBytes,
};
use std::{io::IsTerminal, path::PathBuf};

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

#[pyclass]
struct Renderer {
    volume: Volume,
    options: atlas::Options,
    custom: bool,
}

#[pymethods]
impl Renderer {
    #[new]
    #[pyo3(signature=(threshold, data=None, atlas=None, grid=None, labels=None, radius=None))]
    fn new(
        py: Python<'_>,
        threshold: u8,
        data: Option<&[u8]>,
        atlas: Option<String>,
        grid: Option<&[u8]>,
        labels: Option<String>,
        radius: Option<u8>,
    ) -> PyResult<Self> {
        let custom = data.is_some();
        let anatomy = data.map(<[u8]>::to_vec);
        let grid = grid.map(|bytes| {
            bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect()
        });
        let volume = py.detach(move || {
            match anatomy {
                Some(data) => Volume::from_grid(data, threshold),
                None => Volume::demo(),
            }
            .map_err(invalid)
        })?;
        Ok(Self {
            volume,
            options: atlas::Options {
                atlas,
                grid,
                labels,
                radius,
                ..Default::default()
            },
            custom,
        })
    }

    #[pyo3(signature=(name=None,network=None))]
    fn select(
        &mut self,
        py: Python<'_>,
        name: Option<String>,
        network: Option<String>,
    ) -> PyResult<()> {
        self.options.region = name;
        self.options.network = network;
        let selected = py.detach(|| {
            self.options
                .resolve(self.custom.then_some("scan"))
                .map_err(invalid)
        })?;
        self.volume.label = selected
            .as_ref()
            .map(|item| item.name.clone())
            .unwrap_or_else(|| {
                if self.custom {
                    "scan".into()
                } else {
                    "ICBM 152".into()
                }
            });
        self.volume.region = selected;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn set_maps(
        &mut self,
        py: Python<'_>,
        lookup: &[u8],
        values: &[u8],
        frames: usize,
        delay: u16,
        threshold: u8,
        bold: bool,
    ) -> PyResult<()> {
        let maps = py
            .detach(|| {
                crate::maps::Maps::new(&self.volume.data, threshold, lookup, values, frames, delay)
            })
            .map_err(invalid)?;
        self.volume.maps = Some(maps);
        self.volume.label = if bold { "BOLD %".into() } else { "stat".into() };
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature=(yaw,pitch,zoom,axis,offset,frame=0))]
    fn frame<'py>(
        &self,
        py: Python<'py>,
        yaw: f32,
        pitch: f32,
        zoom: f32,
        axis: Option<usize>,
        offset: i32,
        frame: usize,
    ) -> PyResult<Bound<'py, PyBytes>> {
        if !yaw.is_finite()
            || !(-90.0..=90.0).contains(&pitch)
            || !(0.45..=3.).contains(&zoom)
            || axis.is_some_and(|index| index > 2)
            || !(-70..=70).contains(&offset)
        {
            return Err(invalid("Invalid angle, zoom or cut position"));
        }
        if frame >= self.volume.maps.as_ref().map_or(1, |m| m.frames) {
            return Err(invalid("Frame out of range"));
        }
        let view = View {
            frame,
            yaw: yaw.to_radians(),
            pitch: pitch.to_radians(),
            axis,
            offset,
            zoom,
            spin: false,
        };
        let rgb = py.detach(|| raster(&self.volume, &view, 152, 144));
        Ok(PyBytes::new(py, rgb.as_flattened()))
    }

    fn gif<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let data = py.detach(|| export::encode(&self.volume).map_err(invalid))?;
        Ok(PyBytes::new(py, &data))
    }

    fn save(&self, py: Python<'_>, path: PathBuf) -> PyResult<()> {
        py.detach(|| {
            export::save(&self.volume, &path).map_err(|err| {
                match err.downcast::<std::io::Error>() {
                    Ok(io) => PyErr::from(*io),
                    Err(err) => invalid(err),
                }
            })
        })
    }

    fn terminal(&self, py: Python<'_>) -> PyResult<()> {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return Err(PyRuntimeError::new_err(
                "Interactive terminal required; use .render() or .export() instead",
            ));
        }
        py.detach(|| interactive(&self.volume))?;
        Ok(())
    }
}

#[pyfunction]
fn regions() -> Vec<String> {
    region::names().lines().map(str::to_owned).collect()
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Renderer>()?;
    module.add_function(wrap_pyfunction!(regions, module)?)?;
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
