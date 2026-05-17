"""Interactive brain MRI rendering backed by Rust."""

from importlib.metadata import version as _version
from math import prod
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy.ndimage import affine_transform

from ._atlases import PRESETS, prepare
from ._native import Renderer, regions

__version__ = _version("brainterm")
__all__ = ["Brain", "__version__", "prepare", "regions", "view"]

_SHAPE = (197, 233, 189)
_CENTER = np.array([98, 118, 80])
_PLANES = {None: None, "sagittal": 0, "coronal": 1, "axial": 2}


def _check_shape(shape, series):
    if (
        len(shape) not in ((3, 4) if series else (3,))
        or min(shape[:3]) < 2
        or prod(shape[:3]) > 64 * 1024**2
        or prod(shape) > 256 * 1024**2
        or min(shape) < 1
    ):
        raise ValueError(
            "Expected a 3D volume or supported 4D time series within size limits"
        )


def _image(source, affine=None, *, series=False):
    if isinstance(source, np.ndarray):
        matrix = np.eye(4) if affine is None else np.asarray(affine, dtype=float)
        data = source
    else:
        if affine is not None:
            raise ValueError("affine is only for NumPy arrays")
        image = (
            source
            if isinstance(source, nib.spatialimages.SpatialImage)
            else nib.load(source)
        )
        _check_shape(image.shape, series)
        data, matrix = np.asanyarray(image.dataobj), image.affine
    _check_shape(data.shape, series)
    if data.dtype.kind not in "buif" or not np.isfinite(data).all():
        raise ValueError("Expected finite real voxel values")
    if (
        matrix is None
        or matrix.shape != (4, 4)
        or not np.isfinite(matrix).all()
        or not np.allclose(matrix[3], [0, 0, 0, 1])
    ):
        raise ValueError("Expected a finite 4x4 affine")
    if np.linalg.matrix_rank(matrix[:3, :3]) < 3:
        raise ValueError("Singular affine")
    return data, matrix


def _sample(data, affine, *, order=0):
    linear = affine[:3, :3]
    origin = (np.array(data.shape) - 1) / 2
    step = (np.abs(linear) @ origin).max() / 76
    try:
        transform = np.linalg.inv(linear) * step
    except np.linalg.LinAlgError as exc:
        raise ValueError("Singular affine") from exc
    sampled = affine_transform(
        data,
        transform,
        origin - transform @ _CENTER,
        output_shape=_SHAPE,
        order=order,
        mode="constant",
    )
    return sampled.tobytes()


def _table(labels):
    if labels is None:
        return None
    if isinstance(labels, (str, Path)):
        return Path(labels).read_text(encoding="utf-8")
    if hasattr(labels, "columns"):
        labels = dict(zip(labels["index"], labels["name"]))
    if not hasattr(labels, "items"):
        raise TypeError("Use a label TSV, ID-to-name mapping or Nilearn lookup table")
    return "".join(f"{index}\t{name}\n" for index, name in labels.items())


class Brain:
    """Load anatomy, a 4D BOLD run, or a registered map on a 3D scan.

    BOLD values are percent change from the voxel mean. Explicit stat_map
    values use their input units. Both share a fixed scale across frames.
    """

    def __init__(
        self,
        source=None,
        *,
        affine=None,
        threshold=75,
        atlas=None,
        labels=None,
        region=None,
        network=None,
        radius=None,
        stat_map=None,
        stat_threshold=None,
        vmax=None,
        fps=8,
    ):
        if type(threshold) is not int or not 1 <= threshold <= 255:
            raise ValueError("threshold must be an integer in 1..255")
        if type(fps) not in (int, float) or not 1 <= fps <= 30:
            raise ValueError("fps must be between 1 and 30")
        self._delay = round(100 / fps)
        self.n_frames = 1
        self.fps = 100 / self._delay
        self.vmax = self.stat_threshold = None
        bold = False
        anatomy = None
        if source is not None:
            data, matrix = _image(source, affine, series=True)
            bold = data.ndim == 4
            if bold:
                if stat_map is not None:
                    raise ValueError("Use a 3D reference scan with stat_map")
                stat_map = data
                data = data.mean(axis=-1, dtype=np.float64)
            if stat_map is not None and any(
                x is not None for x in (atlas, labels, region, network, radius)
            ):
                raise ValueError("Choose either a statistical overlay or an atlas")
            peak = data.max()
            if peak <= 0:
                raise ValueError("No positive signal")
            scaled = (
                np.clip(data.astype(np.float64) / float(peak), 0, 1) * 255
            ).astype(np.uint8)
            anatomy = _sample(scaled, matrix, order=1 if stat_map is not None else 0)
        elif stat_map is not None:
            raise ValueError("Provide a registered 3D scan with stat_map")
        elif affine is not None or threshold != 75:
            raise ValueError("affine and threshold require a scan")
        if stat_map is None and (stat_threshold is not None or vmax is not None):
            raise ValueError("Overlay settings require a 4D scan or stat_map")
        grid = None
        if hasattr(atlas, "maps"):
            if labels is None:
                labels = getattr(atlas, "lut", None)
            atlas = atlas.maps
        if atlas is not None and not (isinstance(atlas, str) and atlas in PRESETS):
            if source is None:
                raise ValueError("Supply a matching scan for a custom atlas")
            mask, transform = _image(
                atlas, matrix if isinstance(atlas, np.ndarray) else None
            )
            if mask.shape != data.shape or not np.allclose(
                matrix, transform, atol=1e-4, rtol=0
            ):
                raise ValueError("Scan and labels must have identical grids")
            if (
                mask.min() < 0
                or mask.max() > 65535
                or not np.array_equal(mask, mask.astype(np.uint16))
            ):
                raise ValueError("Atlas IDs must be integers between 0 and 65535")
            grid = _sample(mask.astype("<u2"), matrix)
            atlas = "custom"
        self._renderer = Renderer(
            threshold, anatomy, atlas, grid, _table(labels), radius
        )
        if stat_map is None:
            self.highlight(region, network=network)
        else:
            if not bold:
                stat_map, transform = _image(
                    stat_map,
                    matrix if isinstance(stat_map, np.ndarray) else None,
                    series=True,
                )
                if stat_map.shape[:3] != data.shape or not np.allclose(
                    matrix, transform, atol=1e-4, rtol=0
                ):
                    raise ValueError(
                        "Scan and statistical map must have identical grids"
                    )
            self._attach(stat_map, data, matrix, threshold, bold, stat_threshold, vmax)

    def _attach(self, maps, reference, matrix, threshold, bold, cutoff, limit):
        """Quantize each frame with one symmetric scale shared across time."""
        if maps.ndim == 3:
            maps = maps[..., None]
        self.n_frames = maps.shape[-1]
        if limit is None:
            limit = 5.0 if bold else max(abs(float(maps.min())), abs(float(maps.max())))
            limit = limit or 1.0
        if cutoff is None:
            cutoff = min(1.0, limit / 5) if bold else 0.0
        if not np.isfinite(limit) or not 0 <= cutoff < limit:
            raise ValueError("Require 0 <= stat_threshold < vmax with finite limits")
        self.stat_threshold, self.vmax = float(cutoff), float(limit)
        values = np.empty((self.n_frames, *reference.shape), dtype=np.int8)
        for i in range(self.n_frames):
            frame = maps[..., i].astype(np.float64, copy=True)
            if bold:
                np.divide(frame - reference, reference, out=frame, where=reference > 0)
                frame[reference <= 0] = 0
                frame *= 100
            frame[np.abs(frame) < cutoff] = 0
            frame = np.clip(frame, -limit, limit) / limit * 127
            values[i] = np.sign(frame) * np.ceil(np.abs(frame))
        # One-based indices reserve zero for locations outside the scan.
        lookup = np.arange(1, reference.size + 1, dtype="<u4").reshape(reference.shape)
        self._renderer.set_maps(
            _sample(lookup, matrix),
            values.tobytes(),
            self.n_frames,
            self._delay,
            threshold,
            bold,
        )

    def highlight(self, region=None, *, network=None):
        """Select a name, ID or network. Call with no arguments to clear the filter."""
        if self.vmax is not None:
            raise ValueError("Cannot highlight atlas regions on a statistical overlay")
        self._renderer.select(None if region is None else str(region), network)
        return self

    def render(self, *, yaw=0, pitch=17, zoom=1, plane=None, offset=0, frame=0):
        """Return a 144 × 152 × 3 RGB array. Angles in degrees; offset in display voxels."""
        if type(frame) is not int or not 0 <= frame < self.n_frames:
            raise ValueError("Frame out of range")
        if plane not in _PLANES:
            raise ValueError("plane must be sagittal, coronal, axial or None")
        rgb = self._renderer.frame(yaw, pitch, zoom, _PLANES[plane], offset, frame)
        return np.frombuffer(rgb, dtype=np.uint8).reshape(144, 152, 3)

    def gif(self):
        """Return a looping GIF of all time points or a 96-frame rotation."""
        return self._renderer.gif()

    def export(self, filename):
        """Write a looping GIF, refusing to overwrite existing files."""
        path = Path(filename)
        if path.exists():
            raise FileExistsError(path)
        self._renderer.save(path)
        return path

    def widget(self):
        """Return a live notebook widget without opening a terminal."""
        from ._widget import viewer

        return viewer(self)

    def show(self, *, backend="auto"):
        """Display in a Jupyter kernel or open a truecolor terminal."""
        if backend == "auto":
            try:
                from IPython import get_ipython

                notebook = getattr(get_ipython(), "kernel", None) is not None
            except ImportError:
                notebook = False
        elif backend in ("notebook", "terminal"):
            notebook = backend == "notebook"
        else:
            raise ValueError("backend must be auto, notebook or terminal")
        if notebook:
            from IPython.display import display

            display(self.widget())
            return
        self._renderer.terminal()


def view(source=None, *, backend="auto", **options):
    """Construct and show a Brain."""
    return Brain(source, **options).show(backend=backend)
