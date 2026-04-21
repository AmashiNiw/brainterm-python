import nibabel as nib
import numpy as np
import pytest

import brainterm as bt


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
