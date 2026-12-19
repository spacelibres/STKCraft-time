"""Replay published clock relations against independent CSPICE and ERFA.

Requires a built stkcraft-time wheel, spiceypy and pyerfa. Supply an original
NAIF naif0012.tls file separately. This program never updates test fixtures.
"""

import argparse
from datetime import date, timedelta
import hashlib
import json
import math
from pathlib import Path
import struct

import erfa
import spiceypy as spice
import stkcraft_time as time


def require(ok, context):
    if not ok:
        raise ValueError(context)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_utc(lsk_path, lsk):
    # Compare the actual pool, including every leap date and all five constants.
    spice.furnsh(str(lsk_path.resolve()))
    constants = [value for name in ("DELTA_T_A", "K", "EB", "M")
                 for value in spice.gdpool("DELTET/" + name, 0, 2)]
    require(tuple(constants) == lsk.constants, "DELTET constants differ")
    rows = spice.gdpool("DELTET/DELTA_AT", 0, 1000)
    require(len(rows) == 2 * len(lsk.entries) == 56, "unexpected naif0012 table")
    for entry, delta, seconds in zip(lsk.entries, rows[::2], rows[1::2]):
        require(entry.delta_at == delta and
                (entry.jdn - 2451545) * 86400 - 43200 == seconds, entry)

    context = time.TimeContext(lsk)
    day = date(1972, 1, 1)
    # IERS Bulletin C 72 confirms no step through the end of 2026.
    last = date(2026, 12, 31)
    counts = {"midnights": 0, "leap_labels": 0}
    while day <= last:
        ymd = day.year, day.month, day.day
        reference = erfa.dat(*ymd, 0.0)
        require(lsk.delta_at_for_jdn(day.toordinal() + 1721425) == reference, day)
        labels = [(0, 0, 0)]
        following = day + timedelta(days=1)
        if day >= date(2017, 1, 1):
            require(reference == 37.0, ("Bulletin C 72", day))
        if day < last and erfa.dat(following.year, following.month, following.day, 0.0) > reference:
            labels.append((23, 59, 60))
        for h, m, s in labels:
            iso = f"{day}T{h:02d}:{m:02d}:{s:02d}"
            expected = spice.str2et(iso)
            actual = context.utc_to_et(time.UtcDateTime(*ymd, h, m, s)).seconds
            require(math.isfinite(actual) and
                    struct.pack(">d", expected) == struct.pack(">d", actual),
                    (iso, expected.hex(), actual.hex()))
            counts["leap_labels" if s else "midnights"] += 1
        day = following
    require(counts["leap_labels"] == 27, counts)
    return counts


def verify_scales(lsk):
    # TT midnights, two-part dates. These gates are numeric comparison
    # thresholds only. They do not measure the accuracy of a physical clock.
    worst = {"dtdb": 0.0, "tcg": 0.0, "tcb": 0.0, "tdb": 0.0}
    scientific = time.ScientificContext()
    first, last = date(1950, 1, 1), date(2050, 1, 1)
    count = (last - first).days + 1
    for i in range(count):
        day = first + timedelta(days=i)
        jd = day.toordinal() + 1721424.5
        offset = int((jd - 2451545.0) * 86400)
        epoch = time.Epoch(offset + 43200 - 33, 816000000)
        require(scientific.tt_seconds(epoch) == offset, day)
        delta = float(erfa.dtdb(jd, 0, 0, 0, 0, 0))
        _, tcg = erfa.tttcg(jd, 0.0)
        _, tcb = erfa.tdbtcb(jd, delta / 86400)
        tests = {
            "dtdb": (time.dtdb_minus_tt(jd), delta),
            "tcg": (time.compat.tai_to_tcg(epoch, lsk), offset + tcg * 86400),
            "tcb": (time.compat.tai_to_tcb(epoch, lsk), offset + tcb * 86400),
            "tdb": (scientific.to_tdb(epoch).seconds, offset + delta),
        }
        for name, (actual, expected) in tests.items():
            diff = float(abs(actual - expected))
            limit = 1e-15 if name == "dtdb" else 5e-7
            require(math.isfinite(diff) and diff <= limit, (day, name, actual, expected))
            worst[name] = max(worst[name], diff)
    return {"tt_midnights": count, "max_abs_seconds": worst}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lsk", type=Path, required=True)
    args = parser.parse_args()
    lsk = time.LeapSecondTable()
    require(spice.tkvrsn("TOOLKIT") == "CSPICE_N0067", "expected N0067")
    require(sha(args.lsk) == "678e32bdb5a744117a467cd9601cd6b373f0e9bc9bbde1371d5eee39600a039b",
            "supply the original NAIF naif0012.tls bytes")
    try:
        result = {"version": time.__version__, "spiceypy": spice.__version__,
                  "pyerfa": erfa.__version__, "lsk_sha256": sha(args.lsk),
                  "utc": verify_utc(args.lsk, lsk), "scales": verify_scales(lsk)}
        print(json.dumps(result, indent=2, allow_nan=False))
    finally:
        spice.kclear()


if __name__ == "__main__":
    main()
