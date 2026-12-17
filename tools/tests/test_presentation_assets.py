"""Verify approved VI masters and the portal's release/translation boundary."""
import hashlib
import json
from pathlib import Path
import tomllib
import subprocess
import unittest

ROOT=Path(__file__).resolve().parents[2]
class PresentationAssets(unittest.TestCase):
    def test_git_preserves_original_asset_bytes(self):
        result=subprocess.check_output(['git','check-attr','text','--','docs/site/brand/palettes.json'],cwd=ROOT,text=True)
        self.assertTrue(result.rstrip().endswith(': unset'),result)
    def test_example_lock_keeps_the_original_third_party_version(self):
        lock=tomllib.loads((ROOT/"examples/cortex-m-utc-et/Cargo.lock").read_text())
        package=next(p for p in lock["package"] if p["name"]=="rustc_version")
        self.assertEqual(package["version"],"0.2.3")
        self.assertEqual(package["checksum"],"138e3e0acb6c9fb258b19b67cb8abd63c00679d2851805ea151465464fe9030a")
    def test_original_reference_json_is_never_normalized(self):
        paths=list((ROOT/'docs/reference').rglob('*.json'))+list((ROOT/'tests/reference').rglob('*.json'))
        protected=[p for p in paths if b'\r\n' in p.read_bytes()]
        self.assertTrue(protected)
        for path in protected:
            result=subprocess.check_output(['git','check-attr','text','--',str(path.relative_to(ROOT))],cwd=ROOT,text=True)
            self.assertTrue(result.rstrip().endswith(': unset'),result)
    def test_official_vi_masters_match_the_pinned_source(self):
        directory=ROOT/'docs/site/brand'
        provenance=json.loads((directory/'provenance.json').read_text())
        self.assertEqual(provenance['source'],'https://github.com/spacelibres/vi')
        for name,expected in provenance['files'].items():
            self.assertEqual(hashlib.sha256((directory/name).read_bytes()).hexdigest(),expected,name)
    def test_portal_tracks_the_current_crate_version(self):
        package=tomllib.loads((ROOT/'Cargo.toml').read_text())['package']
        content=json.loads((ROOT/'docs/site/content.json').read_text())
        self.assertEqual(package['version'],content['version'])
    def test_translation_catalog_is_nonempty_and_does_not_replace_raw_time_values(self):
        messages=json.loads((ROOT/'docs/site/zh-CN.json').read_text(encoding='utf-8'))
        self.assertGreater(len(messages),40)
        self.assertNotIn('536500868.6839298',messages)
        self.assertNotIn('TimeContext',messages)
