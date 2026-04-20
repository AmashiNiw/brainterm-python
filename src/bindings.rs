use crate::{export, interactive, raster, View, Volume};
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
}

#[pymethods]
impl Renderer {
    #[new]
    #[pyo3(signature=(threshold, data=None))]
    fn new(py: Python<'_>, threshold: u8, data: Option<&[u8]>) -> PyResult<Self> {
        let anatomy = data.map(<[u8]>::to_vec);
        let volume = py.detach(move || {
            match anatomy {
                Some(data) => Volume::from_grid(data, threshold),
                None => Volume::demo(),
            }
            .map_err(invalid)
        })?;
        Ok(Self { volume })
    }
    fn frame<'py>(
        &self,
        py: Python<'py>,
        yaw: f32,
        pitch: f32,
        zoom: f32,
        axis: Option<usize>,
        offset: i32,
    ) -> PyResult<Bound<'py, PyBytes>> {
        if !yaw.is_finite()
            || !(-90.0..=90.0).contains(&pitch)
            || !(0.45..=3.).contains(&zoom)
            || axis.is_some_and(|index| index > 2)
            || !(-70..=70).contains(&offset)
        {
            return Err(invalid("Invalid angle, zoom or cut position"));
        }
        let view = View {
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
                "Interactive terminal required; use .widget() or .export() instead",
            ));
        }
        py.detach(|| interactive(&self.volume))?;
        Ok(())
    }
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Renderer>()?;

    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
