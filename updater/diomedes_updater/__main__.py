import os
import sys

# Allow both `python3 updater/diomedes_updater` and `python3 -m diomedes_updater`.
if __package__ in (None, ""):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from diomedes_updater.cli import main
else:
    from .cli import main

sys.exit(main())
