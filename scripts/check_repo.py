"""Review Git's index and local publication candidates without printing file contents."""

import hashlib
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
# Only the six files documented for PrinceJS 822d2789 may ship in this directory.
PRINCEJS = {
    "third_party/princejs/gfx/title.png": "07ff1d9db388cfdda16883322763ec75ef683357d9d8c97b73a34bd45b2dee1d",
    "third_party/princejs/gfx/title.json": "63983b60fffdbdf5958bae511d3d0b9c9e4adef6caf8a3697f59685d5e173366",
    "third_party/princejs/audio/music.ogg": "5b13fe23bc99bbf700030e74afb76314c078eb15588a12cbd62b6da2c5eb624f",
    "third_party/princejs/audio/music.json": "3de51d0f1e95562814ca451145f597ec0951d66cb2d0dc1c06b5fdc7f7b5499c",
    "third_party/princejs/audio/sounds.ogg": "58579b2c73ea9f90cc4b609faa2eaaa02545d0e69831bf55213b2db77b638a80",
    "third_party/princejs/audio/sounds.json": "752e5d294c28772a64a15ca1023ed4c875629d6c542e6d9b73f4242d776b2e67",
}
ASSET = re.compile(
    r"IMG\..+|LEVEL\d+|PAC\.(?:PROOM|HG|SS4|SPLASH|PROLOG|SUMUP|EPILOG)"
    r"|DEL\.(?:PRESENTS|BYLINE|TITLE)|popsource\.pdf|(?:music|sounds)\.(?:ogg|mp3)|.+\.wasm",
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
    errors = [(name, "missing PrinceJS file") for name in PRINCEJS.keys() - candidates]

    def inspect(name, data, source):
        if CREDENTIAL.search(data):
            errors.append((name, f"possible credential in {source}"))
        if name in PRINCEJS and hashlib.sha256(data).hexdigest() != PRINCEJS[name]:
            errors.append((name, f"unexpected PrinceJS file content in {source}"))

    for name in sorted(candidates):
        path = Path(name)
        blocked_asset = name != TECHNICAL_PDF and name not in PRINCEJS and (
            ASSET.fullmatch(path.name) or name.lower().startswith("third_party/princejs/")
        )
        if name in ignored or name.lower().startswith(LOCAL_DIRS) or blocked_asset:
            errors.append((name, "local data, ignored file or build output"))
            continue
        # A secret might still be staged after it has been removed from the working copy.
        if name in tracked:
            if git("cat-file", "-t", ":" + name).strip() != b"blob":
                errors.append((name, "unexpected nested repository"))
                continue
            inspect(name, git("cat-file", "blob", ":" + name), "Git index")
        if path.is_symlink():
            errors.append((name, "review symlink before publication"))
        elif path.is_file():
            inspect(name, path.read_bytes(), "working copy")

    for name, message in errors:
        print(f"{name!r} - {message}", file=sys.stderr)
    if errors:
        return 1
    print(f"Checked {len(candidates)} paths in the Git index and working copy.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
