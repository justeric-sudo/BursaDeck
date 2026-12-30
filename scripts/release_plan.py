"""Decide which verified main builds are eligible for publication."""
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib


def key(version):
    match = re.fullmatch(r"([0-9]+)\.([0-9]+)\.([0-9]+)(?:-beta\.([1-9][0-9]*))?", version)
    if not match:
        raise ValueError(f"Unsupported release version {version}")
    major, minor, patch, beta = match.groups()
    return int(major), int(minor), int(patch), beta is None, int(beta or 0)


def plan(event, ref, version, previous=None, manual=False):
    if ref != "refs/heads/main":
        return "skip"
    if event == "push":
        if previous is None or key(version) <= key(previous):
            return "skip"
    elif event != "workflow_dispatch" or not manual:
        return "skip"
    return "stable" if key(version)[3] else "beta"


if __name__ == "__main__":
    event = os.environ["GITHUB_EVENT_NAME"]
    payload = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    current = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    previous = None
    if event == "push" and not payload.get("forced") and not payload.get("created"):
        before = payload["before"]
        if not re.fullmatch("[0-9a-f]{40}", before):
            raise ValueError("Invalid previous revision")
        manifest = subprocess.check_output(["git", "show", before + ":Cargo.toml"])
        previous = tomllib.loads(manifest.decode())["package"]["version"]
    manual = payload.get("inputs", {}).get("publish") == "true"
    channel = plan(event, os.environ["GITHUB_REF"], current, previous, manual)
    print(f"Previous {previous}, current {current}, release channel {channel}")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print(f"channel={channel}", file=output)
