"""Interactive brain MRI rendering backed by Rust."""
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy.ndimage import affine_transform

from ._native import Renderer, __version__

__all__ = ["Brain", "view", "__version__"]

_SHAPE = (197, 233, 189)
_CENTER = np.array([98, 118, 80])
_PLANES = {None: None, "sagittal": 0, "coronal": 1, "axial": 2}


def _image(source, affine=None):
    if isinstance(source, np.ndarray):
        matrix = np.eye(4) if affine is None else np.asarray(affine, dtype=float)
        data = source
    else:
        if affine is not None:
            raise ValueError("affine is only for NumPy arrays")
        image = source if isinstance(source, nib.spatialimages.SpatialImage) else nib.load(source)
        if len(image.shape) != 3 or np.prod(image.shape) > 64 * 1024**2:
            raise ValueError("Expected a 3D image of at most 64 Mi voxels")
        data, matrix = np.asanyarray(image.dataobj), image.affine
    if data.ndim != 3 or min(data.shape) < 2 or data.size > 64 * 1024**2:
        raise ValueError("Expected a 3D image of at most 64 Mi voxels")
    if data.dtype.kind not in "buif" or not np.isfinite(data).all():
        raise ValueError("Expected finite real voxel values")
    if matrix is None or matrix.shape != (4, 4) or not np.isfinite(matrix).all() or not np.allclose(matrix[3], [0, 0, 0, 1]):
        raise ValueError("Expected a finite 4x4 affine")
    return data, matrix


def _sample(data, affine):
    linear = affine[:3, :3]
    origin = (np.array(data.shape) - 1) / 2
    step = (np.abs(linear) @ origin).max() / 76
    try:
        transform = np.linalg.inv(linear) * step
    except np.linalg.LinAlgError as exc:
        raise ValueError("Singular affine") from exc
    sampled = affine_transform(data, transform, origin - transform @ _CENTER,
                               output_shape=_SHAPE, order=0, mode="grid-constant")
    return sampled.tobytes()


class Brain:
    """Load the demo, a NIfTI path, a NiBabel image or a 3D array in RAS order."""

    def __init__(self, source=None, *, affine=None, threshold=75):
        if type(threshold) is not int or not 1 <= threshold <= 255:
            raise ValueError("threshold must be an integer in 1..255")
        anatomy = None
        if source is not None:
            data, matrix = _image(source, affine)
            peak = data.max()
            if peak <= 0:
                raise ValueError("No positive signal")
            anatomy = _sample((np.clip(data / peak, 0, 1) * 255).astype(np.uint8), matrix)
        elif affine is not None or threshold != 75:
            raise ValueError("affine and threshold require a scan")
        self._renderer = Renderer(threshold, anatomy)

    def render(self, *, yaw=0, pitch=17, zoom=1, plane=None, offset=0):
        """Return a 144 × 152 × 3 RGB array. Angles in degrees; offset in display voxels."""
        if plane not in _PLANES:
            raise ValueError("plane must be sagittal, coronal, axial or None")
        rgb = self._renderer.frame(yaw, pitch, zoom, _PLANES[plane], offset)
        return np.frombuffer(rgb, dtype=np.uint8).reshape(144, 152, 3)

    def gif(self):
        """Return a 96-frame looping GIF as bytes."""
        return self._renderer.gif()

    def export(self, filename):
        """Write a rotation, refusing to overwrite existing files."""
        path = Path(filename)
        if path.exists():
            raise FileExistsError(path)
        self._renderer.save(path)
        return path

    def show(self):
        """Open the interactive viewer in a truecolor terminal."""
        self._renderer.terminal()


def view(source=None, **options):
    """Construct and show a Brain."""
    return Brain(source, **options).show()
