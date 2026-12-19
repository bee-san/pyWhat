"""
The checksums that the matches of some regexes must pass, by the name that a
regex gives in its "Validator" in the regex files.
"""
from pywhat._pywhat import (
    VALIDATORS,
    base58check,
    cashaddr,
    facebook_access_token,
    luhn,
    ripple_base58check,
    tc_kimlik,
)

__all__ = [
    "VALIDATORS",
    "base58check",
    "cashaddr",
    "facebook_access_token",
    "luhn",
    "ripple_base58check",
    "tc_kimlik",
]
