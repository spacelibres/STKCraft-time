"""Capture raw WGC2 response bodies for the output-format regression suite."""
import argparse
import json
import time
import urllib.request
from pathlib import Path

BASE = "https://wgc2.jpl.nasa.gov:8443/webgeocalc/api/calculation"
TIMES = ["0", "-630763148.8159368", "-630763149.8159368", "64.18392728473108",
         "536500867.6839298", "536500868.1839298", "536693258.1839298",
         "-1234567.1234565", "1234567.1234565", "987654321.9876543",
         "0.0078125", "-0.0078125", "1e-7", "-1e-7"]


def fetch(path, body=None):
    request = urllib.request.Request(
        BASE + path, data=body.encode() if body else None,
        headers={"Content-Type": "application/json", "Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=40) as response:
        return response.read().decode("utf-8")


def capture(request):
    body = json.dumps(request, separators=(",", ":"))
    record = {"request": body, "created": fetch("/new", body)}
    created = json.loads(record["created"])
    if created["status"] != "OK":
        return record
    path = "/" + created["calculationId"]
    for _ in range(30):
        record["status"] = fetch(path)
        phase = json.loads(record["status"])["result"]["phase"]
        if phase == "COMPLETE":
            record["results"] = fetch(path + "/results")
            return record
        if phase in ("FAILED", "CANCELLED", "EXPIRED"):
            return record
        time.sleep(1)
    raise TimeoutError(path)


def requests():
    template = dict(calculationType="TIME_CONVERSION", kernels=[dict(type="KERNEL_SET", id=2)],
                    timeSystem="TDB", timeFormat="SECONDS_PAST_J2000", times=TIMES,
                    timeStep=1, timeStepUnits="SECONDS")
    for system in ("GPS", "UTC", "TDB", "TT", "TDT"):
        for fmt in ("JULIAN", "SECONDS_PAST_J2000", "CUSTOM", "WEEK_TOW", "SECONDS_PAST_GPS0"):
            yield dict(template, outputTimeSystem=system, outputTimeFormat=fmt,
                       outputTimeCustomFormat="YYYY-DOY/HR:MN:SC.######")
    for picture in ("YYYY DOY", "YYYY-MM-DD HR:MN:SC.###", "YYYY-DOY/HR:MN:SC", "YYYY-MM-DDTHR:MN:SC.###### ::RND"):
        yield dict(template, outputTimeSystem="UTC", outputTimeFormat="CUSTOM",
                   outputTimeCustomFormat=picture)
    for value in ("-1, 604800", "0, 604799.9999995", "1, -1", "1,2", "bad"):
        yield dict(template, timeSystem="GPS", timeFormat="WEEK_TOW", times=[value],
                   outputTimeSystem="GPS", outputTimeFormat="WEEK_TOW")


def boundaries():
    import random
    generator = random.Random(72132)
    times = ["536500868.6839298", "536500869.1839298", "536500869.1839297",
             "-0.0000005", "0.0000005", "0.9999995", "123.9999995"]
    times.extend(str(generator.uniform(-1e9, 1e9)) for _ in range(85))
    for request in requests():
        if request["timeFormat"] != "SECONDS_PAST_J2000":
            break
        if request["outputTimeFormat"] in ("JULIAN", "SECONDS_PAST_J2000", "CUSTOM", "WEEK_TOW"):
            yield dict(request, times=times)


def precision_grid():
    template = next(requests())
    times = ["-63113904000.0", "-63113903999.12345", "-50000000000.12345", "-1500000000.125",
             "-630763148.8159368", "-630763149.8159368", "0", "0.125", "0.9999995",
             "59.9999995", "59.49999999", "536500868.6839298", "536500869.1839297",
             "10000000000.012345", "2147483647.5555555"]
    for system in ("UTC", "TDB", "GPS"):
        for fmt in ("JULIAN", "SECONDS_PAST_J2000"):
            yield dict(template, times=times, outputTimeSystem=system, outputTimeFormat=fmt)
    for places in range(7):
        picture = "YYYY-MM-DDTHR:MN:SC" + ("." + "#" * places if places else "")
        yield dict(template, times=times[3:], outputTimeSystem="UTC", outputTimeFormat="CUSTOM",
                   outputTimeCustomFormat=picture + " ::RND")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--boundaries", action="store_true")
    parser.add_argument("--precision", action="store_true")
    args = parser.parse_args()
    with args.output.open("x", encoding="utf-8", newline="\n") as stream:
        queries = precision_grid() if args.precision else boundaries() if args.boundaries else requests()
        for query in queries:
            row = capture(query)
            print(query["outputTimeSystem"], query["outputTimeFormat"], list(row), flush=True)
            print(json.dumps(row, separators=(",", ":")), file=stream, flush=True)
            time.sleep(0.5)
