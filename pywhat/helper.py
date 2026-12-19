"""The regexes, their tags, and the keys to sort matches by."""
import json
from pathlib import Path
from typing import Any, Callable

from pywhat._pywhat import (
    AvailableTags,
    CaseInsensitiveSet,
    InvalidTag,
    Keys,
    load_regexes,
)

# The key of a match that says whether it is a fragment of a longer word or match
FRAGMENT = "Fragment"

# The key that sorts the most likely matches first: (whether the match is a fragment
# whose rarity is under 1, minus its rarity)
likelihood = Keys.LIKELY


def str_to_key(s: str) -> Callable[[dict], Any]:
    """The key called s ("name", "rarity", "matched", "likely" or "none")."""
    try:
        return getattr(Keys, s.upper())
    except AttributeError:
        raise ValueError(s)


def read_json(path: str) -> Any:
    """The JSON file at path in pywhat/Data, such as "file_signatures.json"."""
    with open(Path(__file__).resolve().parent / "Data" / path, "rb") as file:
        return json.loads(file.read())


__all__ = [
    "AvailableTags",
    "CaseInsensitiveSet",
    "FRAGMENT",
    "InvalidTag",
    "Keys",
    "likelihood",
    "load_regexes",
    "read_json",
    "str_to_key",
]
