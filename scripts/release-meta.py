"""Detect version updates in Cargo.toml and generate commit-based release notes."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML = ROOT / "Cargo.toml"
ZERO_SHA = "0" * 40


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=check,
    )


def parse_workspace_version(toml_text: str) -> str:
    data = tomllib.loads(toml_text)
    version = data.get("workspace", {}).get("package", {}).get("version")
    if not isinstance(version, str) or not version.strip():
        raise ValueError("Cargo.toml must define [workspace.package].version")
    version = version.strip()
    if any(ch.isspace() for ch in version):
        raise ValueError(f"invalid version containing whitespace: {version!r}")
    return version


def tag_exists(tag: str) -> bool:
    return git("rev-parse", "-q", "--verify", f"refs/tags/{tag}", check=False).returncode == 0


def read_version_at_ref(ref: str) -> str | None:
    proc = git("show", f"{ref}:Cargo.toml", check=False)
    if proc.returncode != 0:
        return None
    try:
        return parse_workspace_version(proc.stdout)
    except ValueError:
        return None


def find_previous_tag(current_tag: str) -> str:
    proc = git("tag", "--merged", "HEAD", "--sort=-creatordate", check=False)
    if proc.returncode != 0:
        return ""
    for line in proc.stdout.splitlines():
        tag = line.strip()
        if tag and tag != current_tag:
            return tag
    return ""


def collect_commits(previous_tag: str) -> list[str]:
    rev_range = f"{previous_tag}..HEAD" if previous_tag else "HEAD"
    proc = git("log", rev_range, "--no-merges", "--pretty=format:- %s (%h)", check=False)
    lines = [line for line in proc.stdout.splitlines() if line.strip()]
    if not lines:
        proc = git("log", rev_range, "--pretty=format:- %s (%h)", check=False)
        lines = [line for line in proc.stdout.splitlines() if line.strip()]
    return lines


def build_release_notes(tag: str, previous_tag: str, repo: str) -> str:
    commits = collect_commits(previous_tag)
    parts: list[str] = ["## Commits"]
    if commits:
        parts.append("\n".join(commits))
    else:
        parts.append(f"- Release {tag}")
    if previous_tag and repo:
        parts.append(
            f"**Full Changelog**: https://github.com/{repo}/compare/{previous_tag}...{tag}"
        )
    return "\n\n".join(parts) + "\n"


def evaluate(event: str, before: str, force: bool, repo: str) -> tuple[dict[str, str], str]:
    version = parse_workspace_version(CARGO_TOML.read_text(encoding="utf-8"))
    tag = version
    title = version
    prerelease = "-" in version

    if tag_exists(tag):
        should_release = False
        reason = f"tag {tag} already exists"
    elif event == "workflow_dispatch" or force:
        should_release = True
        reason = f"manual release triggered for {version}"
    elif version.endswith("-dev"):
        should_release = False
        reason = f"skipping development version {version}"
    elif before and before != ZERO_SHA:
        old_version = read_version_at_ref(before)
        if old_version == version:
            should_release = False
            reason = f"Cargo.toml version unchanged ({version})"
        elif old_version:
            should_release = True
            reason = f"version updated ({old_version} -> {version})"
        else:
            should_release = True
            reason = f"version {version} detected (previous Cargo.toml unavailable)"
    else:
        should_release = True
        reason = f"initial release for {version}"

    previous_tag = find_previous_tag(tag)
    notes = build_release_notes(tag, previous_tag, repo) if should_release else ""
    meta = {
        "should_release": "true" if should_release else "false",
        "version": version,
        "tag": tag,
        "title": title,
        "prerelease": "true" if prerelease else "false",
        "previous_tag": previous_tag,
        "reason": reason,
    }
    return meta, notes


def write_github_output(path: Path, meta: dict[str, str]) -> None:
    with path.open("a", encoding="utf-8") as fh:
        for key, value in meta.items():
            clean = value.replace("\r", " ").replace("\n", " ")
            fh.write(f"{key}={clean}\n")


def main() -> int:
    parser = argparse.ArgumentParser(description="Inspect Yoink release version and changelog.")
    parser.add_argument("--event", default=os.environ.get("GITHUB_EVENT_NAME", "push"))
    parser.add_argument("--before", default="")
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--repo", default=os.environ.get("GITHUB_REPOSITORY", ""))
    parser.add_argument("--notes-out", type=Path)
    parser.add_argument("--github-output", type=Path)
    args = parser.parse_args()

    meta, notes = evaluate(args.event, args.before.strip(), args.force, args.repo.strip())

    if args.notes_out and notes:
        args.notes_out.parent.mkdir(parents=True, exist_ok=True)
        args.notes_out.write_text(notes, encoding="utf-8")

    if args.github_output:
        write_github_output(args.github_output, meta)

    print(json.dumps(meta, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
