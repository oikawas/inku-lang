"""Single source for geometry-assertion thresholds.

These numeric limits are the acceptance thresholds of the leaf-sketch
geometry checks. The reference dump (``reference.py``) reads them; the check
script that shared them is gone. This module holds constants only; it makes no
rendering or acceptance decision on its own.
"""

from __future__ import annotations

# Maximum allowed gap between an arc pair's shared endpoints for "closed".
CLOSURE_LIMIT = 0.002
# Minimum interior angle (degrees) at a leaf tip before it reads as a cusp.
CUSP_LIMIT_DEGREES = 30.0
# Maximum relative error between requested and rendered arc sagitta (矢高).
SAGITTA_RELATIVE_LIMIT = 0.20
