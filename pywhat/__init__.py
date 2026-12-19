"""
pyWhat: identify anything, such as email addresses, IP addresses, API keys,
cryptocurrency wallets and CTF flags.

The identification is the pywhat crate's (Rust), in the extension module
pywhat._pywhat, which this package's modules re-export.
"""
from pywhat._pywhat import __version__  # noqa: F401 (the version of the crate)
from pywhat._pywhat import tags
from pywhat.filter import Distribution, Filter
from pywhat.helper import Keys
from pywhat.identifier import Identifier, Progress
from pywhat.processors import Processor

pywhat_tags = tags  # left for backward compatibility purposes

__all__ = [
    "Identifier",
    "Distribution",
    "tags",
    "pywhat_tags",
    "Keys",
    "Filter",
    "Processor",
    "Progress",
]


def __dir__():
    return __all__ + ["__version__"]
