"""Session settings of the Python suite."""

from __future__ import annotations

import atexit
import gc

# msgspec 0.21.1 can read a freed type node when the collector clears a
# recursive Struct class at interpreter shutdown, and the process then dies
# after every test has passed. Frozen objects are left out of that last pass.
atexit.register(gc.freeze)
