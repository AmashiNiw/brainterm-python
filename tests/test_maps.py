from io import BytesIO

import brainterm as bt
import nibabel as nib
import numpy as np
import pytest
from PIL import Image


@pytest.fixture
def scan():
    data = np.zeros((19, 21, 17), np.float32)
    data[4:15, 4:17, 3:14] = 100
    return data


def has_warm(image):
    return np.any(image[..., 0].astype(int) - image[..., 2] > 50)


def has_cool(image):
    return np.any(image[..., 2].astype(int) - image[..., 0] > 70)


def test_percent_change_playback(tmp_path, scan):
    signal = np.stack([scan, scan, scan], axis=-1)
    signal[8:12, 6:14, 6:10, :] = [97, 100, 103]
    path = tmp_path / "bold.nii.gz"
    nib.save(nib.Nifti1Image(signal, np.eye(4)), path)
    movie = bt.Brain(path, stat_threshold=2, vmax=4, fps=5)
    assert movie.n_frames == 3
    assert has_cool(movie.render(frame=0))
    assert has_warm(movie.render(frame=2))
    assert not has_cool(movie.render(frame=1)) and not has_warm(movie.render(frame=1))
    for frame in (-1, 3, 1.5):
        with pytest.raises(ValueError, match="Frame"):
            movie.render(frame=frame)
    with Image.open(movie.export(tmp_path / "test.gif")) as gif:
        assert (
            gif.n_frames == 3 and gif.info["duration"] == 200 and gif.info["loop"] == 0
        )
        assert has_cool(np.asarray(gif.convert("RGB")))
        gif.seek(2)
        assert has_warm(np.asarray(gif.convert("RGB")))
    with pytest.raises(ValueError):
        movie.highlight("caudate")


def test_signed_projection_and_slice(scan):
    z = np.zeros_like(scan)
    z[5:7, 8:12, 7:10] = -5
    z[12:14, 8:12, 7:10] = 3.5
    z[8:11, 8:12, 7:10] = 2.9
    overlay = bt.Brain(scan, stat_map=z, stat_threshold=3, vmax=6)
    surface = overlay.render(pitch=0)
    assert has_cool(surface) and not has_warm(surface)
    cut = overlay.render(plane="sagittal", pitch=0)
    assert not has_warm(cut) and not has_cool(cut)
    assert has_warm(overlay.render(plane="sagittal", pitch=0, offset=24))
    assert has_cool(overlay.render(plane="sagittal", pitch=0, offset=-24))
    with Image.open(BytesIO(overlay.gif())) as gif:
        assert gif.n_frames == 96


def test_4d_map_widget(scan):
    maps = np.stack([scan, -scan], axis=-1)
    brain = bt.Brain(scan, stat_map=maps, fps=10)
    assert brain.vmax == 100 and brain.n_frames == 2
    panel = brain.widget()
    picture, timeline = panel.children[:2]
    play, slider = timeline.children
    assert play.max == slider.max == 1 and play.interval == 100
    first = bytes(picture.value)
    slider.value = 1
    assert bytes(picture.value) != first
    panel.close()


def test_overlay_errors(scan):
    shifted = nib.Nifti1Image(scan, np.diag([2, 1, 1, 1]))
    for bad in (shifted, scan[1:], scan * np.nan):
        with pytest.raises(ValueError):
            bt.Brain(scan, stat_map=bad)
    for args in (
        {"stat_threshold": -1},
        {"vmax": 0},
        {"vmax": np.inf},
        {"stat_threshold": 2, "vmax": 2},
        {"atlas": "aal"},
    ):
        with pytest.raises(ValueError):
            bt.Brain(scan, stat_map=scan, **args)
    with pytest.raises(ValueError):
        bt.Brain(stat_map=scan)
    with pytest.raises(ValueError):
        bt.Brain(scan, fps=0)
    with pytest.raises(ValueError):
        bt.Brain(scan[..., None], stat_map=scan)
    with pytest.raises(ValueError):
        bt.Brain(scan, atlas=scan[..., None])


def test_terminal_controls():
    import os
    import select
    import struct
    import subprocess
    import sys
    import time

    if os.name != "posix":
        pytest.skip("requires a pseudo-terminal")
    import fcntl
    import pty
    import termios

    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 32, 90, 0, 0))
    code = """import brainterm, numpy as np
data = np.zeros((15, 15, 15, 3))
data[4:10, 4:10, 4:10] = [99, 100, 101]
brainterm.view(data, fps=2, backend='terminal')
"""
    proc = subprocess.Popen(
        [sys.executable, "-c", code], stdin=slave, stdout=slave, stderr=slave
    )
    os.close(slave)

    def read_until(marker):
        out = bytearray()
        deadline = time.monotonic() + 15
        while marker not in out:
            assert time.monotonic() < deadline and select.select([master], [], [], 5)[0]
            out.extend(os.read(master, 65536))

    try:
        read_until(b"2/3 | surface | play")
        for key, status in [
            (b" ", b"2/3 | surface | paused"),
            (b".", b"3/3 | surface | paused"),
            (b".", b"1/3 | surface | paused"),
            (b",", b"3/3 | surface | paused"),
            (b"c", b"3/3 | sagittal +0 | paused"),
            (b" ", b"3/3 | sagittal +0 | play"),
        ]:
            os.write(master, key)
            read_until(status)
        os.write(master, b"q")
        read_until(b"\x1b[?1049l")
        assert proc.wait(timeout=5) == 0
    finally:
        os.close(master)
        if proc.poll() is None:
            proc.kill()
            proc.wait()
