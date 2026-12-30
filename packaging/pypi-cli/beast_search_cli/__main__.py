"""Download (with SHA-256 verification), cache, and exec the native `bs` binary."""

from __future__ import annotations

import hashlib
import os
import platform
import re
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
_SEMVER_RE = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$", re.IGNORECASE)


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


def _parse_semver(raw: str) -> tuple[int, int, int, int, tuple[tuple[int, int | str], ...]] | None:
    match = _SEMVER_RE.match(raw.strip())
    if not match:
        return None
    major, minor, patch = int(match.group(1)), int(match.group(2)), int(match.group(3))
    pre_raw = match.group(4)
    if not pre_raw:
        return (major, minor, patch, 1, ())
    parts = pre_raw.split(".")
    if any(not part for part in parts):
        return None
    pre_key = tuple((0, int(part)) if part.isdigit() else (1, part) for part in parts)
    return (major, minor, patch, 0, pre_key)


def _cache_roots() -> list[Path]:
    roots: list[Path] = []
    home_cache = Path.home() / ".cache" / "beast-search"
    xdg_cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "beast-search"
    for candidate in (xdg_cache, home_cache):
        if candidate not in roots:
            roots.append(candidate)
    if os.name == "nt":
        local_app_data = Path(os.environ.get("LOCALAPPDATA", Path.home() / "AppData" / "Local"))
        win_root = local_app_data / "beast-search"
        if win_root not in roots:
            roots.append(win_root)
    return roots


def _resolve_cached_binary(bin_name: str) -> Path | None:
    min_ver = _parse_semver(__version__)
    best: tuple[tuple[int, int, int, int, tuple[tuple[int, int | str], ...]], Path] | None = None
    for root in _cache_roots():
        if not root.is_dir():
            continue
        try:
            entries = list(root.iterdir())
        except OSError:
            continue
        for entry in entries:
            if not entry.is_dir() or not entry.name.lower().startswith("v"):
                continue
            ver = _parse_semver(entry.name)
            if ver is None or (min_ver is not None and ver < min_ver):
                continue
            candidate = entry / bin_name
            if not candidate.is_file():
                continue
            if best is None or ver > best[0]:
                best = (ver, candidate)
    return best[1] if best is not None else None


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
    existing = _resolve_cached_binary(bin_name)
    if existing is not None:
        return existing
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
