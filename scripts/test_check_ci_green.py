#!/usr/bin/env python3
"""Tests for scripts/check_ci_green.py.

  python3 scripts/test_check_ci_green.py
"""
import pathlib
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check_ci_green as ccg  # noqa: E402


def run(id, created, status="completed", conclusion="success"):
    return {"id": id, "created_at": created, "status": status, "conclusion": conclusion, "html_url": f"https://x/{id}"}


class Verdict(unittest.TestCase):
    def test_no_run_yet_is_its_own_state(self):
        self.assertEqual(ccg.verdict([])[0], "none")

    def test_success_passes(self):
        self.assertEqual(ccg.verdict([run(1, "2026-01-01T00:00:00Z")])[0], "ok")

    def test_failure_cancelled_and_skipped_fail(self):
        for conclusion in ("failure", "cancelled", "skipped", "timed_out", None):
            with self.subTest(conclusion=conclusion):
                self.assertEqual(ccg.verdict([run(1, "2026-01-01T00:00:00Z", conclusion=conclusion)])[0], "fail")

    def test_a_running_run_is_waited_for(self):
        for status in ("queued", "in_progress", "waiting"):
            with self.subTest(status=status):
                self.assertEqual(ccg.verdict([run(1, "2026-01-01T00:00:00Z", status=status, conclusion=None)])[0], "wait")

    def test_the_newest_run_wins(self):
        old_fail = run(1, "2026-01-01T00:00:00Z", conclusion="cancelled")
        new_ok = run(2, "2026-01-01T01:00:00Z")
        self.assertEqual(ccg.verdict([new_ok, old_fail])[0], "ok")
        old_ok = run(3, "2026-01-01T00:00:00Z")
        new_fail = run(4, "2026-01-01T01:00:00Z", conclusion="failure")
        self.assertEqual(ccg.verdict([old_ok, new_fail])[0], "fail")


class CiCommit(unittest.TestCase):
    def test_skips_the_workflows_own_commits(self):
        log = ["c3\tgithub-actions[bot]\tPin v1.1.0", "c2\tgithub-actions[bot]\tRelease v1.1.0", "c1\tAda\tFix a thing", "c0\tAda\told"]
        self.assertEqual(ccg.ci_commit(log), "c1")

    def test_a_person_commit_is_kept(self):
        self.assertEqual(ccg.ci_commit(["c2\tAda\tPin v1.1.0", "c1\tAda\tx"]), "c2")
        self.assertEqual(ccg.ci_commit(["c2\tgithub-actions[bot]\tUpdate lockfile", "c1\tAda\tx"]), "c2")

    def test_all_bot_history_falls_back_to_the_first(self):
        self.assertEqual(ccg.ci_commit(["c2\tgithub-actions[bot]\tRelease v1.0.0"]), "c2")
        self.assertIsNone(ccg.ci_commit([]))


class Main(unittest.TestCase):
    ARGS = ["--repo", "o/r", "--sha", "abc", "--poll-seconds", "0", "--wait-minutes", "1"]

    def setUp(self):
        patcher = mock.patch.object(ccg, "resolve_sha", side_effect=lambda sha: sha)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_passes_after_waiting(self):
        runs = [[run(1, "t", status="in_progress", conclusion=None)], [run(1, "t")]]
        with mock.patch.object(ccg, "fetch_runs", side_effect=runs):
            self.assertEqual(ccg.main(self.ARGS), 0)

    def test_failing_run_exits_1(self):
        with mock.patch.object(ccg, "fetch_runs", return_value=[run(1, "t", conclusion="failure")]):
            self.assertEqual(ccg.main(self.ARGS), 1)

    def test_no_run_is_waited_for_then_fails_after_the_grace(self):
        with mock.patch.object(ccg, "fetch_runs", side_effect=[[], [run(1, "t")]]):
            self.assertEqual(ccg.main(self.ARGS), 0)
        with mock.patch.object(ccg, "fetch_runs", return_value=[]):
            self.assertEqual(ccg.main(self.ARGS + ["--grace-minutes", "0"]), 1)

    def test_a_transient_api_error_is_retried_but_not_forever(self):
        boom = ccg.subprocess.CalledProcessError(1, "gh", stderr="HTTP 502")
        with mock.patch.object(ccg, "fetch_runs", side_effect=[boom, [run(1, "t")]]):
            self.assertEqual(ccg.main(self.ARGS), 0)
        with mock.patch.object(ccg, "fetch_runs", side_effect=boom):
            self.assertEqual(ccg.main(self.ARGS), 1)

    def test_gives_up_when_the_wait_runs_out(self):
        pending = [run(1, "t", status="queued", conclusion=None)]
        with mock.patch.object(ccg, "fetch_runs", return_value=pending):
            self.assertEqual(ccg.main(self.ARGS[:-2] + ["--wait-minutes", "0"]), 1)


if __name__ == "__main__":
    unittest.main()
