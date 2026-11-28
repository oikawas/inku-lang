"""The shared default for provider request deadlines."""

import os
from .saved_work import shipping_defaults

DEFAULT_REQUEST_TIMEOUT_SECONDS = int(shipping_defaults()["retry"]["catalog"]["attempt_timeout_ms"]) / 1000


def request_timeout_seconds() -> float:
    return float(os.getenv("INKU_LLM_REQUEST_TIMEOUT_SECONDS", str(DEFAULT_REQUEST_TIMEOUT_SECONDS)))
