from io import BytesIO

import brainterm as bt
import nibabel as nib
import numpy as np
import pytest
from PIL import Image


def test_demo(tmp_path):
    brain = bt.Brain()
    frame = brain.render()
    assert frame.shape == (144, 152, 3)
    assert not np.array_equal(frame, brain.render(yaw=45))
    assert not np.array_equal(frame, brain.render(plane="sagittal"))
    output = brain.export(tmp_path / "demo.gif")
    with Image.open(output) as image:
        assert image.n_frames == 96 and image.info["loop"] == 0
    with pytest.raises(FileExistsError):
        brain.export(output)


def test_array_image_and_path(tmp_path):
    data = np.zeros((25, 26, 27), dtype="f4")
    data[4:11, 3:19, 2:21] = 1
    affine = np.diag([-1., 1., 2., 1.])
    image = nib.Nifti1Image(data, affine)
    path = tmp_path / "scan.nii.gz"
    nib.save(image, path)
    expected = bt.Brain(image).render()
    assert np.array_equal(expected, bt.Brain(data, affine=affine).render())
    assert np.array_equal(expected, bt.Brain(path).render())
    assert not np.array_equal(expected, bt.Brain(data).render())
    assert Image.open(BytesIO(bt.Brain(data).gif())).size == (456, 432)


@pytest.mark.parametrize("data", [np.ones((3, 3)), np.zeros((4, 4, 4)),
                                  np.full((5, 5, 5), np.nan), np.ones((3, 3, 3, 2, 2))])
def test_bad_input(data):
    with pytest.raises(ValueError):
        bt.Brain(data)
