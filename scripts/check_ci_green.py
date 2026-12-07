#!/usr/bin/env python3
"""Require a green CI run on a commit before a release goes out (used by .github/workflows/release.yml).

  python3 scripts/check_ci_green.py --repo OWNER/NAME --sha SHA [--workflow ci.yml] [--wait-minutes 45]

Looks at the runs of the CI workflow for exactly that commit (`gh api`, so GH_TOKEN must be set) and
takes the most recent one: success passes, a run still queued or in progress is waited for, anything
else (failure, cancelled, no run at all) stops the release. The most recent run wins because CI cancels
an older run of the same ref when a newer one starts. Stdlib only.
"""
import argparse
import json
import subprocess
import sys
import time

PENDING = {"queued", "in_progress", "waiting", "requested", "pending"}


def verdict(runs):
    """('ok' | 'wait' | 'fail', message) for the workflow runs of one commit (the API's `workflow_runs`)."""
    if not runs:
        return "fail", "no CI run for this commit: push it to main or open a pull request first, and let CI finish"
    latest = max(runs, key=lambda r: (r.get("created_at") or "", r.get("id") or 0))
    where = latest.get("html_url") or f"run {latest.get('id')}"
    if latest.get("status") in PENDING:
        return "wait", f"CI is still running ({where})"
    if latest.get("conclusion") == "success":
        return "ok", f"CI passed ({where})"
    return "fail", f"the latest CI run did not pass: {latest.get('conclusion') or latest.get('status')} ({where})"


def fetch_runs(repo, workflow, sha):
    out = subprocess.run(
        ["gh", "api", "-X", "GET", f"repos/{repo}/actions/workflows/{workflow}/runs", "-f", f"head_sha={sha}", "-f", "per_page=100"],
        check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out).get("workflow_runs", [])


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--repo", required=True)
    ap.add_argument("--sha", required=True)
    ap.add_argument("--workflow", default="ci.yml")
    ap.add_argument("--wait-minutes", type=float, default=45)
    ap.add_argument("--poll-seconds", type=float, default=30)
    a = ap.parse_args(argv)
    deadline = time.monotonic() + a.wait_minutes * 60
    while True:
        try:
            state, message = verdict(fetch_runs(a.repo, a.workflow, a.sha))
        except (subprocess.CalledProcessError, OSError, ValueError) as err:
            detail = getattr(err, "stderr", "") or err
            print(f"check_ci_green: could not read the CI runs: {detail}", file=sys.stderr)
            return 1
        print(f"check_ci_green: {message}")
        if state == "ok":
            return 0
        if state == "fail":
            return 1
        if time.monotonic() >= deadline:
            print(f"check_ci_green: CI did not finish within {a.wait_minutes:g} minutes", file=sys.stderr)
            return 1
        time.sleep(a.poll_seconds)


if __name__ == "__main__":
    sys.exit(main())
