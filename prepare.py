"""Fetch only the pinned extension packages used to build the Windows executable."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

PACKAGES = {
    "ddkjiahejlhfcafbddmgiahcphecmpfh": "20dfbe5ed712c41d0894a559b67fd03bd19afb004100f2f596c5d2e7a37b2ee0",
    "gebbhagfogifgggkldgodflihgfeippi": "ed8a2ce0dfb6188a4066dc907dbac46f4356130df4502fc3bbdcc7a965b11383",
    "hkgfoiooedgoejojocmhlaklaeopbecg": "35a58d7c01fdcf22c856998ae7e71bef63d4677c2153937009bfbd040e396867",
    "mnjggcdmjocbbbhaepdhchncahnbgone": "5587fe2b6a9946101ca0dde7c6efe76a755c5ee5b6d6e63dfc48c7f736cdb4ff",
    "ponfpcnoihfmfllpaingbgckeeldkhle": "cf281d5979c58eeca42d8253077a48dac34debde955d1b68813ebe9f23b6b481",
}
ROOT = Path(__file__).resolve().parent / "desktop" / "packages"

def prepare(identifier):
    path = ROOT / (identifier + ".crx")
    if path.exists():
        data = path.read_bytes()
    else:
        endpoint = ("https://clients2.google.com/service/update2/crx?response=redirect"
                    "&prodversion=159.0.8154.113&acceptformat=crx3&x=id%3D" + identifier + "%26uc")
        with urlopen(endpoint, timeout=90) as response:
            data = response.read(100_000_001)
    if sha256(data).hexdigest() != PACKAGES[identifier]:
        raise ValueError(f"{identifier} has changed. Check the upstream release and review the new package before updating the hash.")
    if not path.exists():
        path.write_bytes(data)

if __name__ == "__main__":
    ROOT.mkdir(exist_ok=True, parents=True)
    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(prepare, PACKAGES))

