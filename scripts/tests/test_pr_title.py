import subprocess
import unittest
from pathlib import Path


VALIDATOR = Path(__file__).resolve().parents[1] / "check-pr-title.sh"


class PrTitleTests(unittest.TestCase):
    def test_title_exit_codes(self):
        for title, expected in (
            ("docs: clarify setup", 0),
            ("fix(capture): reject an empty host", 0),
            ("feat!: change the default", 0),
            ("refactor(api)!: rename a setting", 0),
            ("feature: change the default", 1),
            ("fix(): empty scope", 1),
            ("fix(scope: missing parenthesis", 1),
            ("fix: ", 1),
        ):
            with self.subTest(title=title):
                result = subprocess.run(
                    [VALIDATOR], env={"TITLE": title}, capture_output=True, text=True
                )
                self.assertEqual(result.returncode, expected, result.stderr)
