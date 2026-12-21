#!/usr/bin/env python3
"""Fails a pull request's check while the newest main build is red.

    main_health.py check PR     fails unless main is green or PR has the label
    main_health.py refresh      runs the check again where its answer is old

A merge onto a red main can't be released and hides its own mistakes, so only
pull requests labelled `fixes-main` may land until a main build passes.
"""

import json
import subprocess
import sys

LABEL = "fixes-main"
RED = {"failure", "timed_out", "startup_failure"}


def verdict(runs):
    """The newest main build with an answer, and whether main is green.

    `runs` are newest first. Cancelled builds and first attempts still running
    say nothing yet. A build being run again was red and still is.
    """
    for run in runs:
        if run["status"] != "completed":
            if run["attempt"] > 1:
                return run, False
        elif run["conclusion"] == "success":
            return run, True
        elif run["conclusion"] in RED:
            return run, False
    return None, True


def outdated(check, green):
    """Whether a finished check says something else about main than `green`."""
    return check["status"] == "completed" and (check["conclusion"] == "success") != green


def gh(*args):
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE, text=True).stdout


def main_builds():
    return json.loads(gh(
        "run", "list", "--workflow", "main.yml", "--branch", "main", "--limit", "20",
        "--json", "attempt,conclusion,displayTitle,status,url"))


def check(number):
    build, green = verdict(main_builds())
    if green:
        print("The newest finished main build passed.")
        return 0
    failed = f"The main build failed: {build['displayTitle']} {build['url']}"
    # Read now, not from the event, which a re-run repeats unchanged.
    labels = json.loads(gh("pr", "view", number, "--json", "labels"))["labels"]
    if any(label["name"] == LABEL for label in labels):
        print(f"{failed}\nThis pull request is labelled {LABEL}, so it may land.")
        return 0
    print(f"::error::{failed}. Fix main first. Label the pull request that fixes it {LABEL}. "
          "This check runs again after the next main build.")
    return 1


def refresh():
    _, green = verdict(main_builds())
    pulls = json.loads(gh("pr", "list", "--limit", "200", "--json", "number,headRefOid"))
    for pull in pulls:
        checks = json.loads(gh(
            "run", "list", "--workflow", "main-health.yml", "--commit", pull["headRefOid"],
            "--event", "pull_request", "--limit", "1", "--json", "conclusion,databaseId,status"))
        if checks and outdated(checks[0], green):
            print(f"Checking #{pull['number']} again.")
            # One that can't run again must not keep the others from it.
            subprocess.run(["gh", "run", "rerun", str(checks[0]["databaseId"])], check=False)


if __name__ == "__main__":
    if sys.argv[1] == "check":
        sys.exit(check(sys.argv[2]))
    refresh()
