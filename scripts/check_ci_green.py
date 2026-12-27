#!/usr/bin/env python3
"""Require a green CI run on a commit before a release goes out (used by .github/workflows/release.yml).

  python3 scripts/check_ci_green.py --repo OWNER/NAME --sha SHA [--workflow ci.yml] [--wait-minutes 45]

Looks at the runs of the CI workflow for exactly that commit (`gh api`, so GH_TOKEN must be set) and
takes the most recent one: success passes, a run still queued or in progress is waited for, anything
else (failure, cancelled) stops the release. The most recent run wins because CI cancels an older run of
the same ref when a newer one starts. A commit with no run yet gets a few minutes of grace (the run may not
be listed the moment a tag is pushed), then fails.

The workflow's own "Release vX" and "Pin vX" commits are pushed with the workflow token, which starts no CI,
so they never have a run. They change only the version, the changelog and the pin file, so the check walks
back past them (by github-actions[bot], newest first) to the commit that did get CI. Stdlib only.
"""
import argparse
import json
import re
import subprocess
import sys
import time

PENDING = {"queued", "in_progress", "waiting", "requested", "pending"}
BOT = "github-actions[bot]"
BOT_SUBJECT = re.compile(r"^(Release|Pin) v\d")
ERRORS_IN_A_ROW = 3


def verdict(runs):
    """('ok' | 'wait' | 'fail', message) for the workflow runs of one commit (the API's `workflow_runs`)."""
    if not runs:
        return "none", "no CI run for this commit yet"
    latest = max(runs, key=lambda r: (r.get("created_at") or "", r.get("id") or 0))
    where = latest.get("html_url") or f"run {latest.get('id')}"
    if latest.get("status") in PENDING:
        return "wait", f"CI is still running ({where})"
    if latest.get("conclusion") == "success":
        return "ok", f"CI passed ({where})"
    return "fail", f"the latest CI run did not pass: {latest.get('conclusion') or latest.get('status')} ({where})"


def ci_commit(log_lines):
    """The first commit that is not one of the workflow's own. `log_lines` is `git log` newest first,
    each "<sha>\t<author name>\t<subject>"; the first line is the commit the workflow started from."""
    first = None
    for line in log_lines:
        parts = line.split("\t", 2)
        if len(parts) != 3:
            continue
        sha, author, subject = parts
        first = first or sha
        if not (author == BOT and BOT_SUBJECT.match(subject)):
            return sha
    return first


def resolve_sha(sha, depth=10):
    out = subprocess.run(
        ["git", "log", "-n", str(depth), "--format=%H%x09%an%x09%s", sha],
        check=True, capture_output=True, text=True,
    ).stdout
    return ci_commit(out.splitlines()) or sha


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
    ap.add_argument("--grace-minutes", type=float, default=3, help="how long a commit with no CI run yet is waited for")
    a = ap.parse_args(argv)
    start = time.monotonic()
    deadline = start + a.wait_minutes * 60
    errors = 0
    sha = a.sha
    try:
        sha = resolve_sha(a.sha)
    except (subprocess.CalledProcessError, OSError):
        pass  # no git history here: use the commit as given
    if sha != a.sha:
        print(f"check_ci_green: {a.sha[:10]} is the workflow's own commit; checking CI on {sha[:10]}")
    while True:
        try:
            state, message = verdict(fetch_runs(a.repo, a.workflow, sha))
            errors = 0
        except (subprocess.CalledProcessError, OSError, ValueError) as err:
            errors += 1
            detail = getattr(err, "stderr", "") or err
            print(f"check_ci_green: could not read the CI runs ({errors}/{ERRORS_IN_A_ROW}): {detail}", file=sys.stderr)
            if errors >= ERRORS_IN_A_ROW:
                return 1
            time.sleep(a.poll_seconds)
            continue
        print(f"check_ci_green: {message}")
        if state == "ok":
            return 0
        if state == "fail":
            return 1
        if state == "none" and time.monotonic() - start >= a.grace_minutes * 60:
            print("check_ci_green: push the commit to main or open a pull request, and let CI finish, then release", file=sys.stderr)
            return 1
        if time.monotonic() >= deadline:
            print(f"check_ci_green: CI did not finish within {a.wait_minutes:g} minutes", file=sys.stderr)
            return 1
        time.sleep(a.poll_seconds)


if __name__ == "__main__":
    sys.exit(main())
