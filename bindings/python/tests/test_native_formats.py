"""Replay the retained WGC2 and SCLK references through the installed wheel."""
import json
import struct
from pathlib import Path

import pytest
import stkcraft_time as time

ROOT = Path(__file__).resolve().parents[3] / "tests"


def test_native_pool_errors():
    source = (ROOT / "kernels/synthetic_partition_reset.tsc").read_text()
    rows = (ROOT / "reference/sclk-partition/pool.tsv").read_text().splitlines()[1:]
    for row in rows:
        key, value, expected, *_ = row.split("\t")
        original = next(line for line in source.splitlines() if line.startswith(key))
        text = source.replace(original, f"{key} = ( {value} )" if value else "")
        if expected.startswith("E:"):
            with pytest.raises(time.SclkStringError) as caught:
                time.SclkKernel.parse_native(text, -999)
            assert caught.value.spice_short() == expected[2:]
        else:
            assert time.SclkKernel.parse_native(text, -999).encode_native_sclk("1/001:00:001") == 0


def test_output_cells():
    lsk = time.LeapSecondTable.builtin()
    for name in ("wgc-format", "wgc-bounds", "wgc-precision"):
        rows = (ROOT / f"reference/wgc-gps-input/{name}.jsonl").read_text().splitlines()
        for row in rows:
            record = json.loads(row)
            request = json.loads(record["request"])
            if "results" not in record:
                with pytest.raises(time.WgcGpsError):
                    time.wgc_week_tow_to_et(request["times"][0], lsk)
                continue
            results = json.loads(record["results"])["rows"]
            for value, (_, expected) in zip(request["times"], results, strict=True):
                et = (time.wgc_week_tow_to_et(value, lsk) if request["timeFormat"] == "WEEK_TOW"
                      else time.NaifEt(float(value)))
                actual = time.format_wgc_output(et, request["outputTimeSystem"],
                                                request["outputTimeFormat"], lsk,
                                                request.get("outputTimeCustomFormat"))
                if isinstance(expected, str):
                    assert actual == expected
                else:
                    assert struct.pack(">d", actual) == struct.pack(">d", expected)
    with pytest.raises(time.TimeError, match="UnsupportedPicture"):
        time.format_wgc_output(time.NaifEt(0), "UTC", "CUSTOM", lsk, "YYYY MON")
