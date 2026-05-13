"""Download optional atlases into a user cache, never into the release."""
import gzip
import os
import tarfile
import zipfile
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen
from xml.etree import ElementTree

import nibabel as nib
import numpy as np
from nibabel.processing import resample_from_to

CACHE = Path(os.getenv("BRAINTERM_ATLASES", Path.home() / ".cache/brainterm"))
CBIG = ("https://raw.githubusercontent.com/ThomasYeoLab/CBIG/"
        "v0.14.3-Update_Yeo2011_Schaefer2018_labelname/stable_projects/"
        "brain_parcellation/Schaefer2018_LocalGlobal/Parcellations/MNI/")
NETWORKS = ["Vis","SomMot","DorsAttn","SalVentAttn","Limbic","Cont","Default"]
SCHAEFER = {f"schaefer{count}": (text, volume) for count, text, volume in
            (line.split() for line in Path(__file__).with_name("schaefer.sha256").read_text().splitlines())}

PRESETS = frozenset({"aal", "yeo7", "yeo17", "power264", *SCHAEFER})


def fetch(url, digest):
    target = CACHE / url.split("/")[-1]
    if target.exists():
        data = target.read_bytes()
    else:
        with urlopen(url, timeout=90) as response:
            data = response.read()
    if sha256(data).hexdigest() != digest:
        raise ValueError(f"Checksum mismatch for {target}")
    if not target.exists():
        target.write_bytes(data)
    return target


def prepare(name):
    """Download and verify one named atlas in the BrainTerm cache."""
    if name not in PRESETS:
        raise ValueError(f"Unknown atlas: {name}")
    CACHE.mkdir(exist_ok=True, parents=True)
    if name == "power264":
        fetch("https://raw.githubusercontent.com/nilearn/nilearn/main/nilearn/datasets/data/power_2011.csv",
              "a052a4231d727348a44f8ba55e6663cb8beedc4f5b0415b3563beb82f16f9564")
        return
    rows = []
    if name == "aal":
        path = fetch("https://zenodo.org/records/24626595/files/aal_for_SPM12.tar.gz",
                     "1a2817b2745ceae8e92f97a82b8a8390965d8b636dd890348de7c908da18975b")
        with tarfile.open(path) as archive:
            image = nib.Nifti1Image.from_bytes(archive.extractfile("aal/atlas/AAL.nii").read())
            xml = ElementTree.parse(archive.extractfile("aal/atlas/AAL.xml"))
            for node in xml.findall(".//label"):
                rows.append([node.findtext("index"), node.findtext("name")])
    elif name.startswith("yeo"):
        path = fetch("https://zenodo.org/records/24531234/files/yeo_2011.zip",
                     "a9f45a7683af689b34a734e24bf314ee0335eaa80664e6d725828e980aa147b5")
        count = int(name[3:])
        prefix = f"yeo_2011/Yeo_JNeurophysiol11_MNI152/Yeo2011_{count}Networks_"
        with zipfile.ZipFile(path) as archive:
            raw = archive.read(prefix + "MNI152_FreeSurferConformed1mm_LiberalMask.nii.gz")
            image = nib.funcs.squeeze_image(nib.Nifti1Image.from_bytes(gzip.decompress(raw)))
            for line in archive.read(prefix + "ColorLUT.txt").decode().splitlines():
                index, label, red, green, blue, _ = line.split()
                if int(index):
                    network = NETWORKS[int(index)-1] if count == 7 else label
                    rows.append([index, network, red, green, blue, network])
    else:
        text_hash, image_hash = SCHAEFER[name]
        prefix = CBIG + f"Schaefer2018_{name[8:]}Parcels_7Networks_order"
        image = nib.load(fetch(prefix + "_FSLMNI152_2mm.nii.gz", image_hash))
        for line in fetch(prefix + ".txt", text_hash).read_text().splitlines():
            index, label, red, green, blue, _ = line.split()
            rows.append([index, label, red, green, blue, label.split("_")[2]])
    affine = np.eye(4)
    affine[:3, 3] = [-98, -134, -72]
    result = resample_from_to(image, ((197, 233, 189), affine), order=0)
    grid = np.asarray(result.dataobj).astype("<u2")
    if set(np.unique(grid)) - {0} != {int(row[0]) for row in rows}:
        raise ValueError("Label IDs and volume disagree")
    (CACHE / f"{name}.grid.gz").write_bytes(gzip.compress(grid.tobytes(), mtime=0))
    (CACHE / f"{name}.tsv").write_text("".join("\t".join(row)+"\n" for row in rows))
