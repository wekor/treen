"""Regression checks for the Tab comparison without launching GPUI."""

import csv
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import tabs


class TabTests(unittest.TestCase):
    def test_font_resolution_is_charged_to_startup(self):
        result = dict(aligned=True, setup_ns=2, prepare_ns=3, first_ns=5, startup_ns=10)
        with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 0, json.dumps(result))):
            self.assertEqual(tabs.measure("app", "text4", "aligned")["first_ns"], 5)
            with self.assertRaisesRegex(ValueError, "font preparation mode"):
                tabs.measure("app", "text4", "cold")
        result["startup_ns"] -= result["prepare_ns"]
        with patch("subprocess.run", return_value=subprocess.CompletedProcess([], 0, json.dumps(result))):
            with self.assertRaisesRegex(ValueError, "startup CPU"):
                tabs.measure("app", "text4", "aligned")

    @patch("tabs.build", return_value={"treen": "treen", "kit": "kit"})
    @patch("subprocess.check_output", return_value="text4")
    def test_comparison_uses_fresh_samples_with_matching_content(self, _catalog, _build):
        def sample(lib, scene, mode):
            return dict(library=lib, glyphs=17, aligned=mode == "aligned")

        with tempfile.TemporaryDirectory() as tmp, patch("tabs.measure", side_effect=sample) as measure:
            tabs.compare("cpu", ["text4"], 2, Path(tmp))
            self.assertEqual([call.args[0] for call in measure.call_args_list], ["treen", "kit", "kit", "treen"])
            with (Path(tmp) / "cpu.csv").open() as stream:
                self.assertTrue(all(r["aligned"] == "True" for r in csv.DictReader(stream)))
            measure.side_effect = [dict(library="treen", glyphs=17), dict(library="kit", glyphs=16)]
            with self.assertRaisesRegex(ValueError, "glyph counts"):
                tabs.compare("heap", ["text4"], 1, Path(tmp))
