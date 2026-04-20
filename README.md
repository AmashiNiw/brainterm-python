# BrainTerm for Python

Explore 3D MRI data in a terminal or notebook and export rotating GIFs.

Install from this directory with `python -m pip install .` (Python 3.10+ and
a current stable Rust toolchain). A prebuilt wheel needs no Rust installation.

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

The code is MIT licensed. See DATA.md for the separate MRI attribution.
