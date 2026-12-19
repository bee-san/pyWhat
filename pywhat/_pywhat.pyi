"""
pyWhat's Python API, on the pywhat crate (py/src/). The modules of the package
re-export it: pywhat, pywhat.identifier, pywhat.filter, pywhat.helper,
pywhat.processors, pywhat.ranking, pywhat.printer and pywhat.validators.
"""
from typing import (
    Any,
    Callable,
    Collection,
    Dict,
    FrozenSet,
    Iterable,
    Iterator,
    List,
    Mapping,
    NamedTuple,
    Optional,
    Set,
    Tuple,
    Union,
)

__version__: str
tags: Set[str]
VALIDATORS: Dict[str, Callable[[str], bool]]

class InvalidTag(Exception):
    """A filter contains tags or names that no regex has."""

class CaseInsensitiveSet:
    """A set of strings that compares case-insensitively."""

    def __init__(self, iterable: Optional[Iterable[str]] = None) -> None: ...
    def __contains__(self, value: object) -> bool: ...
    def __iter__(self) -> Iterator[str]: ...
    def __len__(self) -> int: ...
    def issubset(self, other: Iterable[str]) -> bool: ...
    def isdisjoint(self, other: Iterable[str]) -> bool: ...
    def __or__(self, other: Iterable[str]) -> "CaseInsensitiveSet": ...
    def __and__(self, other: Iterable[str]) -> "CaseInsensitiveSet": ...

class Filter(Mapping[str, Any]):
    """
    Which regexes to use: {"Tags": [...], "ExcludeTags": [...], "MinRarity": 0.1,
    "MaxRarity": 1}. Tags and ExcludeTags take tags and the names of regexes,
    case-insensitively. Raises InvalidTag for a tag or name that no regex has.
    """

    def __init__(self, filters_dict: Optional[Mapping[str, Any]] = None) -> None: ...
    def get_filter(self) -> Dict[str, Any]: ...
    def __and__(self, other: "Filter") -> "Filter": ...
    def __or__(self, other: "Filter") -> "Filter": ...
    def __getitem__(self, key: str) -> Any: ...
    def __iter__(self) -> Iterator[str]: ...
    def __len__(self) -> int: ...
    def __contains__(self, regex: object) -> bool: ...
    def keys(self) -> Any: ...
    def values(self) -> Any: ...
    def items(self) -> Any: ...
    def get(self, key: str, default: Any = None) -> Any: ...
    def setdefault(self, key: str, default: Any = None) -> Any: ...

class Distribution(Filter):
    """A filter with the regexes in it."""

    def __init__(self, filter: Optional[Mapping[str, Any]] = None) -> None: ...
    def get_regexes(self) -> List[dict]: ...

class Keys:
    """The keys to sort matches by."""

    NAME: Callable[[dict], Any]
    RARITY: Callable[[dict], Any]
    MATCHED: Callable[[dict], Any]
    LIKELY: Callable[[dict], Tuple[bool, float]]
    NONE: "Keys"

class Progress(NamedTuple):
    """How far a search is."""

    location: str
    files_done: int
    files: int
    regexes_done: int
    regexes: int
    regex: Optional[str]

class Processor:
    """
    Processes the matches of the regexes named in names, one match at a time:
    process() returns the match, possibly changed, or None to filter it out.
    """

    names: Collection[str]

    def __init__(self, *args: Any, **kwargs: Any) -> None: ...
    def process(self, match: dict) -> Optional[dict]: ...

class UnixTimestampProcessor(Processor): ...
class BitcoinAddressProcessor(Processor): ...
class ValidatorProcessor(Processor): ...

class OpenStreetMapProcessor(Processor):
    url: str

    @staticmethod
    def query(coordinates: str) -> str: ...

class GoogleAPIKeyVerifier(Processor):
    url: str
    valid_key_reasons: FrozenSet[str]
    timeout: float
    results: Dict[str, str]

    def __init__(self, timeout: float = 10) -> None: ...
    def verify(self, key: str) -> str: ...
    def describe_error(self, code: int, body: bytes) -> str: ...

def default_processors() -> List[Processor]: ...
def verifiers() -> List[Processor]: ...

# What iter_identify() yields: (kind, location, value)
Found = Tuple[str, str, dict]

class IterIdentify(Iterator[Found]):
    def __iter__(self) -> "IterIdentify": ...
    def __next__(self) -> Found: ...

class Identifier:
    distribution: Filter
    boundaryless: Filter
    processors: List[Processor]

    def __init__(
        self,
        *,
        dist: Optional[Filter] = None,
        key: Any = None,
        reverse: bool = False,
        boundaryless: Optional[Filter] = None,
        processors: Optional[Iterable[Processor]] = None,
    ) -> None: ...
    def identify(
        self,
        text: str,
        *,
        only_text: bool = True,
        dist: Optional[Filter] = None,
        key: Any = None,
        reverse: Optional[bool] = None,
        boundaryless: Optional[Filter] = None,
        include_filenames: bool = False,
        processors: Optional[Iterable[Processor]] = None,
        progress: Optional[Callable[[Progress], Any]] = None,
    ) -> dict: ...
    def identify_inputs(
        self,
        inputs: Iterable[str],
        *,
        only_text: bool = True,
        dist: Optional[Filter] = None,
        key: Any = None,
        reverse: Optional[bool] = None,
        boundaryless: Optional[Filter] = None,
        include_filenames: bool = False,
        processors: Optional[Iterable[Processor]] = None,
        progress: Optional[Callable[[Progress], Any]] = None,
    ) -> dict: ...
    def iter_identify(
        self,
        text: Union[str, Iterable[str]],
        *,
        only_text: bool = True,
        dist: Optional[Filter] = None,
        boundaryless: Optional[Filter] = None,
        include_filenames: bool = False,
        processors: Optional[Iterable[Processor]] = None,
        progress: Optional[Callable[[Progress], Any]] = None,
    ) -> IterIdentify: ...

class AvailableTags:
    tags: Set[str]

    def get_tags(self) -> Set[str]: ...

def load_regexes() -> List[dict]: ...
def top_matches(
    identified: dict,
    top: Union[int, str],
    *,
    start: int = 0,
    key: Any = None,
    reverse: bool = False,
) -> dict: ...
def get_link(match: dict) -> Optional[str]: ...
def luhn(number: str) -> bool: ...
def base58check(address: str) -> bool: ...
def ripple_base58check(address: str) -> bool: ...
def cashaddr(address: str) -> bool: ...
def tc_kimlik(number: str) -> bool: ...
def facebook_access_token(token: str) -> bool: ...
def cli_main(argv: List[str]) -> int: ...
def main(args: Optional[List[str]] = None, prog_name: Optional[str] = None) -> int: ...
