import os
import sys

# Allow both `python3 updater/demeter_updater` and `python3 -m demeter_updater`.
if __package__ in (None, ""):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from demeter_updater.cli import main
else:
    from .cli import main

sys.exit(main())
