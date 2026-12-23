"""Beast Search (``bs``) zero-dependency Python SDK."""

from .client import (
    DEFAULT_MAX_OUTPUT_BYTES,
    DEFAULT_TIMEOUT,
    VALID_LOCAL_AI_TIERS,
    BeastClient,
    resolve_binary,
)
from .errors import (
    BeastBinaryNotFoundError,
    BeastOutputLimitError,
    BeastSearchError,
    BeastTimeoutError,
    ErrorEnvelope,
)
from .hooks import BaseHook, CallbackHook, HookEvent, HookManager, SdkHook

__version__ = "0.3.0"

__all__ = [
    "BeastBinaryNotFoundError",
    "BeastClient",
    "BeastOutputLimitError",
    "BeastSearchError",
    "BeastTimeoutError",
    "BaseHook",
    "CallbackHook",
    "DEFAULT_MAX_OUTPUT_BYTES",
    "DEFAULT_TIMEOUT",
    "ErrorEnvelope",
    "HookEvent",
    "HookManager",
    "SdkHook",
    "VALID_LOCAL_AI_TIERS",
    "__version__",
    "resolve_binary",
]
