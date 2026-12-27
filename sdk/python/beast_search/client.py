"""Zero-dependency Python client wrapping the Beast Search (``bs``) CLI."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any, Callable, Mapping, Sequence

from .errors import (
    BeastBinaryNotFoundError,
    BeastOutputLimitError,
    BeastSearchError,
    BeastTimeoutError,
)
from .hooks import HookEvent, HookManager, SdkHook

VALID_LOCAL_AI_TIERS: tuple[str, ...] = ("off", "low", "medium", "high")
DEFAULT_TIMEOUT: float = 60.0
DEFAULT_MAX_OUTPUT_BYTES: int = 16 * 1024 * 1024

ProcessRunner = Callable[..., subprocess.CompletedProcess[str]]


def _is_windows(platform: str | None = None) -> bool:
    target = (platform or sys.platform).lower()
    return target.startswith("win")


def _is_windows_batch_script(path: str | os.PathLike[str]) -> bool:
    return Path(path).suffix.lower() in {".cmd", ".bat"}


def _is_js_script(path: str | os.PathLike[str]) -> bool:
    return Path(path).suffix.lower() == ".js"


_VERSION_RE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)", re.IGNORECASE)


def _version_sort_key(name: str) -> tuple[int, tuple[int, ...], str]:
    match = _VERSION_RE.match(name)
    if match:
        return (1, tuple(int(part) for part in match.groups()), name)
    return (0, (0, 0, 0), name)


def _find_cached_binaries(home_dir: Path, exe_name: str) -> list[Path]:
    cache_root = home_dir / ".cache" / "beast-search"
    if not cache_root.is_dir():
        return []
    try:
        entries = [p for p in cache_root.iterdir() if p.is_dir() and p.name.lower().startswith("v")]
    except OSError:
        return []
    entries.sort(key=lambda p: _version_sort_key(p.name), reverse=True)
    return [entry / exe_name for entry in entries]


def _find_npm_js_shim(shim_path: Path) -> Path | None:
    shim_dir = shim_path.parent
    candidates = (
        shim_dir / "node_modules" / "@priaansh-gupta" / "beast-search" / "bin" / "bs.js",
        shim_dir.parent / "node_modules" / "@priaansh-gupta" / "beast-search" / "bin" / "bs.js",
        shim_dir / "bin" / "bs.js",
    )
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    return None


def _find_node_executable(
    *,
    env: Mapping[str, str] | None = None,
    platform: str | None = None,
    which: Callable[[str], str | None] = shutil.which,
) -> str | None:
    is_win = _is_windows(platform)
    names = ("node.exe", "node") if is_win else ("node",)
    for name in names:
        found = which(name)
        if found and (not is_win or not _is_windows_batch_script(found)):
            return found
    environ = env if env is not None else os.environ
    path_var = environ.get("PATH", "") or environ.get("Path", "")
    sep = ";" if is_win else ":"
    node_name = "node.exe" if is_win else "node"
    for raw_dir in path_var.split(sep):
        trimmed = raw_dir.strip()
        if not trimmed:
            continue
        candidate = Path(trimmed) / node_name
        if candidate.is_file():
            return str(candidate)
    return None


def _default_local_bin_candidates(
    *,
    platform: str | None = None,
    env: Mapping[str, str] | None = None,
    home: Path | None = None,
) -> list[Path]:
    """Return standard OS-specific local binary locations for ``bs`` / ``bs.exe``."""
    environ = env if env is not None else os.environ
    home_dir = home if home is not None else Path.home()

    if _is_windows(platform):
        local_app_data = environ.get("LOCALAPPDATA")
        user_profile = Path(environ["USERPROFILE"]) if environ.get("USERPROFILE") else home_dir
        candidates: list[Path] = _find_cached_binaries(user_profile, "bs.exe")
        if home_dir != user_profile:
            candidates.extend(_find_cached_binaries(home_dir, "bs.exe"))
        if local_app_data:
            candidates.append(Path(local_app_data) / "Programs" / "beast-search" / "bs.exe")
            candidates.append(Path(local_app_data) / "beast-search" / "bs.exe")
        candidates.extend(
            [
                user_profile / ".local" / "bin" / "bs.exe",
                user_profile / ".cargo" / "bin" / "bs.exe",
                user_profile / "bin" / "bs.exe",
            ]
        )
        return candidates

    return [
        *_find_cached_binaries(home_dir, "bs"),
        home_dir / ".local" / "bin" / "bs",
        home_dir / ".cargo" / "bin" / "bs",
        Path("/usr/local/bin/bs"),
        Path("/opt/homebrew/bin/bs"),
        Path("/usr/bin/bs"),
    ]


def resolve_binary(
    binary: str | os.PathLike[str] | None = None,
    *,
    env: Mapping[str, str] | None = None,
    platform: str | None = None,
    which: Callable[[str], str | None] = shutil.which,
    candidates: Sequence[Path] | None = None,
) -> str:
    """Resolve the ``bs`` (Linux/macOS) or native ``bs.exe`` / npm ``bin/bs.js`` (Windows) path.

    Resolution order:
      1. Explicit ``binary`` argument
      2. ``BS_BIN`` environment variable
      3. ``BS_BINARY_PATH`` environment variable (when valid)
      4. ``PATH`` lookup (``.exe`` only on Windows; never returns ``.cmd``/``.bat``)
      5. ``~/.cache/beast-search/v*/bs.exe`` sorted newest-first + standard local bin dirs
      6. On Windows, npm ``bin/bs.js`` discovered next to a ``bs.cmd``/``.bat`` shim on ``PATH``
    """
    environ = env if env is not None else os.environ
    is_win = _is_windows(platform)

    def _reject_or_unwrap_batch(path: Path, source_label: str) -> str:
        if is_win and _is_windows_batch_script(path):
            js_shim = _find_npm_js_shim(path)
            if js_shim is not None:
                return str(js_shim)
            raise BeastBinaryNotFoundError(
                f"refusing to execute Windows batch shim from {source_label}: {path}",
                why=(
                    "Spawning .cmd/.bat shims via subprocess on Windows invokes cmd.exe, "
                    "which splits &, |, ^, and % characters (injection risk)."
                ),
                suggestion=(
                    "Point BS_BIN or BS_BINARY_PATH directly to the native bs.exe binary "
                    "(e.g. ~/.cache/beast-search/v*/bs.exe)."
                ),
                example='set BS_BINARY_PATH="%USERPROFILE%\\.cache\\beast-search\\v0.4.9\\bs.exe"',
            )
        return str(path)

    if binary is not None:
        explicit = Path(binary)
        if explicit.is_file():
            return _reject_or_unwrap_batch(explicit, "binary")
        raise BeastBinaryNotFoundError(
            f"configured binary not found: {explicit}",
            why="The explicit 'binary' path passed to BeastClient does not exist or is not a file.",
            suggestion="Verify the binary path or omit 'binary' to auto-detect bs on PATH.",
            example='BeastClient(binary="/path/to/bs")',
        )

    env_bin = environ.get("BS_BIN", "").strip()
    if env_bin:
        env_path = Path(env_bin)
        if env_path.is_file():
            return _reject_or_unwrap_batch(env_path, "BS_BIN")
        raise BeastBinaryNotFoundError(
            f"BS_BIN binary not found: {env_path}",
            why="The BS_BIN environment variable points to a missing file.",
            suggestion="Update or unset BS_BIN so BeastClient can resolve bs automatically.",
            example='export BS_BIN="/path/to/bs"',
        )

    env_binary_path = environ.get("BS_BINARY_PATH", "").strip()
    if env_binary_path:
        bp = Path(env_binary_path)
        if bp.is_file():
            if not is_win or not _is_windows_batch_script(bp):
                return str(bp)
            js_shim = _find_npm_js_shim(bp)
            if js_shim is not None:
                return str(js_shim)

    batch_shims: list[Path] = []
    if is_win:
        for name in ("bs.exe", "bs"):
            found = which(name)
            if found:
                found_path = Path(found)
                if _is_windows_batch_script(found_path):
                    batch_shims.append(found_path)
                elif found_path.suffix.lower() == ".exe":
                    return found
        # Scan PATH explicitly for bs.exe in case a .cmd shim shadowed it in shutil.which.
        path_var = environ.get("PATH", "") or environ.get("Path", "")
        for raw_dir in path_var.split(";"):
            trimmed = raw_dir.strip()
            if not trimmed:
                continue
            dir_path = Path(trimmed)
            exe_candidate = dir_path / "bs.exe"
            if exe_candidate.is_file():
                return str(exe_candidate)
            for shim_name in ("bs.cmd", "bs.CMD", "bs.bat"):
                shim_candidate = dir_path / shim_name
                if shim_candidate.is_file():
                    batch_shims.append(shim_candidate)
    else:
        found = which("bs")
        if found:
            return found

    search_paths = (
        list(candidates)
        if candidates is not None
        else _default_local_bin_candidates(platform=platform, env=environ)
    )
    for candidate in search_paths:
        if candidate.is_file() and (not is_win or not _is_windows_batch_script(candidate)):
            return str(candidate)

    if is_win:
        for shim in batch_shims:
            js_shim = _find_npm_js_shim(shim)
            if js_shim is not None:
                return str(js_shim)

    expected = "bs.exe" if is_win else "bs"
    raise BeastBinaryNotFoundError(
        f"could not locate '{expected}' binary",
        why=(
            "Neither BS_BIN, BS_BINARY_PATH, PATH (.exe), ~/.cache/beast-search/v*/, "
            "standard local bin directories, nor an npm bin/bs.js shim contain Beast Search."
        ),
        suggestion=(
            "Install Beast Search, add bs.exe to PATH, or set BS_BIN / BS_BINARY_PATH "
            "to the native bs.exe binary (never a .cmd/.bat shim)."
        ),
        example='BeastClient(binary="/usr/local/bin/bs")',
    )


def _parse_bool(value: str) -> bool:
    return value.strip().lower() in {"true", "1", "yes", "on"}


class BeastClient:
    """Typed, zero-dependency wrapper around the Beast Search (``bs``) CLI."""

    def __init__(
        self,
        binary: str | os.PathLike[str] | None = None,
        *,
        timeout: float = DEFAULT_TIMEOUT,
        max_output_bytes: int = DEFAULT_MAX_OUTPUT_BYTES,
        env: Mapping[str, str] | None = None,
        cwd: str | os.PathLike[str] | None = None,
        hooks: Sequence[SdkHook] | None = None,
        text_only: bool = False,
        max_chars: int | None = None,
        budget_tokens: int | None = None,
        runner: ProcessRunner | None = None,
    ) -> None:
        self.binary = resolve_binary(binary, env=env)
        self._exec_binary: str = self.binary
        self._prefix_args: tuple[str, ...] = ()
        if _is_windows() and _is_js_script(self.binary):
            node_exe = _find_node_executable(env=env)
            if not node_exe:
                raise BeastBinaryNotFoundError(
                    f"node executable not found to run npm shim: {self.binary}",
                    why="Resolved Beast Search via npm bin/bs.js, but node.exe is not on PATH.",
                    suggestion="Install Node.js or set BS_BIN / BS_BINARY_PATH to the native bs.exe binary.",
                )
            self._exec_binary = node_exe
            self._prefix_args = (self.binary,)
        self.timeout = timeout
        self.max_output_bytes = max_output_bytes
        self.env = dict(env) if env is not None else None
        self.cwd = str(cwd) if cwd is not None else None
        self.text_only = text_only
        self.max_chars = max_chars
        self.budget_tokens = budget_tokens
        self._hooks = HookManager(hooks)
        self._runner: ProcessRunner = runner if runner is not None else subprocess.run

    def add_hook(self, hook: SdkHook) -> None:
        """Register a lifecycle hook on this client."""
        self._hooks.add(hook)

    def _global_flags(self) -> list[str]:
        flags: list[str] = []
        if self.text_only:
            flags.append("--text-only")
        if self.max_chars is not None:
            flags.extend(["--max-chars", str(self.max_chars)])
        if self.budget_tokens is not None:
            flags.extend(["--budget-tokens", str(self.budget_tokens)])
        return flags

    def _run_raw(
        self,
        command_name: str,
        args: Sequence[str],
        *,
        timeout: float | None = None,
    ) -> str:
        argv = [self._exec_binary, *self._prefix_args, *self._global_flags(), *args]
        effective_timeout = self.timeout if timeout is None else timeout
        arg_tuple = tuple(argv)

        if _is_windows() and _is_windows_batch_script(self._exec_binary):
            raise BeastSearchError(
                f"refusing to execute Windows batch shim '{self._exec_binary}' directly",
                why="Running .cmd/.bat via subprocess on Windows invokes cmd.exe and risks argument injection.",
                suggestion="Set BS_BIN or BS_BINARY_PATH to the native bs.exe binary.",
                command=arg_tuple,
            )

        self._hooks.emit_before(
            HookEvent(command=command_name, args=arg_tuple)
        )
        start = time.perf_counter()

        try:
            proc = self._runner(
                argv,
                shell=False,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=effective_timeout,
                env=self.env,
                cwd=self.cwd,
            )
        except subprocess.TimeoutExpired as exc:
            duration_ms = (time.perf_counter() - start) * 1000.0
            err = BeastTimeoutError(
                f"command '{command_name}' timed out after {effective_timeout}s",
                why="The subprocess did not complete before the configured timeout expired.",
                suggestion="Increase client timeout or pass a larger per-call timeout= value.",
                example="client.search('query', timeout=120.0)",
                command=arg_tuple,
            )
            self._hooks.emit_error(
                HookEvent(
                    command=command_name,
                    args=arg_tuple,
                    duration_ms=duration_ms,
                    error=err,
                )
            )
            raise err from exc
        except OSError as exc:
            duration_ms = (time.perf_counter() - start) * 1000.0
            err = BeastSearchError(
                f"failed to execute '{self.binary}': {exc}",
                why="The operating system could not start the bs subprocess.",
                suggestion="Verify that the binary exists and has executable permissions.",
                command=arg_tuple,
            )
            self._hooks.emit_error(
                HookEvent(
                    command=command_name,
                    args=arg_tuple,
                    duration_ms=duration_ms,
                    error=err,
                )
            )
            raise err from exc

        duration_ms = (time.perf_counter() - start) * 1000.0
        stdout = proc.stdout or ""
        stderr = proc.stderr or ""

        stdout_size = len(stdout.encode("utf-8", errors="replace"))
        stderr_size = len(stderr.encode("utf-8", errors="replace"))
        if stdout_size > self.max_output_bytes or stderr_size > self.max_output_bytes:
            err = BeastOutputLimitError(
                f"output exceeded max_output_bytes ({self.max_output_bytes})",
                why=f"stdout={stdout_size}B stderr={stderr_size}B exceeded configured limit.",
                suggestion="Pass max_chars / budget_tokens or raise max_output_bytes.",
                example="BeastClient(max_chars=50000)",
                exit_code=proc.returncode,
                command=arg_tuple,
            )
            self._hooks.emit_error(
                HookEvent(
                    command=command_name,
                    args=arg_tuple,
                    duration_ms=duration_ms,
                    exit_code=proc.returncode,
                    error=err,
                )
            )
            raise err

        if proc.returncode != 0:
            err = BeastSearchError.from_process_output(
                command=arg_tuple,
                returncode=proc.returncode,
                stdout=stdout,
                stderr=stderr,
            )
            self._hooks.emit_error(
                HookEvent(
                    command=command_name,
                    args=arg_tuple,
                    duration_ms=duration_ms,
                    exit_code=proc.returncode,
                    stdout=stdout,
                    stderr=stderr,
                    error=err,
                )
            )
            raise err

        self._hooks.emit_after(
            HookEvent(
                command=command_name,
                args=arg_tuple,
                duration_ms=duration_ms,
                exit_code=proc.returncode,
                stdout=stdout,
                stderr=stderr,
            )
        )
        return stdout

    def _run_json(
        self,
        command_name: str,
        args: Sequence[str],
        *,
        timeout: float | None = None,
    ) -> Any:
        stdout = self._run_raw(command_name, args, timeout=timeout)
        try:
            return json.loads(stdout)
        except json.JSONDecodeError as exc:
            raise BeastSearchError(
                f"invalid JSON output from 'bs {command_name}': {exc}",
                why="The CLI returned non-JSON stdout where JSON was expected.",
                suggestion="Check the bs version supports --json for this subcommand.",
                stdout=stdout,
                command=(self.binary, *args),
            ) from exc

    # ------------------------------------------------------------------
    # Core CLI commands
    # ------------------------------------------------------------------

    def search(
        self,
        query: str,
        *,
        limit: int = 8,
        timeout: float | None = None,
    ) -> Any:
        args = ["search", query, "--limit", str(limit), "--json"]
        return self._run_json("search", args, timeout=timeout)

    def fetch(
        self,
        url: str,
        *,
        format: str = "md",
        css: str | None = None,
        impersonate: str = "safari",
        no_fallbacks: bool = False,
        no_challenges: bool = False,
        timeout_ms: int = 30_000,
        raw: bool = False,
        outline: bool = False,
        no_links: bool = False,
        timeout: float | None = None,
    ) -> Any:
        args = [
            "fetch",
            url,
            "--format",
            format,
            "--impersonate",
            impersonate,
            "--timeout",
            str(timeout_ms),
        ]
        if css:
            args.extend(["--css", css])
        if no_fallbacks:
            args.append("--no-fallbacks")
        if no_challenges:
            args.append("--no-challenges")
        if raw:
            args.append("--raw")
        if outline:
            args.append("--outline")
        if no_links:
            args.append("--no-links")
        args.append("--json")
        return self._run_json("fetch", args, timeout=timeout)

    def extract(
        self,
        method: str,
        url: str,
        out: str | os.PathLike[str],
        *,
        css_selector: str | None = None,
        main_only: bool = True,
        headers: Sequence[str] | None = None,
        data: str | None = None,
        json_body: str | None = None,
        cookies: str | None = None,
        impersonate: str = "safari",
        timeout_s: int = 30,
        timeout: float | None = None,
    ) -> dict[str, Any]:
        args = [
            "extract",
            method.lower(),
            url,
            str(out),
            "--main-only",
            "true" if main_only else "false",
            "--impersonate",
            impersonate,
            "--timeout",
            str(timeout_s),
        ]
        if css_selector:
            args.extend(["--css-selector", css_selector])
        if headers:
            for header in headers:
                args.extend(["--header", header])
        if data is not None:
            args.extend(["--data", data])
        if json_body is not None:
            args.extend(["--json-body", json_body])
        if cookies is not None:
            args.extend(["--cookies", cookies])
        stdout = self._run_raw("extract", args, timeout=timeout)
        return {
            "ok": True,
            "method": method.lower(),
            "url": url,
            "out": str(out),
            "output": stdout.strip(),
        }

    def docs(
        self,
        target: str,
        *,
        query: str | None = None,
        version: str | None = None,
        ecosystem: str | None = None,
        limit: int = 8,
        timeout: float | None = None,
    ) -> Any:
        args = ["docs", target, "--limit", str(limit)]
        if query:
            args.extend(["--query", query])
        if version:
            args.extend(["--version", version])
        if ecosystem:
            args.extend(["--ecosystem", ecosystem])
        args.append("--json")
        return self._run_json("docs", args, timeout=timeout)

    def research(
        self,
        query: str,
        *,
        depth: int = 1,
        per_domain: int = 2,
        no_academic: bool = False,
        category: str | None = None,
        country: str | None = None,
        timeout: float | None = None,
    ) -> Any:
        args = [
            "research",
            query,
            "--depth",
            str(depth),
            "--per-domain",
            str(per_domain),
        ]
        if no_academic:
            args.append("--no-academic")
        if category is not None:
            args.extend(["--category", category])
        if country is not None:
            args.extend(["--country", country])
        args.append("--json")
        return self._run_json("research", args, timeout=timeout)

    def jobs(
        self,
        query: str | None = None,
        *,
        company: str | None = None,
        country: str | None = None,
        region: str | None = None,
        remote: bool = False,
        ats_only: bool = False,
        feeds_only: bool = False,
        analyze: bool = False,
        limit: int = 15,
        timeout: float | None = None,
    ) -> Any:
        args = ["jobs"]
        if query:
            args.append(query)
        if company:
            args.extend(["--company", company])
        if country:
            args.extend(["--country", country])
        if region:
            args.extend(["--region", region])
        if remote:
            args.append("--remote")
        if ats_only:
            args.append("--ats-only")
        if feeds_only:
            args.append("--feeds-only")
        if analyze:
            args.append("--analyze")
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("jobs", args, timeout=timeout)

    def papers(
        self,
        query: str,
        *,
        sources: Sequence[str] | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        args = ["papers", query]
        if sources:
            args.extend(["--source", ",".join(sources)])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("papers", args, timeout=timeout)

    def audit(
        self,
        url: str,
        *,
        keywords: bool = False,
        cro: bool = False,
        max_graph_pages: int = 0,
        graph_db: str | os.PathLike[str] | None = None,
        timeout: float | None = None,
    ) -> Any:
        args = ["audit", url]
        if keywords:
            args.append("--keywords")
        if cro:
            args.append("--cro")
        if max_graph_pages:
            args.extend(["--max-graph-pages", str(max_graph_pages)])
        if graph_db is not None:
            args.extend(["--graph-db", str(graph_db)])
        args.append("--json")
        return self._run_json("audit", args, timeout=timeout)

    def hunter(
        self,
        target: str | None = None,
        *,
        handle: bool = False,
        rdap: bool = False,
        subdomains: bool = False,
        tech: bool = False,
        site: str | None = None,
        ioc: bool = False,
        ioc_window: str | None = None,
        ioc_type: str | None = None,
        check_url: str | None = None,
        check_ip: str | None = None,
        check_hash: str | None = None,
        limit: int | None = None,
        timeout: float | None = None,
    ) -> Any:
        args = ["hunter"]
        if target:
            args.append(target)
        if handle:
            args.append("--handle")
        if rdap:
            args.append("--rdap")
        if subdomains:
            args.append("--subdomains")
        if tech:
            args.append("--tech")
        if site:
            args.extend(["--site", site])
        if ioc:
            args.append("--ioc")
        if ioc_window:
            args.extend(["--ioc-window", ioc_window])
        if ioc_type:
            args.extend(["--ioc-type", ioc_type])
        if check_url:
            args.extend(["--check-url", check_url])
        if check_ip:
            args.extend(["--check-ip", check_ip])
        if check_hash:
            args.extend(["--check-hash", check_hash])
        if limit is not None:
            args.extend(["--limit", str(limit)])
        args.append("--json")
        return self._run_json("hunter", args, timeout=timeout)

    def local(
        self,
        query: str | None = None,
        *,
        sessions: bool = False,
        allow_local_roots: Sequence[str | os.PathLike[str]] | None = None,
        watch: bool = False,
        props: str | os.PathLike[str] | None = None,
        all_drives: bool = False,
        list_archive: str | os.PathLike[str] | None = None,
        duplicates: bool = False,
        scan: str | os.PathLike[str] | None = None,
        check_scanners: bool = False,
        git_status: str | os.PathLike[str] | None = None,
        mode: str = "hybrid",
        limit: int = 25,
        timeout: float | None = None,
    ) -> Any:
        args = ["local"]
        if query:
            args.append(query)
        if sessions:
            args.append("--sessions")
        if allow_local_roots:
            for root in allow_local_roots:
                args.extend(["--allow-local-root", str(root)])
        if watch:
            args.append("--watch")
        if props is not None:
            args.extend(["--props", str(props)])
        if all_drives:
            args.append("--all-drives")
        if list_archive is not None:
            args.extend(["--list-archive", str(list_archive)])
        if duplicates:
            args.append("--duplicates")
        if scan is not None:
            args.extend(["--scan", str(scan)])
        if check_scanners:
            args.append("--check-scanners")
        if git_status is not None:
            args.extend(["--git-status", str(git_status)])
        args.extend(["--mode", mode, "--limit", str(limit), "--json"])
        return self._run_json("local", args, timeout=timeout)

    def colors(
        self,
        action: str,
        a: str | None = None,
        b: str | None = None,
        *,
        scheme: str | None = None,
        ratio: float | None = None,
        timeout: float | None = None,
    ) -> Any:
        args = ["colors", action]
        if a is not None:
            args.append(a)
        if b is not None:
            args.append(b)
        if scheme:
            args.extend(["--scheme", scheme])
        if ratio is not None:
            args.extend(["--ratio", str(ratio)])
        args.append("--json")
        return self._run_json("colors", args, timeout=timeout)

    def pkg(
        self,
        name: str | None = None,
        *,
        ecosystem: str = "crates",
        manifest: str | os.PathLike[str] | None = None,
        advisories: bool = True,
        timeout: float | None = None,
    ) -> Any:
        args = ["pkg"]
        if name:
            args.append(name)
        args.extend(["--ecosystem", ecosystem])
        if manifest is not None:
            args.extend(["--manifest", str(manifest)])
        args.extend(["--advisories", "true" if advisories else "false", "--json"])
        return self._run_json("pkg", args, timeout=timeout)

    def git(
        self,
        target: str,
        target_arg: str | None = None,
        *,
        ingest: bool = False,
        compress: bool = False,
        diagram: bool = False,
        wiki: bool = False,
        search: str | None = None,
        awesome: bool = False,
        branch: str | None = None,
        subpath: str | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        args = ["git", target]
        if target_arg is not None:
            args.append(target_arg)
        if ingest:
            args.append("--ingest")
        if compress:
            args.append("--compress")
        if diagram:
            args.append("--diagram")
        if wiki:
            args.append("--wiki")
        if search:
            args.extend(["--search", search])
        if awesome:
            args.append("--awesome")
        if branch:
            args.extend(["--branch", branch])
        if subpath:
            args.extend(["--subpath", subpath])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("git", args, timeout=timeout)

    # ------------------------------------------------------------------
    # Wave 5: config & local AI helpers
    # ------------------------------------------------------------------

    def config_get(self, key: str, *, timeout: float | None = None) -> str:
        """Read a single dot-key from Beast Search's ``config.toml``."""
        return self._run_raw("config.get", ["config", "get", key], timeout=timeout).strip()

    def config_set(
        self,
        key: str,
        value: str | bool | int | float,
        *,
        timeout: float | None = None,
    ) -> str:
        """Persist a single dot-key value in Beast Search's ``config.toml``."""
        rendered = (
            ("true" if value else "false")
            if isinstance(value, bool)
            else str(value)
        )
        return self._run_raw(
            "config.set", ["config", "set", key, rendered], timeout=timeout
        ).strip()

    def config_list(self, *, timeout: float | None = None) -> dict[str, str]:
        """Return all dot-key configuration entries as a dictionary."""
        raw = self._run_raw("config.list", ["config", "list"], timeout=timeout)
        entries: dict[str, str] = {}
        for line in raw.splitlines():
            stripped = line.strip()
            if not stripped or "=" not in stripped:
                continue
            key, val = stripped.split("=", 1)
            entries[key.strip()] = val.strip()
        return entries

    def config_reset(self, *, timeout: float | None = None) -> str:
        """Reset Beast Search's ``config.toml`` to defaults."""
        return self._run_raw("config.reset", ["config", "reset"], timeout=timeout).strip()

    def local_ai_status(self, *, timeout: float | None = None) -> dict[str, Any]:
        """Return the current ``local_ai.*`` configuration status."""
        cfg = self.config_list(timeout=timeout)
        return {
            "tier": cfg.get("local_ai.tier", "off"),
            "extract_model_path": cfg.get("local_ai.extract_model_path") or None,
            "vision_model_path": cfg.get("local_ai.vision_model_path") or None,
            "ocr_fallback": _parse_bool(cfg.get("local_ai.ocr_fallback", "false")),
        }

    def local_ai_set_tier(self, tier: str, *, timeout: float | None = None) -> str:
        """Set ``local_ai.tier`` to one of ``off``, ``low``, ``medium``, or ``high``."""
        normalized = tier.strip().lower()
        if normalized not in VALID_LOCAL_AI_TIERS:
            raise ValueError(
                f"invalid local_ai tier {tier!r} (expected one of: {', '.join(VALID_LOCAL_AI_TIERS)})"
            )
        return self.config_set("local_ai.tier", normalized, timeout=timeout)

    # ------------------------------------------------------------------
    # Wave D & Wave E: academia, startups, config sources, communities, music, sponsors
    # ------------------------------------------------------------------

    def academia_uni(
        self,
        query: str,
        *,
        country: str | None = None,
        compare: bool = False,
        limit: int = 15,
        timeout: float | None = None,
    ) -> Any:
        """Search or compare universities via ``bs academia uni``."""
        args = ["academia", "uni", query]
        if country:
            args.extend(["--country", country])
        if compare:
            args.append("--compare")
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("academia.uni", args, timeout=timeout)

    def academia_scholarships(
        self,
        query: str | None = None,
        *,
        country: str | None = None,
        host_country: str | None = None,
        origin_country: str | None = None,
        field: str | None = None,
        level: str | None = None,
        ics: str | os.PathLike[str] | None = None,
        limit: int = 12,
        timeout: float | None = None,
    ) -> Any:
        """Search scholarships via ``bs academia scholarships``."""
        args = ["academia", "scholarships"]
        if query:
            args.append(query)
        if country:
            args.extend(["--country", country])
        if host_country:
            args.extend(["--host-country", host_country])
        if origin_country:
            args.extend(["--origin-country", origin_country])
        if field:
            args.extend(["--field", field])
        if level:
            args.extend(["--level", level])
        if ics is not None:
            args.extend(["--ics", str(ics)])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("academia.scholarships", args, timeout=timeout)

    def academia_tests(
        self,
        query: str | None = None,
        *,
        country: str | None = None,
        live_dates: bool = False,
        limit: int = 22,
        timeout: float | None = None,
    ) -> Any:
        """Search entrance test specs via ``bs academia tests``."""
        args = ["academia", "tests"]
        if query:
            args.append(query)
        if country:
            args.extend(["--country", country])
        if live_dates:
            args.append("--live-dates")
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("academia.tests", args, timeout=timeout)

    def academia_visa(
        self,
        *,
        country: str | None = None,
        timeout: float | None = None,
    ) -> Any:
        """Look up official government student visa portals via ``bs academia visa``."""
        args = ["academia", "visa"]
        if country:
            args.extend(["--country", country])
        args.append("--json")
        return self._run_json("academia.visa", args, timeout=timeout)

    def academia_exchanges(
        self,
        query: str | None = None,
        *,
        region: str | None = None,
        level: str | None = None,
        registries: bool = False,
        timeout: float | None = None,
    ) -> Any:
        """Search exchange programs or regional registries via ``bs academia exchanges``."""
        args = ["academia", "exchanges"]
        if query:
            args.append(query)
        if region:
            args.extend(["--region", region])
        if level:
            args.extend(["--level", level])
        if registries:
            args.append("--registries")
        args.append("--json")
        return self._run_json("academia.exchanges", args, timeout=timeout)

    def startups(
        self,
        query: str,
        *,
        mode: str = "launches",
        batch: str | None = None,
        country: str | None = None,
        program_type: str | None = None,
        open_only: bool = False,
        equity_free: bool = False,
        ics: str | os.PathLike[str] | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search startups, grants/funding, funded precedents, launches, or sponsors."""
        args = ["startups", query, "--mode", mode]
        if batch:
            args.extend(["--batch", batch])
        if country:
            args.extend(["--country", country])
        if program_type:
            args.extend(["--type", program_type])
        if open_only:
            args.append("--open-only")
        if equity_free:
            args.append("--equity-free")
        if ics is not None:
            args.extend(["--ics", str(ics)])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("startups", args, timeout=timeout)

    def config_sources_list(self, *, timeout: float | None = None) -> str:
        """List overlay sources via ``bs config sources list``."""
        return self._run_raw(
            "config.sources.list", ["config", "sources", "list"], timeout=timeout
        ).strip()

    def config_sources_init(self, name: str, *, timeout: float | None = None) -> str:
        """Initialize an overlay template via ``bs config sources init <name>``."""
        return self._run_raw(
            "config.sources.init", ["config", "sources", "init", name], timeout=timeout
        ).strip()

    def config_sources_validate(
        self, name: str | None = None, *, timeout: float | None = None
    ) -> str:
        """Validate one or all overlay files via ``bs config sources validate [name]``."""
        args = ["config", "sources", "validate"]
        if name:
            args.append(name)
        return self._run_raw("config.sources.validate", args, timeout=timeout).strip()

    def config_sources_import_opml(
        self, file: str | os.PathLike[str], *, timeout: float | None = None
    ) -> str:
        """Import OPML feeds via ``bs config sources import-opml <file>``."""
        return self._run_raw(
            "config.sources.import-opml",
            ["config", "sources", "import-opml", str(file)],
            timeout=timeout,
        ).strip()

    def config_sources_export_opml(
        self, file: str | os.PathLike[str], *, timeout: float | None = None
    ) -> str:
        """Export OPML feeds via ``bs config sources export-opml <file>``."""
        return self._run_raw(
            "config.sources.export-opml",
            ["config", "sources", "export-opml", str(file)],
            timeout=timeout,
        ).strip()

    def communities(
        self,
        query: str,
        *,
        platforms: Sequence[str] | None = None,
        persona: str | None = None,
        limit: int = 25,
        timeout: float | None = None,
    ) -> Any:
        """Discover public communities via ``bs communities``."""
        args = ["communities", query]
        if platforms:
            args.extend(["--platform", ",".join(platforms)])
        if persona:
            args.extend(["--persona", persona])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("communities", args, timeout=timeout)

    def music(
        self,
        query: str,
        *,
        kind: str = "track",
        source: str | None = None,
        artist: str | None = None,
        license_type: str | None = None,
        audio_source: str | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search CC0/open music & SFX via ``bs music``."""
        args = ["music", query, "--kind", kind]
        if source:
            args.extend(["--source", source])
        if artist:
            args.extend(["--artist", artist])
        if license_type:
            args.extend(["--license-type", license_type])
        if audio_source:
            args.extend(["--audio-source", audio_source])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("music", args, timeout=timeout)

    def sponsors(
        self,
        query: str,
        *,
        handle: str | None = None,
        url: str | None = None,
        limit: int = 25,
        timeout: float | None = None,
    ) -> Any:
        """Discover public sponsor signals via ``bs sponsors``."""
        args = ["sponsors", query]
        if handle:
            args.extend(["--handle", handle])
        if url:
            args.extend(["--url", url])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("sponsors", args, timeout=timeout)

    def investors(
        self,
        query: str,
        *,
        stage: str | None = None,
        sector: str | None = None,
        geo: str | None = None,
        limit: int = 25,
        timeout: float | None = None,
    ) -> Any:
        """Discover public investor signals via ``bs investors``."""
        args = ["investors", query]
        if stage:
            args.extend(["--stage", stage])
        if sector:
            args.extend(["--sector", sector])
        if geo:
            args.extend(["--geo", geo])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("investors", args, timeout=timeout)

    def visas(
        self,
        country: str,
        *,
        visa_type: str | None = None,
        live: bool = False,
        timeout: float | None = None,
    ) -> Any:
        """Look up official government visa portals via ``bs visas``."""
        args = ["visas", "--country", country]
        if visa_type:
            args.extend(["--type", visa_type])
        if live:
            args.append("--live")
        args.append("--json")
        return self._run_json("visas", args, timeout=timeout)

    def shop(
        self,
        query: str,
        *,
        kind: str = "product",
        country: str | None = None,
        currency: str | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search open product/barcode databases, Open Prices, FX, and travel deep links via ``bs shop``."""
        args = ["shop", query, "--kind", kind]
        if country:
            args.extend(["--country", country])
        if currency:
            args.extend(["--currency", currency])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("shop", args, timeout=timeout)

    def deals(
        self,
        query: str | None = None,
        *,
        category: str = "general",
        region: str | None = None,
        limit: int = 15,
        timeout: float | None = None,
    ) -> Any:
        """Discover verified/community deals with coupon-farm blocking via ``bs deals``."""
        args = ["deals"]
        if query:
            args.append(query)
        args.extend(["--category", category])
        if region:
            args.extend(["--region", region])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("deals", args, timeout=timeout)

    # ------------------------------------------------------------------
    # Lead finder, legal, safety, and watch
    # ------------------------------------------------------------------

    def prospects(
        self,
        query: str,
        *,
        mode: str = "b2b",
        sources: Sequence[str] | None = None,
        ats_slugs: Sequence[str] | None = None,
        app_id: str | None = None,
        country: str | None = None,
        limit: int = 25,
        timeout: float | None = None,
    ) -> Any:
        """Discover ethical public-signal B2B/B2C prospects via ``bs prospects``."""
        args = ["prospects", query, "--mode", mode]
        if sources:
            args.extend(["--source", ",".join(sources)])
        if ats_slugs:
            args.extend(["--ats", ",".join(ats_slugs)])
        if app_id:
            args.extend(["--app-id", app_id])
        if country:
            args.extend(["--country", country])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("prospects", args, timeout=timeout)

    def legal(
        self,
        query: str | None = None,
        *,
        country: str | None = None,
        kind: str | None = None,
        limit: int = 15,
        list_sources: bool = False,
        timeout: float | None = None,
    ) -> Any:
        """Search official legislation, regulations, and case law via ``bs legal``."""
        args = ["legal"]
        if query:
            args.append(query)
        if country:
            args.extend(["--country", country])
        if kind:
            args.extend(["--kind", kind])
        if list_sources:
            args.append("--list-sources")
        else:
            args.extend(["--limit", str(limit)])
        args.append("--json")
        return self._run_json("legal", args, timeout=timeout)

    def safety(
        self,
        query: str | None = None,
        *,
        category: str | None = None,
        country: str | None = None,
        region: str | None = None,
        year: int | None = None,
        limit: int = 15,
        list_sources: bool = False,
        timeout: float | None = None,
    ) -> Any:
        """Search global recalls, drug labels/pricing, CFPB complaints, and food scores via ``bs safety``."""
        args = ["safety"]
        if query:
            args.append(query)
        if not list_sources and category is not None:
            args.extend(["--category", category])
        if country:
            args.extend(["--country", country])
        if region:
            args.extend(["--region", region])
        if year is not None:
            args.extend(["--year", str(year)])
        if list_sources:
            args.append("--list-sources")
        else:
            args.extend(["--limit", str(limit)])
        args.append("--json")
        return self._run_json("safety", args, timeout=timeout)

    def watch_status(
        self,
        *,
        state_file: str | os.PathLike[str] | None = None,
        timeout: float | None = None,
    ) -> Any:
        """Read persisted watched items via ``bs watch status``."""
        args = ["watch", "status"]
        if state_file is not None:
            args.extend(["--state-file", str(state_file)])
        args.append("--json")
        return self._run_json("watch.status", args, timeout=timeout)

    def watch_price(
        self,
        key: str,
        *,
        price_cents: int,
        currency: str = "USD",
        stock: str = "unknown",
        url: str | None = None,
        state_file: str | os.PathLike[str] | None = None,
        timeout: float | None = None,
    ) -> Any:
        """Record a price and stock snapshot via ``bs watch price``."""
        args = [
            "watch",
            "price",
            key,
            "--price-cents",
            str(price_cents),
            "--currency",
            currency,
            "--stock",
            stock,
        ]
        if url:
            args.extend(["--url", url])
        if state_file is not None:
            args.extend(["--state-file", str(state_file)])
        args.append("--json")
        return self._run_json("watch.price", args, timeout=timeout)

    def watch_page(
        self,
        key: str,
        *,
        url: str | None = None,
        body: str | None = None,
        state_file: str | os.PathLike[str] | None = None,
        timeout: float | None = None,
    ) -> Any:
        """Record a page snapshot and detect diffs via ``bs watch page``."""
        args = ["watch", "page", key]
        if url:
            args.extend(["--url", url])
        if body is not None:
            args.extend(["--body", body])
        if state_file is not None:
            args.extend(["--state-file", str(state_file)])
        args.append("--json")
        return self._run_json("watch.page", args, timeout=timeout)

    # ------------------------------------------------------------------
    # B44 Tier 2: media, news, maps, intent, patents, books, social, doomscroll
    # ------------------------------------------------------------------

    def media(
        self,
        query: str,
        *,
        kind: str = "all",
        source: str | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search royalty-free media via ``bs media``."""
        args = ["media", query, "--kind", kind]
        if source:
            args.extend(["--source", source])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("media", args, timeout=timeout)

    def news(
        self,
        query: str | None = None,
        *,
        country: str | None = None,
        topic: str | None = None,
        limit: int = 15,
        timeout: float | None = None,
    ) -> Any:
        """Search news feeds via ``bs news``."""
        args = ["news"]
        if query:
            args.append(query)
        if country:
            args.extend(["--country", country])
        if topic:
            args.extend(["--topic", topic])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("news", args, timeout=timeout)

    def maps(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search maps and places via ``bs maps``."""
        args = ["maps", query, "--limit", str(limit), "--json"]
        return self._run_json("maps", args, timeout=timeout)

    def intent(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Classify search intent via ``bs intent``."""
        args = ["intent", query, "--limit", str(limit), "--json"]
        return self._run_json("intent", args, timeout=timeout)

    def patents(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search patents via ``bs patents``."""
        args = ["patents", query, "--limit", str(limit), "--json"]
        return self._run_json("patents", args, timeout=timeout)

    def books(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search books via ``bs books``."""
        args = ["books", query, "--limit", str(limit), "--json"]
        return self._run_json("books", args, timeout=timeout)

    def reddit(
        self,
        query: str,
        *,
        subreddit: str | None = None,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search Reddit via ``bs reddit``."""
        args = ["reddit", query]
        if subreddit:
            args.extend(["--subreddit", subreddit])
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("reddit", args, timeout=timeout)

    def x(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search X (Twitter) via ``bs x``."""
        args = ["x", query, "--limit", str(limit), "--json"]
        return self._run_json("x", args, timeout=timeout)

    def youtube(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search YouTube via ``bs youtube``."""
        args = ["youtube", query, "--limit", str(limit), "--json"]
        return self._run_json("youtube", args, timeout=timeout)

    def insta(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search Instagram via ``bs insta``."""
        args = ["insta", query, "--limit", str(limit), "--json"]
        return self._run_json("insta", args, timeout=timeout)

    def facebook(
        self,
        query: str,
        *,
        limit: int = 10,
        timeout: float | None = None,
    ) -> Any:
        """Search Facebook via ``bs facebook``."""
        args = ["facebook", query, "--limit", str(limit), "--json"]
        return self._run_json("facebook", args, timeout=timeout)

    def doomscroll(
        self,
        query: str | None = None,
        *,
        limit: int = 15,
        timeout: float | None = None,
    ) -> Any:
        """Fetch curated doomscroll feed via ``bs doomscroll``."""
        args = ["doomscroll"]
        if query:
            args.append(query)
        args.extend(["--limit", str(limit), "--json"])
        return self._run_json("doomscroll", args, timeout=timeout)
