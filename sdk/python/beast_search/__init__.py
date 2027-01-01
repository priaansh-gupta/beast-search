"""Beast Search (``bs``) zero-dependency Python SDK."""

from .client import (
    DEFAULT_MAX_OUTPUT_BYTES,
    DEFAULT_TIMEOUT,
    BeastClient,
    RuntimeAssetsStatus,
    resolve_binary,
)
from .errors import (
    NON_RETRYABLE_ERROR_CODES,
    RETRYABLE_ERROR_CODES,
    BeastBinaryNotFoundError,
    BeastOutputLimitError,
    BeastSearchError,
    BeastTimeoutError,
    ErrorEnvelope,
    is_retryable_error_code,
)
from .hooks import BaseHook, CallbackHook, HookEvent, HookManager, SdkHook

__version__ = "0.5.4"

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
    "NON_RETRYABLE_ERROR_CODES",
    "RETRYABLE_ERROR_CODES",
    "RuntimeAssetsStatus",
    "SdkHook",
    "__version__",
    "is_retryable_error_code",
    "resolve_binary",
]
