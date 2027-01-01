"""Review Git's index and local publication candidates without printing file contents."""

import os
from pathlib import Path
import re
import subprocess
import sys


def git(*args):
    return subprocess.check_output(["git", *args])


def paths(*flags):
    return {os.fsdecode(p) for p in git("ls-files", "-z", *flags).split(b"\0") if p}


LOCAL_DIRS = ("reference/", "web/public/assets/", "web/src/pkg/", "web/dist/", "web/dist-pages/", "target/")
TECHNICAL_PDF = "docs/tech/popsource.pdf"
ASSET = re.compile(
    r"IMG\..+|LEVEL\d+|PAC\.(?:PROOM|HG|SS4|SPLASH|PROLOG|SUMUP|EPILOG)"
    r"|DEL\.(?:PRESENTS|BYLINE|TITLE)|popsource\.pdf|(?:music|sounds)\.ogg|.+\.wasm",
    re.I,
)
CREDENTIAL = re.compile(
    rb"-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----"
    rb"|\b(?:gh[pousr]_[a-zA-Z0-9]{36,}|github_pat_[a-zA-Z0-9_]{50,})\b"
    rb"|\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"
    rb"|\bnpm_[a-zA-Z0-9]{36,}\b"
    rb"|https?://[^/\s:@]+:[^/\s@]+@"
)


def main():
    tracked = paths("--cached")
    candidates = tracked | paths("--others", "--exclude-standard")
    ignored = paths("--cached", "--ignored", "--exclude-per-directory=.gitignore")
    errors = []

    for name in sorted(candidates):
        path = Path(name)
        blocked_asset = name != TECHNICAL_PDF and ASSET.fullmatch(path.name)
        if name in ignored or name.lower().startswith(LOCAL_DIRS) or blocked_asset:
            errors.append((name, "local data, ignored file or build output"))
            continue
        # A secret might still be staged after it has been removed from the working copy.
        if name in tracked:
            if git("cat-file", "-t", ":" + name).strip() != b"blob":
                errors.append((name, "unexpected nested repository"))
                continue
            if CREDENTIAL.search(git("cat-file", "blob", ":" + name)):
                errors.append((name, "possible credential in Git index"))
        if path.is_symlink():
            errors.append((name, "review symlink before publication"))
        elif path.is_file() and CREDENTIAL.search(path.read_bytes()):
            errors.append((name, "possible credential in working copy"))

    for name, message in errors:
        print(f"{name!r} - {message}", file=sys.stderr)
    if errors:
        return 1
    print(f"Checked {len(candidates)} paths in the Git index and working copy.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
