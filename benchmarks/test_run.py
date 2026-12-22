"""Check the comparison rules without opening windows or timing the test machine."""

import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import run


class ComparisonTests(unittest.TestCase):
    def test_order_rotates_only_among_available_libraries(self):
        scenes = {"badge": {"libs": ["treen", "kit", "zed"]}, "sidebar": {"libs": ["treen", "kit"]}}
        rounds = list(run.rounds(scenes, 3))
        self.assertEqual([lib for _, name, lib in rounds if name == "badge"],
                         ["treen", "kit", "zed", "kit", "zed", "treen", "zed", "treen", "kit"])
        self.assertEqual([lib for _, name, lib in rounds if name == "sidebar"],
                         ["kit", "treen", "treen", "kit", "kit", "treen"])

    def test_slow_drawing_stays_in_the_results(self):
        self.assertFalse(run.valid({"interval_p50_us": 5000, "draw_p50_us": 300}, 10000))
        self.assertFalse(run.valid({"interval_p50_us": 20000, "draw_p50_us": 300}, 10000))
        self.assertTrue(run.valid({"interval_p50_us": 20000, "draw_p50_us": 7000}, 10000))

    def test_frame_count_and_draw_count_are_independent(self):
        frame = dict(scene="dialog", frames=600, draw_p50_us=200)
        with patch("subprocess.check_output", return_value=json.dumps(dict(frame, draws=620))):
            self.assertEqual(run.measure("app", "dialog")["draws"], 620)
        with patch("subprocess.check_output", return_value=json.dumps(dict(frame, draws=599))):
            with self.assertRaises(SystemExit):
                run.measure("app", "dialog")

    def test_retries_and_incomplete_rounds_do_not_create_extra_wins(self):
        config = {
            "period_us": 8333,
            "libs": ["treen", "kit", "zed"],
            "scenes": {"sidebar": {"group": "data", "libs": ["treen", "kit"]}},
        }

        def sample(lib, rep, draw, valid=True):
            return dict(lib=lib, rep=rep, scene="sidebar", kind="frames", valid=valid,
                        draw_p50_us=draw, draw_p95_us=draw, draw_p99_us=draw, interval_p95_us=8333)

        runs = [sample("treen", 0, 100), sample("kit", 0, 80, False), sample("kit", 0, 120), sample("kit", 1, 140)]
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(io.StringIO()):
            out = Path(tmp)
            run.report(out, {"config": config, "runs": runs})
            row = json.loads((out / "summary.json").read_text(encoding="utf-8"))["scenes"]["sidebar"]
            self.assertEqual(row["kit"]["draw_p50_us"], 130)
            self.assertEqual(row["kit"]["excluded"], 1)
            self.assertEqual(row["kit"]["treen_faster"], [1, 1])
            self.assertNotIn("zed", row)
            self.assertIn("| sidebar | zed | unavailable |", (out / "table.md").read_text(encoding="utf-8"))
