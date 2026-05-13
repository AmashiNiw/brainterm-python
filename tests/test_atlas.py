import brainterm as bt
import nibabel as nib
import numpy as np
import pytest


def test_highlight():
    assert "hippocampus" in bt.regions()
    brain = bt.Brain()
    snapshot = brain.render()
    assert not np.array_equal(snapshot, brain.highlight("hippocampus").render())
    assert np.array_equal(snapshot, brain.highlight().render())
    with pytest.raises(ValueError):
        brain.highlight("unknown")


def test_custom():
    data = np.ones((10, 10, 10))
    labels = np.zeros_like(data)
    labels[:4] = 300
    brain = bt.Brain(data, atlas=labels, labels={300: "left"})
    np.testing.assert_array_equal(brain.highlight("left").render(), brain.highlight(300).render())
    shifted = nib.Nifti1Image(labels, np.diag([2, 2, 2, 1]))
    with pytest.raises(ValueError, match="identical grids"):
        bt.Brain(data, atlas=shifted)
    with pytest.raises(ValueError):
        bt.Brain(data, atlas="aal")


def test_nilearn():
    from nilearn.datasets import load_mni152_template
    from nilearn.image import math_img

    template = load_mni152_template(resolution=4)
    mask = math_img("(img > 0.75).astype(np.int16)", img=template)
    brain = bt.Brain(template, atlas=mask, region=1)
    assert brain.render().shape == (144, 152, 3)


@pytest.mark.parametrize(("kind", "ext"), [
    (nib.Nifti1Image, ".nii"), (nib.Nifti1Image, ".nii.gz"),
    (nib.Nifti2Image, ".nii"), (nib.Nifti2Image, ".nii.gz"),
    (nib.MGHImage, ".mgh"), (nib.MGHImage, ".mgz"),
    (nib.AnalyzeImage, ".hdr"), (nib.AnalyzeImage, ".img"),
])
def test_scan_and_label_paths(tmp_path, kind, ext):
    scan, labels = (tmp_path / (name + ext) for name in ("scan", "labels"))
    data = np.zeros((14, 15, 16), dtype=np.uint8)
    data[2:10, 3:12, 2:13] = 1
    nib.save(kind(data, np.eye(4)), scan)
    data[6:] = 0
    nib.save(kind(data, np.eye(4)), labels)
    opts = {"labels": {1: "left"}, "region": "left"}
    expected = bt.Brain(nib.load(scan), atlas=nib.load(labels), **opts).render()
    for form in (str, type(scan)):
        np.testing.assert_array_equal(
            bt.Brain(form(scan), atlas=form(labels), **opts).render(), expected)
