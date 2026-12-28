import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from tools.lift_spu import BINK_IMAGE, MIXER_EFFECTS, MIXER_IMAGE, lift


class MixerSpuLifting(unittest.TestCase):
    def test_relocates_only_the_plugins_and_keeps_indirect_entries(self):
        expected = {
            "ce4a": {0x10, 0x70, 0x218},
            "a9c7": {0x10, 0x70, 0x218},
            "84a3": {0x10, 0x70, 0x148},
            "877a": {0x10, 0x70, 0x230},
            "5051": {0x90, 0x98, 0x80 + 0xEB8},
        }
        self.assertEqual({image[4:8] for image in MIXER_EFFECTS}, set(expected))
        with patch("tools.lift_spu.subprocess.call", return_value=0) as run:
            for image in MIXER_EFFECTS:
                self.assertEqual(lift(["--symbol-prefix", image + "_"]), 0)
                command = run.call_args.args[0]
                self.assertIn("--reloc", command)
                self.assertIn("--merge-chunks", command)
                self.assertIn("--return-entries", command)
                entries = command[command.index("--extra-funcs") + 1]
                self.assertEqual({int(pc, 16) for pc in entries.split(",")}, expected[image[4:8]])

            self.assertEqual(lift(["--symbol-prefix", MIXER_IMAGE + "_"]), 0)
            self.assertNotIn("--reloc", run.call_args.args[0])


class MovieSpuLifting(unittest.TestCase):
    def run_lifter(self, reports):
        with TemporaryDirectory() as directory:
            report = Path(directory) / "lift.json"
            arguments = ["--symbol-prefix", BINK_IMAGE + "_", "--report", str(report)]
            results = iter(reports)

            def generate(command, check):
                self.assertTrue(check)
                report.write_text(json.dumps(next(results)), encoding="utf-8")

            with patch("tools.lift_spu.subprocess.run", side_effect=generate) as run:
                self.assertEqual(lift(arguments), 0)
                return [call.args[0] for call in run.call_args_list]

    def test_resolves_new_cross_function_jumps(self):
        first = dict(functions=[[4, 8]], call_targets=[4], branch_targets=[8])
        second = dict(first, functions=[[4, 8], [8, 12]])
        commands = self.run_lifter([first, second])
        self.assertEqual(len(commands), 2)
        self.assertIn("0x8", commands[1][-1].split(","))
        self.assertIn("--return-entries", commands[1])
        sites = commands[1][commands[1].index("--force-indirect") + 1]
        self.assertEqual(sites, "0x10950,0x12050,0x12920")

    def test_other_images_keep_the_original_options(self):
        arguments = ["--symbol-prefix", "another_program_"]
        with patch("tools.lift_spu.subprocess.call", return_value=0) as run:
            self.assertEqual(lift(arguments), 0)
            self.assertEqual(run.call_args.args[0][2:], arguments)

    def test_rejects_unaligned_or_out_of_range_destinations(self):
        for target in (7, -4, 0x40000):
            with self.subTest(target=target), self.assertRaises(ValueError):
                self.run_lifter([dict(functions=[], call_targets=[target], branch_targets=[])])

    def test_stops_when_the_lifter_cannot_resolve_a_target(self):
        report = dict(functions=[], call_targets=[4], branch_targets=[])
        with self.assertRaises(ValueError):
            self.run_lifter([report, report])
