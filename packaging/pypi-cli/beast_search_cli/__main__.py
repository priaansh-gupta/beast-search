"""Download (with SHA-256 verification), cache, and exec the native `bs` binary."""

from __future__ import annotations

import hashlib
import os
import platform
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from . import __version__

REPO = "priaansh-gupta/beast-search"
BASE_URL = f"https://github.com/{REPO}/releases/download/v{__version__}"


def _target_asset() -> tuple[str, str, str]:
    sys_name = platform.system().lower()
    machine = platform.machine().lower()

    if machine in ("x86_64", "amd64"):
        arch = "x86_64"
    elif machine in ("aarch64", "arm64"):
        arch = "aarch64"
    else:
        raise SystemExit(f"beast-search-cli: unsupported CPU architecture: {machine}")

    if sys_name == "windows":
        if arch != "x86_64":
            raise SystemExit(f"beast-search-cli: unsupported Windows architecture: {arch}")
        return ("x86_64-pc-windows-msvc", "zip", "bs.exe")
    if sys_name == "darwin":
        return (f"{arch}-apple-darwin", "tar.gz", "bs")
    if sys_name == "linux":
        return (f"{arch}-unknown-linux-musl", "tar.gz", "bs")

    raise SystemExit(f"beast-search-cli: unsupported OS: {sys_name}")


def _cache_dir() -> Path:
    if os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA", Path.home() / "AppData" / "Local"))
    else:
        base = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache"))
    return base / "beast-search" / f"v{__version__}"


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest().lower()


def _download_binary() -> Path:
    target, ext, bin_name = _target_asset()
    cache = _cache_dir()
    dest = cache / bin_name
    if dest.is_file():
        return dest

    archive_name = f"bs-{target}.{ext}"
    archive_url = f"{BASE_URL}/{archive_name}"
    sha_url = f"{archive_url}.sha256"

    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        tmp_dir = Path(tmp)
        archive_path = tmp_dir / archive_name

        req_sha = urllib.request.Request(sha_url, headers={"User-Agent": f"beast-search-cli/{__version__}"})
        with urllib.request.urlopen(req_sha, timeout=30) as resp:
            expected = resp.read().decode("utf-8").strip().split()[0].lower()

        req_bin = urllib.request.Request(archive_url, headers={"User-Agent": f"beast-search-cli/{__version__}"})
        with urllib.request.urlopen(req_bin, timeout=120) as resp, archive_path.open("wb") as out:
            shutil.copyfileobj(resp, out)

        actual = _sha256_file(archive_path)
        if actual != expected:
            raise SystemExit(
                f"beast-search-cli: SHA-256 mismatch for {archive_name}: expected {expected}, got {actual}"
            )

        extracted = tmp_dir / bin_name
        if ext == "zip":
            with zipfile.ZipFile(archive_path) as zf:
                with zf.open(bin_name) as src, extracted.open("wb") as out:
                    shutil.copyfileobj(src, out)
        else:
            with tarfile.open(archive_path, "r:gz") as tf:
                member = tf.getmember(bin_name)
                src = tf.extractfile(member)
                if src is None:
                    raise SystemExit(f"beast-search-cli: {bin_name} missing in {archive_name}")
                with src, extracted.open("wb") as out:
                    shutil.copyfileobj(src, out)

        if os.name != "nt":
            extracted.chmod(extracted.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

        os.replace(extracted, dest)
    return dest


def main() -> None:
    binary = _download_binary()
    argv = [str(binary), *sys.argv[1:]]
    if os.name == "nt":
        raise SystemExit(subprocess.call(argv))
    os.execv(str(binary), argv)


if __name__ == "__main__":
    main()
