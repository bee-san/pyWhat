"""
Processing of matches after a regex has found them: a processor can change a
match (its description, its link, its rarity, ...) or filter it out, which a
regex can't do. Subclass Processor to write one (see the README).
"""
from pywhat._pywhat import (
    BitcoinAddressProcessor,
    GoogleAPIKeyVerifier,
    OpenStreetMapProcessor,
    Processor,
    UnixTimestampProcessor,
    ValidatorProcessor,
    default_processors,
    verifiers,
)

__all__ = [
    "BitcoinAddressProcessor",
    "GoogleAPIKeyVerifier",
    "OpenStreetMapProcessor",
    "Processor",
    "UnixTimestampProcessor",
    "ValidatorProcessor",
    "default_processors",
    "verifiers",
]
