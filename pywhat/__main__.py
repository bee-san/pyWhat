"""python -m pywhat: the pywhat command."""
import sys

from pywhat._pywhat import main

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:] or ["--help"], prog_name="python -m pywhat"))
