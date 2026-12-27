"""Check the device copies rule: a second copy on the same day is not taken, and only two are kept."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).with_name("device_backups.py")


def run(*arguments):
    return subprocess.run([sys.executable, str(SCRIPT), *arguments], capture_output=True, text=True)


class DeviceBackupsTest(unittest.TestCase):
    def test_a_copy_of_today_is_found_and_prune_keeps_two(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            for name in ["20261113-090000", "20261114-221810-before-check", "20261114-222047", "notes"]:
                (folder / name).mkdir()
            # Failure: a second copy is taken on a day that already has one (the note counts as a copy).
            self.assertEqual(run("taken-today", directory, "--today", "20261115").returncode, 1)
            found = run("taken-today", directory, "--today", "20261114")
            self.assertEqual((found.returncode, found.stdout.strip()), (0, str(folder / "20261114-222047")))
            # Failure: more than two copies stay, the newest is removed, or a folder that is no copy is touched.
            self.assertEqual(run("prune", directory).returncode, 0)
            self.assertEqual(sorted(path.name for path in folder.iterdir()),
                             ["20261114-221810-before-check", "20261114-222047", "notes"])

    def test_a_listing_that_fails_is_read_again_and_never_means_no_data(self):
        apps = "Apps installed:\nInku   app.inku.ios   1.2.198   895\n"
        library = "2 files:\nApplication Support   Writable, Readable, Directory   96 bytes\nCaches   Directory\n"
        for name, answers, code, printed in [
            ("stored", [apps, library], 0, "stored"),
            ("no data", [apps, "1 files:\nCaches   Directory\n"], 0, "no-data"),
            ("not installed", ["Apps installed:\n"], 0, "not-installed"),
            ("another app", ["Apps installed:\nInku   app.inku.ios.other   1   1\n"], 0, "not-installed"),
            ("read again", [None, apps, None, "", library], 0, "stored"),
            ("apps unread", [None, None, None], 1, ""),
            ("files unread", [apps, None, None, None], 1, ""),
        ]:
            with self.subTest(name), tempfile.TemporaryDirectory() as directory:
                folder = Path(directory)
                for index, answer in enumerate(answers, 1):
                    if answer is not None:
                        (folder / f"answer-{index}").write_text(answer)
                xcrun = folder / "xcrun"
                xcrun.write_text("""#!/bin/sh
cd "$(dirname "$0")"; echo x >> calls; n=$(($(wc -l < calls)))
[ -f "answer-$n" ] || { echo 'ERROR: no list' >&2; exit 1; }
cat "answer-$n"
""")
                xcrun.chmod(0o755)
                result = subprocess.run([sys.executable, str(SCRIPT), "app-data", "UDID", "app.inku.ios", "--pause", "0"],
                                        capture_output=True, text=True,
                                        env={**os.environ, "PATH": f"{directory}:{os.environ['PATH']}"})
                self.assertEqual((result.returncode, result.stdout.strip()), (code, printed))
                self.assertEqual(len((folder / "calls").read_text().split()), len(answers))
                self.assertEqual("ERROR: no list" in result.stderr, code == 1)


if __name__ == "__main__":
    unittest.main()
