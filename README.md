# BrainTerm for Python

Explore 3D MRI data in a terminal or notebook and export rotating GIFs.

Install with `python -m pip install brainterm` on Python 3.10 or newer.
Building from source with `python -m pip install .` requires Rust.

```python
import brainterm as bt

brain = bt.Brain()
frame = brain.render(yaw=45, plane="sagittal")
brain.export("demo.gif")
brain.show()
```

Pass a NIfTI path, NiBabel image or a 3D NumPy array to `Brain`. Arrays default
to an identity affine. Supply `affine=` for actual orientation and spacing.
The viewer resamples onto a coarse grid and thresholds positive signal.
Use skull-stripped data. This is for exploration, not diagnosis.

Use `bt.view("scan.nii.gz")` in a truecolor terminal. Arrows rotate, + and -
zoom, space toggles spin, c cycles cuts, brackets move the plane, q quits.

The code is MIT licensed. See [DATA.md](https://github.com/AmashiNiw/brainterm-python/blob/main/DATA.md) for the separate MRI attribution.

## Jupyter

Install the extra with `python -m pip install "brainterm[notebook]"`.
In a notebook cell, run:

```python
import brainterm as bt
brain = bt.Brain(region="hippocampus")
brain.widget()
```

Rotate, zoom or select a plane and move the slice slider. `brain.show()`
detects a Jupyter kernel automatically. For explicit routing use
`brain.show(backend="terminal")` or `brain.show(backend="notebook")`.
GIF export is a full rotation independent of widget controls.

## Atlases

```python
brain = bt.Brain(region="hippocampus")
brain.highlight("thalamus").export("thalamus.gif")

bt.prepare("schaefer400")  # explicit one-time download
brain = bt.Brain(atlas="schaefer400")
brain.highlight(network="Default")
```

Use `bt.regions()` for the seven bundled names. Optional presets are aal,
schaefer100 through schaefer1000 (steps of 100), yeo7, yeo17 and power264.
Template alignment is approximate. Presets never overlay a personal scan.

For your own registered labels, pass `bt.Brain(scan, atlas=mask, labels={1: "ROI"})`.
A label array inherits the scan affine. A NiBabel label image must match the
scan grid. Deterministic Nilearn atlas objects with a 3D maps image and
optional lut are accepted; resample to the scan grid with nearest neighbors
only after registration. Do not use probabilistic 4D maps.
