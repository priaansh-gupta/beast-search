"""Unit tests for the zero-dependency Beast Search Python SDK."""

from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from typing import Any

from beast_search import (
    BeastBinaryNotFoundError,
    BeastClient,
    BeastOutputLimitError,
    BeastSearchError,
    BeastTimeoutError,
    CallbackHook,
    ErrorEnvelope,
    HookEvent,
    __version__,
    resolve_binary,
)


def _completed(
    args: list[str],
    *,
    returncode: int = 0,
    stdout: str = "{}",
    stderr: str = "",
) -> subprocess.CompletedProcess[str]:
    return subprocess.CompletedProcess(
        args=args,
        returncode=returncode,
        stdout=stdout,
        stderr=stderr,
    )


class TestBinaryResolution(unittest.TestCase):
    def test_version_is_0_4_9(self) -> None:
        self.assertEqual(__version__, "0.4.9")

    def test_explicit_binary_takes_precedence(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bin_path = Path(tmp) / "custom-bs"
            bin_path.write_text("", encoding="utf-8")
            resolved = resolve_binary(bin_path, env={"BS_BIN": "/missing/bs"})
            self.assertEqual(resolved, str(bin_path))

    def test_explicit_binary_missing_raises(self) -> None:
        with self.assertRaises(BeastBinaryNotFoundError) as ctx:
            resolve_binary("/definitely/missing/bs")
        self.assertIn("not found", str(ctx.exception))

    def test_bs_bin_env_var(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bin_path = Path(tmp) / "bs.exe"
            bin_path.write_text("", encoding="utf-8")
            resolved = resolve_binary(env={"BS_BIN": str(bin_path)}, which=lambda _: None)
            self.assertEqual(resolved, str(bin_path))

    def test_which_windows_prefers_bs_exe(self) -> None:
        seen: list[str] = []

        def fake_which(name: str) -> str | None:
            seen.append(name)
            return r"C:\bin\bs.exe" if name == "bs.exe" else None

        resolved = resolve_binary(env={}, platform="win32", which=fake_which, candidates=[])
        self.assertEqual(resolved, r"C:\bin\bs.exe")
        self.assertEqual(seen, ["bs.exe"])

    def test_which_posix_uses_bs(self) -> None:
        seen: list[str] = []

        def fake_which(name: str) -> str | None:
            seen.append(name)
            return "/usr/local/bin/bs" if name == "bs" else None

        resolved = resolve_binary(env={}, platform="linux", which=fake_which, candidates=[])
        self.assertEqual(resolved, "/usr/local/bin/bs")
        self.assertEqual(seen, ["bs"])

    def test_local_bin_candidate_fallback(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            candidate = Path(tmp) / "bs"
            candidate.write_text("", encoding="utf-8")
            resolved = resolve_binary(
                env={},
                platform="darwin",
                which=lambda _: None,
                candidates=[Path(tmp) / "nope", candidate],
            )
            self.assertEqual(resolved, str(candidate))

    def test_missing_binary_raises_self_healing_error(self) -> None:
        with self.assertRaises(BeastBinaryNotFoundError) as ctx:
            resolve_binary(env={}, platform="linux", which=lambda _: None, candidates=[])
        self.assertIsNotNone(ctx.exception.suggestion)

    def test_windows_rejects_cmd_shim_without_js_and_ignores_which_cmd(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            shim = Path(tmp) / "bs.CMD"
            shim.write_text("@echo off\n", encoding="utf-8")

            with self.assertRaises(BeastBinaryNotFoundError) as ctx:
                resolve_binary(shim, env={}, platform="win32")
            self.assertIn("refusing to execute Windows batch shim", str(ctx.exception))

            with self.assertRaises(BeastBinaryNotFoundError):
                resolve_binary(
                    env={"PATH": tmp},
                    platform="win32",
                    which=lambda _: str(shim),
                    candidates=[],
                )

    def test_windows_unwraps_npm_js_shim_and_uses_bs_binary_path(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shim = root / "bs.CMD"
            shim.write_text("@echo off\n", encoding="utf-8")
            js_shim = root / "node_modules" / "@priaansh-gupta" / "beast-search" / "bin" / "bs.js"
            js_shim.parent.mkdir(parents=True)
            js_shim.write_text("// shim\n", encoding="utf-8")

            resolved = resolve_binary(
                env={"PATH": str(root)},
                platform="win32",
                which=lambda _: str(shim),
                candidates=[],
            )
            self.assertEqual(resolved, str(js_shim))

            native_exe = root / "native" / "bs.exe"
            native_exe.parent.mkdir(parents=True)
            native_exe.write_text("", encoding="utf-8")
            bp_resolved = resolve_binary(
                env={"BS_BINARY_PATH": str(native_exe), "PATH": str(root)},
                platform="win32",
                which=lambda _: str(shim),
                candidates=[],
            )
            self.assertEqual(bp_resolved, str(native_exe))

    def test_windows_cache_picks_newest_version(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            for ver in ("v0.4.7", "v0.4.8", "v0.10.0"):
                exe = home / ".cache" / "beast-search" / ver / "bs.exe"
                exe.parent.mkdir(parents=True)
                exe.write_text("", encoding="utf-8")

            resolved = resolve_binary(
                env={"USERPROFILE": str(home), "PATH": ""},
                platform="win32",
                which=lambda _: None,
            )
            self.assertEqual(resolved, str(home / ".cache" / "beast-search" / "v0.10.0" / "bs.exe"))

    def test_shell_metacharacters_passed_verbatim_without_shell(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fake_bin = Path(tmp) / "bs.exe"
            fake_bin.write_text("", encoding="utf-8")
            calls: list[tuple[list[str], dict[str, Any]]] = []

            def fake_runner(argv: list[str], **kwargs: Any) -> subprocess.CompletedProcess[str]:
                calls.append((list(argv), kwargs))
                return _completed(argv, stdout='{"ok": true}')

            client = BeastClient(binary=fake_bin, runner=fake_runner)
            nasty = "a & b | c ^ d %PATH%"
            client.search(nasty, limit=0)
            argv, kwargs = calls[-1]
            self.assertFalse(kwargs["shell"])
            self.assertEqual(argv, [str(fake_bin), "search", nasty, "--limit", "0", "--json"])


class TestArgBuildingAndNoShell(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.fake_bin = Path(self._tmp.name) / "bs"
        self.fake_bin.write_text("", encoding="utf-8")
        self.calls: list[tuple[list[str], dict[str, Any]]] = []
        self.next_stdout = '{"ok": true}'

        def fake_runner(argv: list[str], **kwargs: Any) -> subprocess.CompletedProcess[str]:
            self.calls.append((list(argv), kwargs))
            return _completed(argv, stdout=self.next_stdout)

        self.client = BeastClient(
            binary=self.fake_bin,
            timeout=15.0,
            text_only=True,
            max_chars=4000,
            budget_tokens=1000,
            runner=fake_runner,
        )

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def _last_argv(self) -> list[str]:
        argv, kwargs = self.calls[-1]
        self.assertFalse(kwargs["shell"])
        self.assertEqual(kwargs["timeout"], 15.0)
        return argv

    def test_core_commands_arg_building(self) -> None:
        prefix = [
            str(self.fake_bin),
            "--text-only",
            "--max-chars",
            "4000",
            "--budget-tokens",
            "1000",
        ]

        self.client.search("rust async", limit=5)
        self.assertEqual(self._last_argv(), [*prefix, "search", "rust async", "--limit", "5", "--json"])

        self.client.fetch(
            "https://example.com",
            format="text",
            css="article",
            impersonate="chrome",
            no_fallbacks=True,
            no_challenges=True,
            timeout_ms=12000,
            raw=True,
            outline=True,
            no_links=True,
        )
        self.assertEqual(
            self._last_argv(),
            [
                *prefix,
                "fetch",
                "https://example.com",
                "--format",
                "text",
                "--impersonate",
                "chrome",
                "--timeout",
                "12000",
                "--css",
                "article",
                "--no-fallbacks",
                "--no-challenges",
                "--raw",
                "--outline",
                "--no-links",
                "--json",
            ],
        )

        self.next_stdout = "saved"
        extract_res = self.client.extract(
            "POST",
            "https://example.com/api",
            "out.json",
            css_selector=".main",
            main_only=False,
            headers=["X-Test: 1"],
            json_body='{"a":1}',
            cookies="a=b",
        )
        self.assertTrue(extract_res["ok"])
        self.assertEqual(
            self._last_argv(),
            [
                *prefix,
                "extract",
                "post",
                "https://example.com/api",
                "out.json",
                "--main-only",
                "false",
                "--impersonate",
                "safari",
                "--timeout",
                "30",
                "--css-selector",
                ".main",
                "--header",
                "X-Test: 1",
                "--json-body",
                '{"a":1}',
                "--cookies",
                "a=b",
            ],
        )

        self.next_stdout = '{"ok": true}'
        self.client.docs("tokio", query="spawn", version="1.40", ecosystem="docsrs", limit=4)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "docs", "tokio", "--limit", "4", "--query", "spawn", "--version", "1.40", "--ecosystem", "docsrs", "--json"],
        )

        self.client.research("quic", depth=2, per_domain=3, no_academic=True)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "research", "quic", "--depth", "2", "--per-domain", "3", "--no-academic", "--json"],
        )

        self.client.jobs("rust", company="acme", country="US", region="americas", remote=True, ats_only=True, limit=10)
        self.assertEqual(
            self._last_argv(),
            [
                *prefix,
                "jobs",
                "rust",
                "--company",
                "acme",
                "--country",
                "US",
                "--region",
                "americas",
                "--remote",
                "--ats-only",
                "--limit",
                "10",
                "--json",
            ],
        )

        self.client.papers("llm", sources=["arxiv", "openalex"], limit=6)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "papers", "llm", "--source", "arxiv,openalex", "--limit", "6", "--json"],
        )

        self.client.audit("https://example.com", keywords=True, cro=True, max_graph_pages=3, graph_db="g.redb")
        self.assertEqual(
            self._last_argv(),
            [*prefix, "audit", "https://example.com", "--keywords", "--cro", "--max-graph-pages", "3", "--graph-db", "g.redb", "--json"],
        )

        self.client.hunter("octocat", handle=True, ioc=True, ioc_window="week", limit=20)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "hunter", "octocat", "--handle", "--ioc", "--ioc-window", "week", "--limit", "20", "--json"],
        )

        self.client.local("config", sessions=True, allow_local_roots=["/docs"], mode="bm25", limit=5)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "local", "config", "--sessions", "--allow-local-root", "/docs", "--mode", "bm25", "--limit", "5", "--json"],
        )

        self.client.colors("mix", "#112233", "#ffffff", ratio=0.5)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "colors", "mix", "#112233", "#ffffff", "--ratio", "0.5", "--json"],
        )

        self.client.pkg("serde", ecosystem="crates", advisories=False)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "pkg", "serde", "--ecosystem", "crates", "--advisories", "false", "--json"],
        )

        self.client.git("rust-lang/rust", diagram=True, branch="main", subpath="src", limit=3)
        self.assertEqual(
            self._last_argv(),
            [*prefix, "git", "rust-lang/rust", "--diagram", "--branch", "main", "--subpath", "src", "--limit", "3", "--json"],
        )


class TestHooksAndErrors(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.fake_bin = Path(self._tmp.name) / "bs"
        self.fake_bin.write_text("", encoding="utf-8")

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_hooks_invoked_on_success(self) -> None:
        events: list[tuple[str, HookEvent]] = []
        hook = CallbackHook(
            before_call=lambda ev: events.append(("before", ev)),
            after_call=lambda ev: events.append(("after", ev)),
            on_error=lambda ev: events.append(("error", ev)),
        )
        client = BeastClient(
            binary=self.fake_bin,
            hooks=[hook],
            runner=lambda argv, **_: _completed(argv, stdout='{"results": []}'),
        )
        res = client.search("hello")
        self.assertEqual(res, {"results": []})
        self.assertEqual([kind for kind, _ in events], ["before", "after"])
        self.assertEqual(events[1][1].command, "search")
        self.assertEqual(events[1][1].exit_code, 0)
        self.assertIsNotNone(events[1][1].duration_ms)

    def test_self_healing_json_error_envelope_and_on_error_hook(self) -> None:
        envelope = {
            "error": "unrecognized subcommand 'serach'",
            "why": "The requested subcommand is not registered.",
            "suggestion": "did you mean 'bs search'?",
            "example": "bs search --help",
        }
        seen_errors: list[HookEvent] = []
        hook = CallbackHook(on_error=seen_errors.append)
        client = BeastClient(
            binary=self.fake_bin,
            hooks=[hook],
            runner=lambda argv, **_: _completed(
                argv,
                returncode=2,
                stdout="",
                stderr=json.dumps(envelope),
            ),
        )
        with self.assertRaises(BeastSearchError) as ctx:
            client.search("hello")
        err = ctx.exception
        self.assertEqual(err.error, envelope["error"])
        self.assertEqual(err.why, envelope["why"])
        self.assertEqual(err.suggestion, envelope["suggestion"])
        self.assertEqual(err.example, envelope["example"])
        self.assertEqual(err.exit_code, 2)
        rendered = str(err)
        self.assertIn("error: unrecognized subcommand 'serach'", rendered)
        self.assertIn("suggestion: did you mean 'bs search'?", rendered)
        self.assertIn("example: bs search --help", rendered)
        self.assertEqual(len(seen_errors), 1)
        self.assertIs(seen_errors[0].error, err)

    def test_non_json_stderr_fallback(self) -> None:
        err = BeastSearchError.from_process_output(
            command=["bs", "search", "x"],
            returncode=1,
            stdout="",
            stderr="fatal: network unreachable\n",
        )
        self.assertEqual(err.error, "fatal: network unreachable")
        self.assertIsNone(err.suggestion)
        self.assertIsNone(err.raw_payload)

    def test_timeout_raises_beast_timeout_error(self) -> None:
        def timeout_runner(argv: list[str], **_: Any) -> subprocess.CompletedProcess[str]:
            raise subprocess.TimeoutExpired(cmd=argv, timeout=1.0)

        client = BeastClient(binary=self.fake_bin, timeout=1.0, runner=timeout_runner)
        with self.assertRaises(BeastTimeoutError):
            client.search("slow")

    def test_output_limit_raises_error(self) -> None:
        client = BeastClient(
            binary=self.fake_bin,
            max_output_bytes=16,
            runner=lambda argv, **_: _completed(argv, stdout='{"data":"' + "x" * 64 + '"}'),
        )
        with self.assertRaises(BeastOutputLimitError):
            client.search("huge")


class TestConfigAndLocalAiHelpers(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.fake_bin = Path(self._tmp.name) / "bs"
        self.fake_bin.write_text("", encoding="utf-8")
        self.calls: list[list[str]] = []

        def fake_runner(argv: list[str], **_: Any) -> subprocess.CompletedProcess[str]:
            self.calls.append(list(argv))
            if argv[1:3] == ["config", "get"]:
                return _completed(argv, stdout="lean\n")
            if argv[1:3] == ["config", "set"]:
                return _completed(argv, stdout=f"updated {argv[3]} in config.toml\n")
            if argv[1:3] == ["config", "reset"]:
                return _completed(argv, stdout="reset config.toml\n")
            if argv[1:3] == ["config", "list"]:
                return _completed(
                    argv,
                    stdout="\n".join(
                        [
                            "mcp_mode = lean",
                            "local_ai.tier = low",
                            "local_ai.extract_model_path = /models/compact-extract",
                            "local_ai.vision_model_path = ",
                            "local_ai.ocr_fallback = true",
                        ]
                    )
                    + "\n",
                )
            return _completed(argv, stdout="{}")

        self.client = BeastClient(binary=self.fake_bin, runner=fake_runner)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_config_helpers(self) -> None:
        self.assertEqual(self.client.config_get("mcp_mode"), "lean")
        self.assertIn("updated", self.client.config_set("output.json", True))
        self.assertEqual(self.calls[-1], [str(self.fake_bin), "config", "set", "output.json", "true"])

        listed = self.client.config_list()
        self.assertEqual(listed["mcp_mode"], "lean")
        self.assertEqual(listed["local_ai.tier"], "low")
        self.assertEqual(self.client.config_reset(), "reset config.toml")

    def test_local_ai_helpers(self) -> None:
        status = self.client.local_ai_status()
        self.assertEqual(
            status,
            {
                "tier": "low",
                "extract_model_path": "/models/compact-extract",
                "vision_model_path": None,
                "ocr_fallback": True,
            },
        )
        for tier in ("off", "low", "medium", "high"):
            out = self.client.local_ai_set_tier(tier)
            self.assertIn("local_ai.tier", out)
            self.assertEqual(
                self.calls[-1],
                [str(self.fake_bin), "config", "set", "local_ai.tier", tier],
            )
        with self.assertRaises(ValueError):
            self.client.local_ai_set_tier("ultra")


class TestWaveDAndEParity(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.fake_bin = Path(self._tmp.name) / "bs"
        self.fake_bin.write_text("", encoding="utf-8")
        self.calls: list[list[str]] = []

        def fake_runner(argv: list[str], **_: Any) -> subprocess.CompletedProcess[str]:
            self.calls.append(list(argv))
            if argv[1:3] == ["config", "sources"]:
                return _completed(argv, stdout="ok\n")
            return _completed(argv, stdout='{"items": [], "ok": true}')

        self.client = BeastClient(binary=self.fake_bin, runner=fake_runner)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_wave_d_and_e_arg_construction(self) -> None:
        b = str(self.fake_bin)
        res = self.client.academia_uni("MIT,ETH", country="US", compare=True, limit=5)
        self.assertTrue(res["ok"])
        self.assertEqual(
            self.calls[-1],
            [b, "academia", "uni", "MIT,ETH", "--country", "US", "--compare", "--limit", "5", "--json"],
        )

        self.client.academia_scholarships("CS", country="DE", level="masters", ics="s.ics", limit=8)
        self.assertEqual(
            self.calls[-1],
            [b, "academia", "scholarships", "CS", "--country", "DE", "--level", "masters", "--ics", "s.ics", "--limit", "8", "--json"],
        )

        self.client.academia_tests("GRE", country="US", live_dates=True, limit=3)
        self.assertEqual(
            self.calls[-1],
            [b, "academia", "tests", "GRE", "--country", "US", "--live-dates", "--limit", "3", "--json"],
        )

        self.client.academia_visa(country="GB")
        self.assertEqual(self.calls[-1], [b, "academia", "visa", "--country", "GB", "--json"])

        self.client.academia_exchanges("erasmus", region="EU", level="ug", registries=True)
        self.assertEqual(
            self.calls[-1],
            [b, "academia", "exchanges", "erasmus", "--region", "EU", "--level", "ug", "--registries", "--json"],
        )

        self.client.startups(
            "ai",
            mode="sponsors",
            batch="W24",
            country="US",
            program_type="grant",
            open_only=True,
            equity_free=True,
            ics="g.ics",
            limit=6,
        )
        self.assertEqual(
            self.calls[-1],
            [
                b,
                "startups",
                "ai",
                "--mode",
                "sponsors",
                "--batch",
                "W24",
                "--country",
                "US",
                "--type",
                "grant",
                "--open-only",
                "--equity-free",
                "--ics",
                "g.ics",
                "--limit",
                "6",
                "--json",
            ],
        )

        self.assertEqual(self.client.config_sources_list(), "ok")
        self.assertEqual(self.calls[-1], [b, "config", "sources", "list"])
        self.client.config_sources_init("news")
        self.assertEqual(self.calls[-1], [b, "config", "sources", "init", "news"])
        self.client.config_sources_validate("jobs")
        self.assertEqual(self.calls[-1], [b, "config", "sources", "validate", "jobs"])
        self.client.config_sources_import_opml("in.opml")
        self.assertEqual(self.calls[-1], [b, "config", "sources", "import-opml", "in.opml"])
        self.client.config_sources_export_opml("out.opml")
        self.assertEqual(self.calls[-1], [b, "config", "sources", "export-opml", "out.opml"])

        self.client.communities("rust", platforms=["discord", "reddit"], persona="developer", limit=15)
        self.assertEqual(
            self.calls[-1],
            [b, "communities", "rust", "--platform", "discord,reddit", "--persona", "developer", "--limit", "15", "--json"],
        )

        self.client.music("ambient", kind="lyrics", source="lrclib", artist="eno", limit=4)
        self.assertEqual(
            self.calls[-1],
            [b, "music", "ambient", "--kind", "lyrics", "--source", "lrclib", "--artist", "eno", "--limit", "4", "--json"],
        )

        self.client.sponsors("tokio", handle="tokio-rs", url="https://tokio.rs", limit=12)
        self.assertEqual(
            self.calls[-1],
            [b, "sponsors", "tokio", "--handle", "tokio-rs", "--url", "https://tokio.rs", "--limit", "12", "--json"],
        )

        self.client.investors("climate", stage="seed", sector="energy", geo="US", limit=10)
        self.assertEqual(
            self.calls[-1],
            [b, "investors", "climate", "--stage", "seed", "--sector", "energy", "--geo", "US", "--limit", "10", "--json"],
        )

        self.client.visas("GB", visa_type="innovator-founder", live=True)
        self.assertEqual(
            self.calls[-1],
            [b, "visas", "--country", "GB", "--type", "innovator-founder", "--live", "--json"],
        )

        self.client.shop("3017620422003", kind="barcode", country="FR", currency="EUR", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "shop", "3017620422003", "--kind", "barcode", "--country", "FR", "--currency", "EUR", "--limit", "5", "--json"],
        )

        self.client.deals("laptop", category="tech", region="US", limit=8)
        self.assertEqual(
            self.calls[-1],
            [b, "deals", "laptop", "--category", "tech", "--region", "US", "--limit", "8", "--json"],
        )

        self.client.deals(category="games", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "deals", "--category", "games", "--limit", "5", "--json"],
        )

        self.client.music("thunder", kind="sfx", source="openverse", license_type="commercial", audio_source="freesound", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "music", "thunder", "--kind", "sfx", "--source", "openverse", "--license-type", "commercial", "--audio-source", "freesound", "--limit", "5", "--json"],
        )

        self.client.local(props="a.bin", all_drives=True, list_archive="a.zip", duplicates=True, scan="a.bin", check_scanners=True, git_status=".")
        self.assertEqual(
            self.calls[-1],
            [b, "local", "--props", "a.bin", "--all-drives", "--list-archive", "a.zip", "--duplicates", "--scan", "a.bin", "--check-scanners", "--git-status", ".", "--mode", "hybrid", "--limit", "25", "--json"],
        )

    def test_v030_prospects_legal_safety_watch_args(self) -> None:
        b = str(self.fake_bin)
        self.client.prospects(
            "devtools",
            mode="b2b",
            sources=["hn", "github"],
            ats_slugs=["stripe"],
            app_id="12345",
            country="us",
            limit=15,
        )
        self.assertEqual(
            self.calls[-1],
            [b, "prospects", "devtools", "--mode", "b2b", "--source", "hn,github", "--ats", "stripe", "--app-id", "12345", "--country", "us", "--limit", "15", "--json"],
        )

        self.client.legal("privacy", country="eu", kind="regulation", limit=10)
        self.assertEqual(
            self.calls[-1],
            [b, "legal", "privacy", "--country", "eu", "--kind", "regulation", "--limit", "10", "--json"],
        )

        self.client.legal(country="us", list_sources=True)
        self.assertEqual(
            self.calls[-1],
            [b, "legal", "--country", "us", "--list-sources", "--json"],
        )

        self.client.safety("honda civic", category="vehicle-recall", year=2022, limit=8)
        self.assertEqual(
            self.calls[-1],
            [b, "safety", "honda civic", "--category", "vehicle-recall", "--year", "2022", "--limit", "8", "--json"],
        )

        self.client.watch_status(state_file="watch.json")
        self.assertEqual(
            self.calls[-1],
            [b, "watch", "status", "--state-file", "watch.json", "--json"],
        )

        self.client.watch_price(
            "sku-1",
            price_cents=1999,
            currency="USD",
            stock="in_stock",
            url="https://example.com/p",
            state_file="watch.json",
        )
        self.assertEqual(
            self.calls[-1],
            [b, "watch", "price", "sku-1", "--price-cents", "1999", "--currency", "USD", "--stock", "in_stock", "--url", "https://example.com/p", "--state-file", "watch.json", "--json"],
        )

        self.client.watch_page(
            "changelog",
            url="https://example.com/changelog",
            state_file="watch.json",
        )
        self.assertEqual(
            self.calls[-1],
            [b, "watch", "page", "changelog", "--url", "https://example.com/changelog", "--state-file", "watch.json", "--json"],
        )

    def test_wave_e_nested_error_envelope(self) -> None:
        payload = {
            "error": {
                "code": "INVALID_FLAG",
                "message": "unknown flag: --limt",
                "retryable": False,
                "did_you_mean": ["--limit"],
                "retry_example": "bs communities rust --limit 5",
                "hint": "Did you mean '--limit'?",
            }
        }
        err = BeastSearchError.from_process_output(
            command=["bs", "communities", "rust", "--limt", "5"],
            returncode=2,
            stderr=json.dumps(payload),
        )
        self.assertEqual(err.code, "INVALID_FLAG")
        self.assertEqual(err.why, "unknown flag: --limt")
        self.assertFalse(err.retryable)
        self.assertEqual(err.did_you_mean, ("--limit",))
        self.assertEqual(err.retry_example, "bs communities rust --limit 5")
        self.assertEqual(err.hint, "Did you mean '--limit'?")
        self.assertIsInstance(err.error_envelope, ErrorEnvelope)
        self.assertEqual(err.error_envelope.code, "INVALID_FLAG")

    def test_b33_safety_default_category_omitted(self) -> None:
        b = str(self.fake_bin)
        self.client.safety("peanut butter", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "safety", "peanut butter", "--limit", "5", "--json"],
        )

    def test_b44_tier1_flags(self) -> None:
        b = str(self.fake_bin)
        self.client.hunter("example.com", site="example.com", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "hunter", "example.com", "--site", "example.com", "--limit", "5", "--json"],
        )

        self.client.jobs("rust", analyze=True, limit=10)
        self.assertEqual(
            self.calls[-1],
            [b, "jobs", "rust", "--analyze", "--limit", "10", "--json"],
        )

        self.client.academia_scholarships(
            "AI",
            host_country="DE",
            origin_country="IN",
            field="cs",
            limit=6,
        )
        self.assertEqual(
            self.calls[-1],
            [
                b,
                "academia",
                "scholarships",
                "AI",
                "--host-country",
                "DE",
                "--origin-country",
                "IN",
                "--field",
                "cs",
                "--limit",
                "6",
                "--json",
            ],
        )

    def test_b44_tier2_wrappers(self) -> None:
        b = str(self.fake_bin)
        self.client.media("mountains", kind="image", source="openverse", limit=4)
        self.assertEqual(
            self.calls[-1],
            [b, "media", "mountains", "--kind", "image", "--source", "openverse", "--limit", "4", "--json"],
        )
        self.client.news("rust", country="US", topic="technology", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "news", "rust", "--country", "US", "--topic", "technology", "--limit", "5", "--json"],
        )
        self.client.maps("coffee", limit=3)
        self.assertEqual(self.calls[-1], [b, "maps", "coffee", "--limit", "3", "--json"])
        self.client.intent("best laptops", limit=2)
        self.assertEqual(self.calls[-1], [b, "intent", "best laptops", "--limit", "2", "--json"])
        self.client.patents("battery", limit=4)
        self.assertEqual(self.calls[-1], [b, "patents", "battery", "--limit", "4", "--json"])
        self.client.books("dune", limit=4)
        self.assertEqual(self.calls[-1], [b, "books", "dune", "--limit", "4", "--json"])
        self.client.reddit("async", subreddit="rust", limit=5)
        self.assertEqual(
            self.calls[-1],
            [b, "reddit", "async", "--subreddit", "rust", "--limit", "5", "--json"],
        )
        self.client.x("rustlang", limit=5)
        self.assertEqual(self.calls[-1], [b, "x", "rustlang", "--limit", "5", "--json"])
        self.client.youtube("tokio tutorial", limit=5)
        self.assertEqual(self.calls[-1], [b, "youtube", "tokio tutorial", "--limit", "5", "--json"])
        self.client.insta("architecture", limit=5)
        self.assertEqual(self.calls[-1], [b, "insta", "architecture", "--limit", "5", "--json"])
        self.client.facebook("community", limit=5)
        self.assertEqual(self.calls[-1], [b, "facebook", "community", "--limit", "5", "--json"])
        self.client.doomscroll("tech", limit=7)
        self.assertEqual(self.calls[-1], [b, "doomscroll", "tech", "--limit", "7", "--json"])

    def test_windows_safe_spawn_injection_vectors(self) -> None:
        vectors = [
            "a & calc.exe",
            "a | whoami",
            "a ^ b %COMSPEC%",
            'a" & echo pwned & "',
            "$(whoami)",
            "`id`",
            "a; echo injected",
            "line1\nline2",
        ]
        for vector in vectors:
            self.client.search(vector, limit=1)
            self.assertEqual(
                self.calls[-1],
                [str(self.fake_bin), "search", vector, "--limit", "1", "--json"],
            )


if __name__ == "__main__":
    unittest.main()
