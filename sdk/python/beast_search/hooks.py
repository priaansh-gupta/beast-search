"""Lifecycle hook types for the Beast Search Python SDK."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Callable, Protocol, Sequence, runtime_checkable


@dataclass(frozen=True)
class HookEvent:
    """Immutable payload passed to ``before_call``, ``after_call``, and ``on_error`` hooks."""

    command: str
    args: tuple[str, ...]
    duration_ms: float | None = None
    exit_code: int | None = None
    stdout: str | None = None
    stderr: str | None = None
    error: BaseException | None = None
    metadata: dict[str, Any] = field(default_factory=dict)


@runtime_checkable
class SdkHook(Protocol):
    """Protocol implemented by lifecycle hooks registered on ``BeastClient``."""

    def before_call(self, event: HookEvent) -> None: ...

    def after_call(self, event: HookEvent) -> None: ...

    def on_error(self, event: HookEvent) -> None: ...


class BaseHook:
    """Convenience base class with no-op lifecycle hook handlers."""

    def before_call(self, event: HookEvent) -> None:
        return None

    def after_call(self, event: HookEvent) -> None:
        return None

    def on_error(self, event: HookEvent) -> None:
        return None


class CallbackHook(BaseHook):
    """Lifecycle hook backed by optional Python callables."""

    def __init__(
        self,
        *,
        before_call: Callable[[HookEvent], None] | None = None,
        after_call: Callable[[HookEvent], None] | None = None,
        on_error: Callable[[HookEvent], None] | None = None,
    ) -> None:
        self._before_call = before_call
        self._after_call = after_call
        self._on_error = on_error

    def before_call(self, event: HookEvent) -> None:
        if self._before_call is not None:
            self._before_call(event)

    def after_call(self, event: HookEvent) -> None:
        if self._after_call is not None:
            self._after_call(event)

    def on_error(self, event: HookEvent) -> None:
        if self._on_error is not None:
            self._on_error(event)


class HookManager:
    """Ordered registry dispatching lifecycle events to registered hooks."""

    def __init__(self, hooks: Sequence[SdkHook] | None = None) -> None:
        self._hooks: list[SdkHook] = list(hooks) if hooks else []

    def add(self, hook: SdkHook) -> None:
        self._hooks.append(hook)

    @property
    def hooks(self) -> tuple[SdkHook, ...]:
        return tuple(self._hooks)

    def emit_before(self, event: HookEvent) -> None:
        for hook in self._hooks:
            hook.before_call(event)

    def emit_after(self, event: HookEvent) -> None:
        for hook in self._hooks:
            hook.after_call(event)

    def emit_error(self, event: HookEvent) -> None:
        for hook in self._hooks:
            hook.on_error(event)
