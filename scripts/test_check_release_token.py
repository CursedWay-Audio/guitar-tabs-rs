"""Tests for scripts/check-release-token.sh: a missing or rejected RELEASE_TOKEN skips, a working one runs."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).parent / "check-release-token.sh"


def run_check(token, gh_exit=0, gh_output="CursedWay-Audio/guitar-tabs-rs"):
    """Runs the script with a stub gh; returns (result, the GITHUB_OUTPUT text, whether gh ran)."""
    with tempfile.TemporaryDirectory() as tmp:
        bin_dir = Path(tmp) / "bin"
        bin_dir.mkdir()
        marker = Path(tmp) / "gh-ran"
        gh = bin_dir / "gh"
        gh.write_text(
            "#!/usr/bin/env bash\n"
            f'touch "{marker}"\n'
            f'echo "{gh_output}"\n'
            f"exit {gh_exit}\n"
        )
        gh.chmod(0o755)
        output = Path(tmp) / "output"
        env = dict(
            os.environ,
            GITHUB_OUTPUT=str(output),
            GITHUB_REPOSITORY="CursedWay-Audio/guitar-tabs-rs",
            PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
        )
        env.pop("GH_TOKEN", None)
        if token is not None:
            env["GH_TOKEN"] = token
        result = subprocess.run(["bash", str(SCRIPT)], env=env, capture_output=True, text=True)
        text = output.read_text() if output.exists() else ""
        return result, text, marker.exists()


class CheckReleaseTokenTests(unittest.TestCase):
    def test_a_missing_token_skips_without_calling_github(self):
        result, output, gh_ran = run_check(None)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "ok=false\n")
        self.assertIn("::warning::RELEASE_TOKEN is not set", result.stdout)
        self.assertFalse(gh_ran)

    def test_an_empty_token_skips(self):
        result, output, _ = run_check("")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(output, "ok=false\n")

    def test_a_rejected_token_skips_with_a_warning(self):
        result, output, gh_ran = run_check("ghp_rejected", gh_exit=1, gh_output="")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(gh_ran)
        self.assertEqual(output, "ok=false\n")
        self.assertIn("cannot read CursedWay-Audio/guitar-tabs-rs", result.stdout)

    def test_a_working_token_lets_the_release_run(self):
        result, output, _ = run_check("ghp_good")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "ok=true\n")
        self.assertNotIn("::warning::", result.stdout)


if __name__ == "__main__":
    unittest.main()
