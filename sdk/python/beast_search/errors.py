"""Self-healing error types for the Beast Search Python SDK."""

from __future__ import annotations

from dataclasses import dataclass
import json
from typing import Any, Sequence


RETRYABLE_ERROR_CODES: frozenset[str] = frozenset(
    {
        "RATE_LIMITED",
        "UPSTREAM_TIMEOUT",
        "NETWORK_ERROR",
        "BATCH_TIMEOUT",
    }
)

NON_RETRYABLE_ERROR_CODES: frozenset[str] = frozenset(
    {
        "INVALID_FLAG",
        "INVALID_QUERY",
        "INVALID_ARGS",
        "MISSING_VALUE",
        "INVALID_VALUE",
        "FLAG_CONFLICT",
        "MISSING_REQUIRED_ARG",
        "UNKNOWN_ACTION",
        "ACTION_DENIED_BY_POLICY",
        "LOCAL_ROOT_DENIED",
        "SENSITIVE_PATH_DENIED",
        "SSRF_BLOCKED",
        "NOT_FOUND",
        "BLOCKED_CAPTCHA",
        "AUTH_QUOTA_EXHAUSTED",
        "KEYRING_UNAVAILABLE",
        "UPSTREAM_SCHEMA_DRIFT",
        "SNAPSHOT_STALE",
        "INTERNAL_ERROR",
    }
)


def is_retryable_error_code(code: str | None) -> bool:
    """Classify canonical v0.5.0 error codes as retryable vs non-retryable.

    Unknown codes default to ``False`` to prevent unbounded retry loops.
    """
    if not code:
        return False
    return code.strip().upper() in RETRYABLE_ERROR_CODES


def _opt_dym(value: Any) -> tuple[str, ...] | None:
    if isinstance(value, (list, tuple)) and value:
        cleaned = tuple(str(x) for x in value if str(x).strip())
        return cleaned or None
    return None


def _opt_dict(value: Any) -> dict[str, Any] | None:
    if isinstance(value, dict):
        return value
    return None


@dataclass(frozen=True)
class ErrorEnvelope:
    """Structured v0.5.0 canonical error envelope emitted by ``bs`` on failure.

    Mirrors ``schema/error_envelope_v050.json``:
    ``{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint","expected_schema"?,"field"?},"exit_code"?}``.
    Also accepts legacy flat ``{"error","why","suggestion","example","did_you_mean"?}`` as a read-only fallback.
    """

    code: str
    message: str
    retryable: bool
    hint: str
    did_you_mean: tuple[str, ...] | None = None
    retry_example: str | None = None
    expected_schema: dict[str, Any] | None = None
    field: str | None = None

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ErrorEnvelope | None:
        """Build an ``ErrorEnvelope`` from either the nested v0.5.0 shape or legacy flat shape."""
        nested = data.get("error")
        if isinstance(nested, dict) and "code" in nested and "message" in nested:
            code = str(nested["code"])
            retryable = (
                bool(nested["retryable"])
                if "retryable" in nested
                else is_retryable_error_code(code)
            )
            return cls(
                code=code,
                message=str(nested["message"]),
                retryable=retryable,
                hint=str(nested.get("hint", "")),
                did_you_mean=_opt_dym(nested.get("did_you_mean")),
                retry_example=_opt_str(nested.get("retry_example")),
                expected_schema=_opt_dict(nested.get("expected_schema")),
                field=_opt_str(nested.get("field")),
            )
        if isinstance(nested, str):
            code = str(data.get("code") or nested)
            retryable = (
                bool(data["retryable"])
                if "retryable" in data
                else is_retryable_error_code(code)
            )
            return cls(
                code=code,
                message=str(data.get("message") or data.get("why") or nested),
                retryable=retryable,
                hint=str(data.get("hint") or data.get("suggestion") or ""),
                did_you_mean=_opt_dym(data.get("did_you_mean")),
                retry_example=_opt_str(data.get("retry_example") or data.get("example")),
                expected_schema=_opt_dict(data.get("expected_schema")),
                field=_opt_str(data.get("field")),
            )
        return None


def _extract_error_envelope(text: str) -> dict[str, Any] | None:
    """Best-effort extraction of a JSON error envelope from CLI output.

    Supports both full-stream JSON and trailing/embedded JSON objects
    (including nested ``{"error": {"code": ..., "expected_schema": {...}}}``)
    preceded or followed by non-JSON log text.
    """
    stripped = text.strip()
    if not stripped:
        return None

    # Fast path: entire stream is a JSON object containing "error".
    try:
        parsed = json.loads(stripped)
        if isinstance(parsed, dict) and "error" in parsed:
            return parsed
    except json.JSONDecodeError:
        pass

    # Fallback: scan candidate '{' positions from right to left using raw_decode
    # so nested objects (e.g. error.expected_schema) never truncate the outer envelope.
    decoder = json.JSONDecoder()
    pos = len(stripped)
    attempts = 0
    max_attempts = 256
    while pos > 0 and attempts < max_attempts:
        start = stripped.rfind("{", 0, pos)
        if start == -1:
            break
        attempts += 1
        try:
            parsed, _ = decoder.raw_decode(stripped, start)
        except json.JSONDecodeError:
            pos = start
            continue
        if isinstance(parsed, dict) and "error" in parsed:
            return parsed
        pos = start

    return None


def _opt_str(value: Any) -> str | None:
    if value is None:
        return None
    text = str(value).strip()
    return text or None


class BeastSearchError(Exception):
    """Structured error raised when a `bs` CLI invocation fails.

    Parses Beast Search's self-healing JSON error envelope
    (``error``, ``why``, ``suggestion``, ``example``) when available,
    and falls back safely to plain-text stderr/stdout otherwise.
    """

    def __init__(
        self,
        error: str,
        *,
        why: str | None = None,
        suggestion: str | None = None,
        example: str | None = None,
        code: str | None = None,
        retryable: bool | None = None,
        did_you_mean: tuple[str, ...] | None = None,
        retry_example: str | None = None,
        hint: str | None = None,
        expected_schema: dict[str, Any] | None = None,
        field: str | None = None,
        error_envelope: ErrorEnvelope | None = None,
        exit_code: int | None = None,
        stdout: str = "",
        stderr: str = "",
        command: Sequence[str] = (),
        raw_payload: dict[str, Any] | None = None,
    ) -> None:
        self.error = error
        self.why = why
        self.suggestion = suggestion
        self.example = example
        self.code = code
        self.retryable = retryable
        self.did_you_mean = did_you_mean
        self.retry_example = retry_example
        self.hint = hint
        self.expected_schema = expected_schema
        self.field = field
        self.error_envelope = error_envelope
        self.exit_code = exit_code
        self.stdout = stdout
        self.stderr = stderr
        self.command = tuple(command)
        self.raw_payload = raw_payload
        super().__init__(self.__str__())

    def is_retryable(self) -> bool:
        """Return whether retrying the same call may succeed."""
        if self.retryable is not None:
            return bool(self.retryable)
        return is_retryable_error_code(self.code)

    def __str__(self) -> str:
        lines = [f"error: {self.error}"]
        if self.why:
            lines.append(f"why: {self.why}")
        if self.suggestion:
            lines.append(f"suggestion: {self.suggestion}")
        if self.example:
            lines.append(f"example: {self.example}")
        return "\n".join(lines)

    @classmethod
    def from_process_output(
        cls,
        *,
        command: Sequence[str],
        returncode: int,
        stdout: str = "",
        stderr: str = "",
    ) -> BeastSearchError:
        """Build a ``BeastSearchError`` from subprocess exit state and streams."""
        envelope = _extract_error_envelope(stderr) or _extract_error_envelope(stdout)
        if envelope is not None:
            parsed_env = ErrorEnvelope.from_dict(envelope)
            if isinstance(envelope.get("error"), dict) and parsed_env is not None:
                return cls(
                    error=parsed_env.code,
                    why=parsed_env.message,
                    suggestion=parsed_env.hint or None,
                    example=parsed_env.retry_example,
                    code=parsed_env.code,
                    retryable=parsed_env.retryable,
                    did_you_mean=parsed_env.did_you_mean,
                    retry_example=parsed_env.retry_example,
                    hint=parsed_env.hint or None,
                    expected_schema=parsed_env.expected_schema,
                    field=parsed_env.field,
                    error_envelope=parsed_env,
                    exit_code=returncode,
                    stdout=stdout,
                    stderr=stderr,
                    command=command,
                    raw_payload=envelope,
                )
            raw_suggestion = _opt_str(envelope.get("suggestion"))
            raw_hint = _opt_str(envelope.get("hint"))
            effective_hint = raw_hint if raw_hint is not None else (
                (parsed_env.hint or None) if parsed_env else None
            )
            effective_suggestion = (
                raw_suggestion if raw_suggestion is not None else effective_hint
            )
            return cls(
                error=str(envelope.get("error", f"bs exited with code {returncode}")),
                why=_opt_str(envelope.get("why")),
                suggestion=effective_suggestion,
                example=_opt_str(envelope.get("example"))
                or (parsed_env.retry_example if parsed_env else None),
                code=parsed_env.code if parsed_env else None,
                retryable=parsed_env.retryable if parsed_env else None,
                did_you_mean=parsed_env.did_you_mean if parsed_env else None,
                retry_example=parsed_env.retry_example if parsed_env else None,
                hint=effective_hint,
                expected_schema=parsed_env.expected_schema if parsed_env else None,
                field=parsed_env.field if parsed_env else None,
                error_envelope=parsed_env,
                exit_code=returncode,
                stdout=stdout,
                stderr=stderr,
                command=command,
                raw_payload=envelope,
            )

        fallback = stderr.strip() or stdout.strip() or f"bs exited with code {returncode}"
        return cls(
            error=fallback,
            retryable=False,
            exit_code=returncode,
            stdout=stdout,
            stderr=stderr,
            command=command,
        )


class BeastBinaryNotFoundError(BeastSearchError):
    """Raised when the ``bs`` / ``bs.exe`` CLI binary cannot be resolved."""


class BeastTimeoutError(BeastSearchError):
    """Raised when a ``bs`` CLI invocation exceeds the configured timeout."""


class BeastOutputLimitError(BeastSearchError):
    """Raised when a ``bs`` CLI invocation exceeds ``max_output_bytes``."""
