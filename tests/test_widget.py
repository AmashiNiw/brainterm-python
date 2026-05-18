from io import BytesIO

import brainterm as bt
from PIL import Image


def test_interaction():
    panel = bt.Brain(region="hippocampus").widget()
    image, plane, yaw, pitch, zoom, offset = panel.children
    assert Image.open(BytesIO(image.value)).size == (456, 432)
    start = bytes(image.value)
    yaw.value = 45
    assert bytes(image.value) != start
    zoom.value = 1.2
    assert bytes(image.value) != start
    zoom.value = 1
    plane.value = "Axial"
    assert pitch.value == 90 and not offset.disabled
    midline = bytes(image.value)
    offset.value = -20
    assert bytes(image.value) != midline
    plane.value = "Surface"
    assert offset.disabled and bytes(image.value) == start
    panel.close()
