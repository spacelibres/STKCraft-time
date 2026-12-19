"""Replay MRO and malformed type-1 metadata against an installed CSPICE N0067."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import spiceypy as spice
from spiceypy.utils.libspicehelper import libspice

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / "tests/reference/sclk-partition"
RESET = ROOT / "tests/kernels/synthetic_partition_reset.tsc"
MRO = ROOT / "tests/kernels/MRO_SCLKSCET.00120.tsc"
LSK = ROOT / "src/naif0012.tls"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def result(op, sc, value):
    try:
        out = op(sc, value)
        return "S:" + out if isinstance(out, str) else "T:" + struct.pack(">d", out).hex()
    except spice.utils.exceptions.SpiceyError as error:
        return "E:" + error.short


def metadata():
    lines = [line for line in RESET.read_text().splitlines() if "=" in line]
    changes = {
        "SCLK01_N_FIELDS": [None, "0", "11", "3 3"],
        "SCLK01_MODULI": [None, "1000 60", "1000 60 100 3"],
        "SCLK01_OFFSETS": [None, "0 1", "0 0 1 1"],
        "SCLK01_COEFFICIENTS": [None, "0 0", "0 0 1 2"],
        "SCLK01_OUTPUT_DELIM": [None, "0", "6", "2 1"],
        "SCLK01_TIME_SYSTEM": [None, "3", "1 1"],
        "SCLK_PARTITION_START": [None, "6000 0"],
        "SCLK_PARTITION_END": [None, "12000 6000"],
    }
    rows = ["variable\treplacement\tscencd\tscdecd\tscs2e\tsce2s\tsce2s_before"]
    for key, values in changes.items():
        name = key + "_999"
        for value in values:
            spice.kclear()
            data = [line for line in lines if not line.startswith(name)]
            if value:
                data.append(f"{name} = ( {value} )")
            spice.lmpool(data)
            clock = "1/001:00:001"
            cells = [result(op, -999, arg) for op, arg in (
                (spice.scencd, clock), (spice.scdecd, 0.), (spice.scs2e, clock),
                (spice.sce2s, 0.), (spice.sce2s, -100.))]
            rows.append("\t".join([name, value or "", *cells]))
    return ("\n".join(rows) + "\n").encode()


def replay_mro():
    spice.kclear()
    spice.furnsh([str(LSK), str(MRO)])
    assert len(spice.scpart(-74)[0]) == 31
    for line in (REF / "native.tsv").read_text().splitlines()[1:]:
        op, arg, expected = line.split("\t")
        if op == "D":
            actual = result(spice.scdecd, -74, struct.unpack(">d", bytes.fromhex(arg))[0])
        else:
            actual = result(spice.scencd, -74, arg)
        assert actual == expected, (line, actual)
    for line in (REF / "et.tsv").read_text().splitlines()[1:]:
        clock, et, decoded = line.split("\t")
        actual = result(spice.scs2e, -74, clock)
        assert actual == (et if et.startswith("E:") else "T:" + et), (line, actual)
        if decoded:
            assert spice.sce2s(-74, struct.unpack(">d", bytes.fromhex(et))[0]) == decoded, line


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", type=Path, help="Write to a new directory instead of comparing")
    args = parser.parse_args()
    assert spice.tkvrsn("TOOLKIT") == "CSPICE_N0067"
    replay_mro()
    payload = metadata()
    spice.kclear()
    report = dict(toolkit=spice.tkvrsn("TOOLKIT"), spiceypy=spice.__version__,
                  library_sha256=sha(Path(libspice._name)), kernel_sha256=sha(RESET),
                  mro_sha256=sha(MRO), lsk_sha256=sha(LSK),
                  tsv_sha256=hashlib.sha256(payload).hexdigest())
    print(json.dumps(report, indent=2))
    if args.capture:
        args.capture.mkdir()
        (args.capture / "pool.tsv").write_bytes(payload)
        (args.capture / "pool.json").write_bytes((json.dumps(report, indent=2) + "\n").encode())
    else:
        assert payload == (REF / "pool.tsv").read_bytes(), payload.decode()
