# BrainTerm for Python

Rotate a 3D brain MRI in your terminal or a Jupyter notebook. Highlight a region, cut through a scan, or export a looping GIF.

![Python terminal showing a rotating brain MRI, a sagittal slice and both hippocampi highlighted in orange](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/terminal.gif)

```bash
python -m pip install brainterm
```

Run this in Python 3.10 or newer. The example MRI is included.

```python
import brainterm as bt

bt.view()
```

Press `c` for a sagittal slice and `[` or `]` to move it. Press `q` to return to Python, then run `bt.view(region="hippocampus")` for the highlighted view.

Building from source requires Rust.

## Atlas gallery

Compare anatomical regions in AAL with functional networks in Yeo. All six views use the same ICBM 152 template.

| Hippocampus | AAL | Power 264 |
|:---:|:---:|:---:|
| ![Both hippocampi in orange](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/hippocampus.gif) | ![Anatomical regions from AAL](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/aal.gif) | ![Power coordinates drawn as spheres](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/power264.gif) |
| **Schaefer 400** | **Yeo 7** | **Yeo 17** |
| ![Schaefer parcels colored by network](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/schaefer400.gif) | ![Seven cortical networks](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/yeo7.gif) | ![Seventeen cortical networks](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/atlas/yeo17.gif) |

The MRI and seven named regions come with the package. You can export a rotation of the hippocampus offline.

```python
import brainterm as bt

brain = bt.Brain(region="hippocampus")
brain.export("hippocampus.gif")
brain.show()
```

For the other five views, run this once to cache the atlases and export a GIF for each one.

```python
import brainterm as bt

for name in ("aal", "power264", "schaefer400", "yeo7", "yeo17"):
    bt.prepare(name)
    bt.Brain(atlas=name).export(f"{name}.gif")
```

To isolate the default mode network in Schaefer 400, select it by name.

```python
brain = bt.Brain(atlas="schaefer400")
brain.highlight(network="Default").export("default.gif")
```

Schaefer resolutions range from `schaefer100` to `schaefer1000` in steps of 100. Use `bt.regions()` to list the built-in regions.

## Terminal

```python
import brainterm as bt

bt.view("scan.nii.gz")
```

In a truecolor terminal, use the arrow keys to rotate and `+` or `-` to zoom. Press `Space` to pause or resume, `c` to cycle through cut planes, `[` or `]` to move the cut, and `q` to quit.

## Jupyter

```bash
python -m pip install "brainterm[notebook]"
```

```python
import brainterm as bt

brain = bt.Brain(region="thalamus")
brain.widget()
```

Use the sliders to rotate, tilt, zoom and move the slice. `brain.show()` detects Jupyter automatically. To choose explicitly, pass `backend="terminal"` or `backend="notebook"`. GIF exports always show a full rotation.

## Your own scans and labels

Use a path (string or `pathlib.Path`), a NiBabel spatial image or a NumPy array. Scan and label paths use the same loader.

| Input | Supported files |
| --- | --- |
| NIfTI-1 and NIfTI-2 | `.nii`, `.nii.gz` |
| FreeSurfer | `.mgh`, `.mgz` |
| Analyze 7.5 | paired `.hdr` and `.img` |

For arrays, pass `affine=` to specify orientation and spacing. The default is the identity matrix. Check orientation before using Analyze files, which lack a full spatial transform. Convert DICOM series to NIfTI first.

```python
import brainterm as bt

brain = bt.Brain("scan.nii.gz", atlas="labels.nii.gz", labels={1: "ROI"})
frame = brain.highlight("ROI").render(yaw=45, plane="sagittal")
```

`render()` returns a 144 × 152 RGB array. Use a skull-stripped scan with positive tissue intensities. The viewer uses a coarse grid for interactive exploration. Do not use it for diagnosis.

Atlas presets use the bundled template and approximate alignment. For a personal scan, supply registered labels on the same grid. A label array inherits the scan affine. A NiBabel label image must match the scan shape and affine.

BrainTerm also accepts deterministic Nilearn atlases with a 3D label image and an optional lookup table. If the grids differ, register the images first, then resample labels with nearest-neighbor interpolation. Probabilistic 4D maps are unsupported.

## License

[MIT](https://github.com/AmashiNiw/brainterm-python/blob/main/LICENSE) for the code.
See [MRI data and atlas credits](https://github.com/AmashiNiw/brainterm-python/blob/main/DATA.md) for data sources and terms.
