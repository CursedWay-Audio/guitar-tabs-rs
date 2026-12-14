"""Tests for scripts/check-needs.py, the fail-closed aggregator of the CI jobs."""
import importlib.util
import re
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "check_needs", Path(__file__).parent / "check-needs.py"
)
cn = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(cn)
bad = cn.bad_jobs

SKIPPABLE = {"tests-changed", "issue-linked", "review-bot"}


def needs(**results):
    return {name: {"result": r} for name, r in results.items()}


class CheckNeedsTests(unittest.TestCase):
    def test_all_success_passes(self):
        self.assertEqual(bad(needs(rust="success", deny="success"), SKIPPABLE), [])

    def test_failure_and_cancelled_fail(self):
        self.assertEqual(bad(needs(rust="failure", deny="success"), SKIPPABLE), ["rust"])
        self.assertEqual(bad(needs(rust="cancelled", deny="success"), SKIPPABLE), ["rust"])

    def test_unexpected_result_fails_closed(self):
        self.assertEqual(bad(needs(rust="", deny="success"), SKIPPABLE), ["rust"])
        self.assertEqual(bad(needs(rust="weird", deny="success"), SKIPPABLE), ["rust"])

    def test_skipped_needs_an_allowance(self):
        self.assertEqual(bad(needs(rust="skipped"), SKIPPABLE), ["rust"])
        self.assertEqual(bad(needs(**{"tests-changed": "skipped"}), SKIPPABLE), [])

    def test_allowed_job_still_fails_on_failure(self):
        self.assertEqual(bad(needs(**{"review-bot": "failure"}), SKIPPABLE), ["review-bot"])

    def test_pull_request_event_allows_no_skips(self):
        self.assertEqual(
            bad(needs(**{"tests-changed": "skipped"}), SKIPPABLE, "pull_request"),
            ["tests-changed"],
        )
        self.assertEqual(bad(needs(**{"tests-changed": "skipped"}), SKIPPABLE, "push"), [])

    def test_pull_request_allowance_is_separate(self):
        n = needs(semver="skipped", **{"tests-changed": "skipped"})
        self.assertEqual(bad(n, SKIPPABLE | {"semver"}, "pull_request", {"semver"}), ["tests-changed"])
        self.assertEqual(bad(n, SKIPPABLE | {"semver"}, "push", {"semver"}), [])

    def test_pr_allowance_cannot_widen_the_push_allowance(self):
        n = needs(semver="skipped")
        self.assertEqual(bad(n, SKIPPABLE, "pull_request", {"semver"}), ["semver"])

    def test_empty_pr_allowance_requires_semver_on_the_release_pr(self):
        n = needs(semver="skipped")
        self.assertEqual(bad(n, {"semver"}, "pull_request", set()), ["semver"])

    def test_no_needs_fails(self):
        self.assertEqual(bad({}, SKIPPABLE), ["(no needed jobs)"])

    def test_workflow_allowance_matches_pull_request_only_jobs(self):
        ci = (Path(__file__).parent.parent / ".github/workflows/ci.yml").read_text()
        pr_only = set(re.findall(
            r"^  ([\w-]+):\n(?:    name:.*\n)?    if: github\.event_name == 'pull_request'", ci, re.M))
        needs = set(re.search(r"^    needs: \[(.+)\]$", ci, re.M).group(1).split(", "))
        allow = re.search(r"ALLOW_SKIPPED: (\S+)", ci).group(1).split(",")
        self.assertTrue(pr_only)
        self.assertLessEqual(pr_only & needs, set(allow))


if __name__ == "__main__":
    unittest.main()
