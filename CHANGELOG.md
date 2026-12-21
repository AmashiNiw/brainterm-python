# Python package milestones

Versions 0.1.0 and 0.2.0 were development milestones.

## 0.4.1

- Fix scrambled colors in Apple Terminal by switching to the 256-color palette.
- Keep RGB output in truecolor terminals. Set `BRAINTERM_COLOR=256` or
  `BRAINTERM_COLOR=truecolor` to override detection in remote sessions.

## 0.4.0

- Play 4D fMRI in the terminal and Jupyter, select frames and export a time series.
- Overlay signed 3D or 4D statistical maps on a registered scan.
- Open FreeSurfer and Analyze label paths passed as strings, and document supported formats.

## 0.3.0.post1

Add the atlas gallery and examples for exporting GIFs.

## 0.3.0

Interactive Jupyter controls for rotation, tilt, zoom and slice position.

## 0.2.0

Named regions, optional atlas downloads, registered overlays and Nilearn support.
Correct the sampling boundary for small images.

## 0.1.0

Python bindings for the Rust terminal viewer, RGB frames and native GIF export.
Accept file paths, NumPy arrays and NiBabel images.
