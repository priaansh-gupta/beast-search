"""Self-healing error types for the Beast Search Python SDK."""

from __future__ import annotations

from dataclasses import dataclass
import json
from typing import Any, Sequence


@dataclass(frozen=True)
class ErrorEnvelope:
    """Structured Wave E error envelope emitted by ``bs`` on failure.

    Mirrors ``{"error":{"code","message","retryable","did_you_mean"?,"retry_example"?,"hint"}}``.
    """

    code: str
    message: str
    retryable: bool
    hint: str
    did_you_mean: tuple[str, ...] | None = None
    retry_example: str | None = None

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> ErrorEnvelope | None:
        """Build an ``ErrorEnvelope`` from either the nested Wave E shape or legacy flat shape."""
        nested = data.get("error")
        if isinstance(nested, dict) and "code" in nested and "message" in nested:
            raw_dym = nested.get("did_you_mean")
            dym = tuple(str(x) for x in raw_dym) if isinstance(raw_dym, list) and raw_dym else None
            return cls(
                code=str(nested["code"]),
                message=str(nested["message"]),
                retryable=bool(nested.get("retryable", False)),
                hint=str(nested.get("hint", "")),
                did_you_mean=dym,
                retry_example=_opt_str(nested.get("retry_example")),
            )
        if isinstance(nested, str):
            return cls(
                code=str(data.get("code") or nested),
                message=str(data.get("message") or data.get("why") or nested),
                retryable=bool(data.get("retryable", False)),
                hint=str(data.get("hint") or data.get("suggestion") or ""),
                retry_example=_opt_str(data.get("retry_example") or data.get("example")),
            )
        return None


def _extract_error_envelope(text: str) -> dict[str, Any] | None:
    """Best-effort extraction of a JSON error envelope from CLI output."""
    stripped = text.strip()
    if not stripped:
        return None

    # First try parsing the entire stream as JSON.
    try:
        parsed = json.loads(stripped)
        if isinstance(parsed, dict) and "error" in parsed:
            return parsed
    except json.JSONDecodeError:
        pass

    # Fallback: scan for the last JSON object literal containing "error".
    start = stripped.rfind("{")
    end = stripped.rfind("}")
    if start != -1 and end > start:
        candidate = stripped[start : end + 1]
        try:
            parsed = json.loads(candidate)
            if isinstance(parsed, dict) and "error" in parsed:
                return parsed
        except json.JSONDecodeError:
            return None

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
        self.error_envelope = error_envelope
        self.exit_code = exit_code
        self.stdout = stdout
        self.stderr = stderr
        self.command = tuple(command)
        self.raw_payload = raw_payload
        super().__init__(self.__str__())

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
                    error_envelope=parsed_env,
                    exit_code=returncode,
                    stdout=stdout,
                    stderr=stderr,
                    command=command,
                    raw_payload=envelope,
                )
            return cls(
                error=str(envelope.get("error", f"bs exited with code {returncode}")),
                why=_opt_str(envelope.get("why")),
                suggestion=_opt_str(envelope.get("suggestion")),
                example=_opt_str(envelope.get("example")),
                code=parsed_env.code if parsed_env else None,
                retryable=parsed_env.retryable if parsed_env else None,
                did_you_mean=parsed_env.did_you_mean if parsed_env else None,
                retry_example=parsed_env.retry_example if parsed_env else None,
                hint=(parsed_env.hint or None) if parsed_env else None,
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
