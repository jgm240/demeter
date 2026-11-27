import os
import sys

# Allow both `python3 installer/demeter_installer` and `python3 -m demeter_installer`.
if __package__ in (None, ""):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from demeter_installer.main import main
else:
    from .main import main

sys.exit(main())
