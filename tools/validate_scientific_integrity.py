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


def verify_gnss(lsk):
    """Ideal clock coordinates. Pre-2006 BDT is a mathematical extension."""
    context = time.TimeContext(lsk)
    start = date(1980, 1, 6)
    count = (date(2026, 12, 31) - start).days + 1
    for i in range(count):
        day = start + timedelta(days=i)
        epoch = context.utc_to_tai(time.UtcDateTime(day.year, day.month, day.day))
        gps = time.compat.tai_to_gps(epoch)
        bdt = time.Bdt.from_epoch(epoch)
        require(gps == i * 86400 + erfa.dat(day.year, day.month, day.day, 0.0) - 19, day)
        require(gps - bdt.seconds() == 1356 * 604800 + 14, day)
        require(bdt.to_epoch() == epoch and time.compat.gps_to_tai(gps) == epoch, day)
    return count


def verify_eop(path):
    """Read published field positions independently of the Rust parser."""
    text = path.read_text(encoding="ascii")
    counts = {"sha256": sha(path)}
    for series in time.EopSeries:
        samples = time.EopTable.from_finals2000a_series(text, series).samples
        expected = []
        for line in text.splitlines():
            a, b = line[58:68].strip(), line[154:165].strip()
            use_final = series != time.EopSeries.BulletinA and bool(b)
            if series == time.EopSeries.BulletinB and not b:
                continue
            if use_final or a:
                require(use_final or line[57] in ("I", "P"), line)
                expected.append((float(line[7:15]), float(b if use_final else a),
                                 use_final or line[57] == "I"))
        require(len(samples) == len(expected) > 0, series)
        for item, reference in zip(samples, expected):
            require((item.mjd, item.ut1_minus_utc, item.observed) == reference, item)
        counts[series.value] = len(samples)
    return counts


def verify_historical(lsk):
    table = lsk.with_source(time.LeapSecondSource.Sofa)
    first = date(1960, 1, 1)
    count = 0
    for i in range((date(1972, 1, 1) - first).days):
        day = first + timedelta(days=i)
        for fraction in (0.0, 0.5, math.nextafter(1.0, 0.0)):
            expected = erfa.dat(day.year, day.month, day.day, fraction)
            actual = table.delta_at_f64(day.toordinal() + 1721425, fraction)
            require(actual == expected, (day, fraction, actual, expected))
            count += 1
    require(time.sofa_delta_at(41317.0) is None, "historical extrapolation")
    return count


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
    parser.add_argument("--eop", type=Path, help="optional IERS finals2000A.all file")
    args = parser.parse_args()
    lsk = time.LeapSecondTable()
    require(spice.tkvrsn("TOOLKIT") == "CSPICE_N0067", "expected N0067")
    require(sha(args.lsk) == "678e32bdb5a744117a467cd9601cd6b373f0e9bc9bbde1371d5eee39600a039b",
            "supply the original NAIF naif0012.tls bytes")
    try:
        result = {"version": time.__version__, "spiceypy": spice.__version__,
                  "pyerfa": erfa.__version__, "lsk_sha256": sha(args.lsk),
                  "utc": verify_utc(args.lsk, lsk), "historical": verify_historical(lsk),
                  "gnss_midnights": verify_gnss(lsk), "scales": verify_scales(lsk)}
        if args.eop:
            result["eop"] = verify_eop(args.eop)
        print(json.dumps(result, indent=2, allow_nan=False))
    finally:
        spice.kclear()


if __name__ == "__main__":
    main()
