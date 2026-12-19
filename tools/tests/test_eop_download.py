"""Reject unusable downloads before overwriting an EOP file."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


path = Path(__file__).resolve().parents[1] / "fetch_eop.py"
spec = importlib.util.spec_from_file_location("fetch_eop", path)
fetch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch)


class EopDownload(unittest.TestCase):
    # Synthetic fixed-column rows with explicit I and P flags.
    rows = [" 0 1 1 51544.00".ljust(57) + "I 0.1000000",
            " 0 1 2 51545.00".ljust(57) + "P 0.2000000"]

    def test_flags_and_malformed_values(self):
        text = "\n".join(self.rows)
        self.assertIn("1 observed, 1 predicted", fetch._summarize(text))
        for bad in ("", text.replace("P", "?"), text.replace("51545", "51546"),
                    text.replace("0.1000000", "      NaN"), text[:-3]):
            with self.assertRaises(ValueError):
                fetch._summarize(bad)

    def test_failed_refresh_preserves_cache(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "cached.all"
            target.write_bytes(b"original")
            source = Path(tmp) / "bad.all"
            source.write_bytes(b"<html>Unavailable</html>")
            with patch("sys.argv", ["fetch_eop", "--out", str(target), "--url", source.as_uri()]):
                self.assertEqual(fetch.main(), 1)
            self.assertEqual(target.read_bytes(), b"original")
