# Atlas and recording

The built-in demo derives from the [ICBM 152 nonlinear symmetric 2009a atlas](https://www.bic.mni.mcgill.ca/ServicesAtlases/ICBM152NLin2009)
distributed via [Nilearn](https://github.com/nilearn/nilearn/tree/main/nilearn/datasets/data).
See the atlas page for citations, permission and warranty terms.

Copyright (C) 1993–2004 Louis Collins, McConnell Brain Imaging Centre, Montreal Neurological Institute, McGill University.

The MIT license covers the code, not the bundled atlas derivatives
(`brain.bin`, `atlas.gz` and the MRI imagery in the demo). Keep the copyright
notice above when redistributing them.

## Region labels

The optional overlays use the [Mindboggle DKT31 labels](https://github.com/templateflow/tpl-MNI152NLin2009cAsym/blob/master/atlas-DKT31_description.json)
by [Klein and Tourville (2012)](https://doi.org/10.3389/fnins.2012.00171),
curated by O. Esteban in TemplateFlow, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The derived region data in `regions.gz` retain that attribution and license.
The MIT license applies to code.

The region preparation script uses SimpleITK.
It checks SHA-256 digests for the 2 mm label volume, the 2009c asymmetric T1
and BrainTerm's 2009a symmetric T1. After aligning the images in physical
space, it histogram-matches their intensities and fits a diffeomorphic Demons
displacement field at 2 mm. Nearest-neighbor resampling transfers the integer
labels to the 1 mm demo grid. The packed subset stores the original label ID,
voxel coordinates and smoothed normals. This is an approximate registration
between population templates, not an individual segmentation.

## Optional presets

These are separate local downloads, not part of the MIT-licensed code.
Check each upstream source before redistributing data or derivatives.

- [AAL for SPM12](https://zenodo.org/records/24626595), Tzourio-Mazoyer et al.
  The archive's GIN readme describes GPL terms. IDs are non-contiguous;
  the viewer assigns illustrative colors, which repeat.
- [Schaefer et al. 2018](https://github.com/ThomasYeoLab/CBIG/tree/v0.14.3-Update_Yeo2011_Schaefer2018_labelname/stable_projects/brain_parcellation/Schaefer2018_LocalGlobal),
  2 mm FSL MNI152 volumes and seven-network lookup tables. See the CBIG license.
- [Yeo et al. 2011](https://zenodo.org/records/24531234), liberal masks and
  original color tables (Zenodo lists CC BY 4.0).
- [Power et al. 2011](https://doi.org/10.1016/j.neuron.2011.09.006),
  [264 MNI coordinates via Nilearn](https://github.com/nilearn/nilearn/blob/main/nilearn/datasets/data/power_2011.csv).
  Sphere colors do not encode networks.

Unlike the bundled DKT subset, these presets use MNI physical coordinates
without nonlinear correction between template variants. Dense maps use nearest
neighbors on the 1 mm demo grid (RAS origin at voxel 98,134,72). A shared
MNI frame doesn't guarantee matching cortical boundaries. Use for qualitative
exploration only. For precise alignment, provide a registered scan/label pair.

## fMRI example

[NeuroSpin Localizer, subject 12069](https://osf.io/2bqxn/) via
[Nilearn](https://nilearn.github.io/stable/modules/generated/nilearn.datasets.fetch_localizer_first_level.html).
See [Pinel et al. (2007)](https://doi.org/10.1186/1471-2202-8-91) for the task.
The scan and events are downloaded separately and are not bundled with BrainTerm.

The preprocessed MNI305 run has 128 volumes and 80 events. The example uses
the repetition time (2.4 s) and slice timing reference (0.5) provided by
Nilearn. The downloaded NIfTI header gives 1 s for the fourth axis.
The demo uses an EPI mask and 6 mm FWHM spatial smoothing. Playback is
accelerated to 10 volumes per second. It shows percent signal change from
each voxel's mean, with no temporal filtering in the display step.

The second GIF rotates a single participant's Z map over their mean EPI.
The first-level GLM uses the original event timings, a Glover HRF, 6 mm
FWHM smoothing, cosine drift terms (0.01 Hz high-pass) and AR(1) noise.
The contrast is the average of horizontal and vertical checkerboards
minus sentence listening. The display cutoff is |Z| ≥ 3.1, uncorrected.
Neither GIF supports group inference or a clinical interpretation.
