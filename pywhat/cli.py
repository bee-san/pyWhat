"""
The pywhat and what commands.

They run the CLI of the Rust crate (pywhat._pywhat.cli_main), which has the
options, the output and the exit codes of the click CLI in pywhat.what, and is
faster; its interactive mode too (--interactive). The click CLI runs every
command when the extension module isn't built or the environment variable
PYWHAT_PYTHON_CLI is set (to anything but 0).
"""

import os
import signal
import sys
from typing import List, Optional


def _run_rust(argv: List[str]) -> Optional[int]:
    """The exit code of the Rust CLI, or None where the click CLI runs argv."""
    if os.environ.get("PYWHAT_PYTHON_CLI", "") not in ("", "0"):
        return None
    try:
        from pywhat._pywhat import cli_main
    except ImportError:
        return None
    # Ctrl-C stops the search at once, as it would stop the Rust binary: Python
    # would only raise KeyboardInterrupt once the search is over. Interactive
    # mode handles Ctrl-C itself, to cancel a command.
    sigint = signal.signal(signal.SIGINT, signal.SIG_DFL)
    try:
        return cli_main(argv)
    finally:
        signal.signal(signal.SIGINT, sigint)


def main(args: Optional[List[str]] = None, prog_name: Optional[str] = None) -> None:
    """
    Runs the command with args (sys.argv[1:] by default) and exits. prog_name is
    the name in the help, the file name of sys.argv[0] by default.
    """
    if args is None:
        args = sys.argv[1:]
    code = _run_rust([prog_name or sys.argv[0], *args])
    if code is not None:
        sys.exit(code)

    from pywhat import what

    what.main(args=args, prog_name=prog_name)
