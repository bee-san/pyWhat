"""The Rust crate's regex engine (py/src/lib.rs)."""
from typing import List, Optional, Tuple, Union

class MatchError(RuntimeError):
    """fancy-regex gave up on a search: it backtracked more than 100,000,000 times."""

class Text:
    """A text, encoded once for finditer()."""

    def __init__(self, text: str) -> None: ...

def finditer(pattern: str, text: Union[str, Text]) -> List[Tuple[int, int]]:
    """
    The (start, end) character offsets of every match of pattern in text, in
    order, like re.finditer(pattern, text, re.MULTILINE).
    """

def cli_main(argv: List[str]) -> Optional[int]:
    """
    Runs the pywhat crate's what command with argv (the program name, then the
    arguments) and returns its exit code, or None where argv asks for
    --interactive with valid options, having printed nothing.
    """
