# BrainTerm for Python

Explore MRI scans in your terminal or a Jupyter notebook. Play a 4D fMRI run, inspect a statistical map or highlight a region.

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

## Statistical overlays

![Rotating Z map comparing checkerboards with spoken sentences](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/fmri/checkerboard.gif)

In this single-participant NeuroSpin run, orange shows a stronger response to checkerboards and blue a stronger response to spoken sentences. The display shows |Z| ≥ 3.1, uncorrected.

Use a registered map on the same grid as a 3D reference scan. The map can contain signed Z scores, t statistics, effect estimates or a time series of maps.

```python
import brainterm as bt

contrast = bt.Brain("mean_epi.nii.gz", stat_map="z.nii.gz",
                    stat_threshold=3.1, vmax=7)
contrast.export("contrast.gif")
```

The surface view projects the strongest absolute value along each line of sight, so a deep focus can appear over the surface. Use a cut to inspect only the selected slice.

- `stat_threshold` hides magnitudes below the cutoff. `vmax` sets the symmetric color limits. Both use the map's original units. These are display settings, not statistical corrections.
- A 3D map defaults to an absolute cutoff of zero and scales to its largest magnitude. A 4D map shares one scale across all frames. A BOLD run supplied directly defaults to 1% and ±5%.
- Anatomy and maps must match in shape and affine. Arrays supplied as maps inherit the reference affine. Use a separate view for atlas labels.
- The viewer loads the run into memory. It accepts up to 67,108,864 voxels per volume and 268,435,456 voxels across all volumes.

## 4D fMRI playback

![Terminal playback of all 128 BOLD volumes with a frame counter and keyboard controls](https://raw.githubusercontent.com/AmashiNiw/brainterm-python/main/docs/fmri/terminal.gif)

The same run plays at 10 volumes per second. The camera stays still as the signal changes.

Pass a preprocessed BOLD run with time on the last axis. Use positive, non-centered signal intensities.

```python
import brainterm as bt

movie = bt.Brain("bold.nii.gz", stat_threshold=1.1, vmax=2, fps=10)
movie.show()
frame = movie.render(frame=0, plane="axial", pitch=90)
movie.export("bold.gif")
```

The background is the temporal mean. Each voxel shows its percent change from that mean. Orange indicates an increase and blue a decrease. The example hides changes below 1.1% and saturates at ±2%. The scale stays fixed through the run. Signal fluctuations alone do not establish task activation.

In the terminal, press `Space` to pause, `,` or `.` to step backward or forward, and `s` to toggle rotation independently. In Jupyter, use Play or drag the frame slider. Python frame indices start at zero. `movie.n_frames` gives the number of volumes. Playback speed is independent of the scan repetition time.

[Reproduce the NeuroSpin examples](https://github.com/AmashiNiw/brainterm-python/blob/main/examples/localizer.py) with `python examples/localizer.py` from a checkout with BrainTerm and Nilearn 0.14 installed. The script fetches one public run and its events, then exports playback and a checkerboard versus speech contrast. See [data and methods](https://github.com/AmashiNiw/brainterm-python/blob/main/DATA.md#fmri-example).

## Terminal

```python
import brainterm as bt

bt.view("scan.nii.gz")
```

BrainTerm uses 256 colors in Apple Terminal and full RGB in terminals
that advertise truecolor. If a remote session hides the terminal's
capabilities, set `BRAINTERM_COLOR` to `256` or `truecolor` before opening
the viewer.

```sh
BRAINTERM_COLOR=256 python -c 'import brainterm as bt; bt.view()'
BRAINTERM_COLOR=truecolor python -c 'import brainterm as bt; bt.view()'
```

This setting only affects the terminal. Notebook views, RGB arrays and GIF
exports use the same pixels in either mode.

Use the arrow keys to rotate and `+` or `-` to zoom. Press `Space` to pause or resume, `c` to cycle through cut planes, `[` or `]` to move the cut, and `q` to quit.

## Jupyter

```bash
python -m pip install "brainterm[notebook]"
```

```python
import brainterm as bt

brain = bt.Brain(region="thalamus")
brain.widget()
```

Use the sliders to rotate, tilt, zoom and move the slice. `brain.show()` detects Jupyter automatically. To choose explicitly, pass `backend="terminal"` or `backend="notebook"`. GIFs show a full rotation for static data. For a time series they play each volume in order with a fixed camera.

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

BrainTerm also accepts deterministic Nilearn atlases with a 3D label image and an optional lookup table. If the grids differ, register the images first, then resample labels with nearest-neighbor interpolation. Probabilistic 4D atlases are unsupported.

## License

[MIT](https://github.com/AmashiNiw/brainterm-python/blob/main/LICENSE) for the code.
See [MRI data and atlas credits](https://github.com/AmashiNiw/brainterm-python/blob/main/DATA.md) for data sources and terms.
