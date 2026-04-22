"""Optional Jupyter frontend. Rust still renders each frame."""
from io import BytesIO


def viewer(brain):
    try:
        import ipywidgets as widgets
        from PIL import Image
    except ImportError as exc:
        raise ImportError("Install brainterm[notebook] to display widgets") from exc

    picture = widgets.Image(format="png", width=456, height=432)
    plane = widgets.ToggleButtons(options=["Surface", "Sagittal", "Coronal", "Axial"])
    yaw = widgets.IntSlider(description="Rotation", min=-180, max=180)
    pitch = widgets.IntSlider(description="Tilt", min=-90, max=90, value=17)
    zoom = widgets.FloatSlider(description="Zoom", min=0.5, max=3, step=0.1, value=1)
    offset = widgets.IntSlider(description="Slice", min=-70, max=70, disabled=True)

    def refresh(change=None):
        cut = None if plane.value == "Surface" else plane.value.lower()
        pixels = brain.render(yaw=yaw.value, pitch=pitch.value, plane=cut,
                              offset=offset.value, zoom=zoom.value)
        buffer = BytesIO()
        Image.fromarray(pixels).resize((456, 432), Image.Resampling.NEAREST).save(buffer, "PNG")
        picture.value = buffer.getvalue()

    def select_plane(change):
        offset.disabled = plane.value == "Surface"
        offset.value = 0
        yaw.value = 90 if plane.value == "Coronal" else 0
        pitch.value = {"Surface": 17, "Axial": 90}.get(plane.value, 0)
        refresh()

    plane.observe(select_plane, names="value")
    for control in (yaw, pitch, zoom, offset):
        control.observe(refresh, names="value")
    refresh()
    return widgets.VBox([picture, plane, yaw, pitch, zoom, offset])
