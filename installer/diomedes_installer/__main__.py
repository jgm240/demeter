import os
import sys

# Allow both `python3 installer/diomedes_installer` and `python3 -m diomedes_installer`.
if __package__ in (None, ""):
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    from diomedes_installer.main import main
else:
    from .main import main

sys.exit(main())
