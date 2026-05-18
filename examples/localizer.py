"""Reproduce both demos with brainterm, nilearn 0.14 and the public NeuroSpin run."""

import argparse
from pathlib import Path

import brainterm as bt
import nibabel as nib
import numpy as np
import pandas as pd
from nilearn.datasets import fetch_localizer_first_level
from nilearn.glm.first_level import FirstLevelModel
from nilearn.image import smooth_img
from nilearn.masking import compute_epi_mask


def prepare(directory):
    data = fetch_localizer_first_level(data_dir=directory)
    run = nib.load(data.epi_img)
    events = pd.read_csv(data.events, sep="\t")
    mask = compute_epi_mask(run)
    # Use the study timing supplied by Nilearn, not the generic header interval.
    model = FirstLevelModel(
        t_r=data.t_r,
        slice_time_ref=data.slice_time_ref,
        mask_img=mask,
        smoothing_fwhm=6,
        noise_model="ar1",
        hrf_model="glover",
        drift_model="cosine",
        high_pass=0.01,
    )
    model.fit(run, events=events)
    z = model.compute_contrast(
        "(horizontal_checkerboard + vertical_checkerboard) / 2 - sentence_listening",
        output_type="z_score",
    )
    signal = smooth_img(run, 6).get_fdata(dtype=np.float32)
    signal[~np.asarray(mask.dataobj, dtype=bool)] = 0
    return nib.Nifti1Image(signal, run.affine), z


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, help="Nilearn data directory")
    parser.add_argument("--out", type=Path, default=Path("localizer-demo"))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    bold, z = prepare(args.data)
    mean = nib.Nifti1Image(np.asarray(bold.dataobj).mean(axis=-1), bold.affine)
    movie = bt.Brain(bold, stat_threshold=1.1, vmax=2, fps=10)
    movie.export(args.out / "bold.gif")
    contrast = bt.Brain(mean, stat_map=z, stat_threshold=3.1, vmax=7)
    contrast.export(args.out / "checkerboard.gif")


if __name__ == "__main__":
    main()
