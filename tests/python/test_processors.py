"""Processors: pyWhat's own, called from Python, and processors written in Python."""
import pytest

from pywhat import Distribution, Filter, Identifier, Processor
from pywhat.helper import load_regexes
from pywhat.processors import (
    BitcoinAddressProcessor,
    GoogleAPIKeyVerifier,
    OpenStreetMapProcessor,
    UnixTimestampProcessor,
    ValidatorProcessor,
    default_processors,
    verifiers,
)

ALL = Distribution(Filter({"MinRarity": 0}))
BAD_BITCOIN = "3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F"
GOOGLE_KEY = "AIzaSy" + "C9Lr8YHz7uQ5HO_yeEhCZz5i9wY9d0x00"


def match_of(name, matched):
    pattern = next(r for r in load_regexes() if r["Name"] == name)
    return {"Matched": matched, "Regex Pattern": pattern}


def found(identified):
    return (
        [
            (m["Matched"], m["Regex Pattern"]["Name"])
            for m in identified["Regexes"]["text"]
        ]
        if identified["Regexes"]
        else []
    )


def test_default_processors():
    processors = default_processors()
    assert [type(p) for p in processors] == [
        UnixTimestampProcessor,
        BitcoinAddressProcessor,
        ValidatorProcessor,
    ]
    assert all(isinstance(p, Processor) for p in processors)
    assert default_processors()[0] is not processors[0]
    assert [type(p) for p in verifiers()] == [GoogleAPIKeyVerifier]


def test_processing_can_be_turned_off():
    assert Identifier().identify(BAD_BITCOIN)["Regexes"] is None
    assert found(Identifier(processors=[]).identify(BAD_BITCOIN)) == [
        (BAD_BITCOIN, "Bitcoin (₿) Wallet Address")
    ]
    assert found(Identifier().identify(BAD_BITCOIN, processors=[]))


def test_unix_timestamp():
    out = Identifier(dist=ALL).identify("1637093119")
    descriptions = [m["Regex Pattern"]["Description"] for m in out["Regexes"]["text"]]
    assert any(
        d.endswith("Date: November 16, 2021 8:05:19 PM UTC") for d in descriptions
    )
    match = match_of("Unix Timestamp", "1637093119")
    match["Regex Pattern"]["Description"] = None
    processed = UnixTimestampProcessor().process(match)
    assert processed is match
    assert (
        match["Regex Pattern"]["Description"]
        == "Date: November 16, 2021 8:05:19 PM UTC"
    )
    assert "Unix Timestamp" in UnixTimestampProcessor.names


def test_bitcoin_and_validators():
    p = BitcoinAddressProcessor()
    assert p.process(match_of("Bitcoin (₿) Wallet Address", BAD_BITCOIN)) is None
    good = match_of("Bitcoin (₿) Wallet Address", "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY")
    assert p.process(good) is good
    v = ValidatorProcessor()
    card = next(r["Name"] for r in load_regexes() if r.get("Validator") == "luhn")
    assert card in v.names
    assert v.process(match_of(card, "4111111111111111")) is not None
    assert v.process(match_of(card, "4111111111111112")) is None


def test_openstreetmap():
    out = Identifier(processors=[OpenStreetMapProcessor()]).identify(
        "52.6169586, -1.9779857"
    )
    pattern = out["Regexes"]["text"][0]["Regex Pattern"]
    assert pattern["URL"] == OpenStreetMapProcessor.url
    assert pattern["Link"] == OpenStreetMapProcessor.url + "52.6169586,-1.9779857"
    assert (
        OpenStreetMapProcessor.query("@13.923404,101.3395163,17z")
        == "13.923404,101.3395163"
    )
    match = match_of("Latitude & Longitude Coordinates", "52.6169586, -1.9779857")
    OpenStreetMapProcessor().process(match)
    assert match["Regex Pattern"]["Link"].endswith("52.6169586,-1.9779857")


class URLProcessor(Processor):
    names = ["Uniform Resource Locator (URL)"]

    def __init__(self, site):
        self.site = site
        self.seen = []

    def process(self, match):
        self.seen.append(match["Matched"])
        if self.site in match["Matched"]:
            return None
        return match


def test_python_processor_filters_out():
    processor = URLProcessor("trashurl.it")
    identifier = Identifier(processors=[*default_processors(), processor])
    assert identifier.identify("https://trashurl.it/page")["Regexes"] is None
    assert found(identifier.identify("https://github.com/bee-san"))
    # It keeps its state, and is only called for its regexes
    assert processor.seen == ["https://trashurl.it/page", "https://github.com/bee-san"]
    assert Identifier(processors=[processor]).identify("thm{x}")["Regexes"]
    assert len(processor.seen) == 2


def test_python_processor_changes_the_match():
    class Changer(Processor):
        names = ["TryHackMe Flag Format", "Email Address"]

        def process(self, match):
            pattern = match["Regex Pattern"]
            pattern["Description"] = "changed"
            pattern["Tags"] = pattern["Tags"] + ["Extra"]
            match["Extra key"] = len(match["Matched"])
            return match

    out = Identifier(processors=[Changer()]).identify("thm{x}")
    (match,) = out["Regexes"]["text"]
    assert match["Regex Pattern"]["Description"] == "changed"
    assert match["Regex Pattern"]["Tags"] == ["CTF Flag", "Extra"]
    assert match["Extra key"] == 6
    assert match["Fragment"] is False


def test_lowered_rarity_drops_the_match():
    class Lower(Processor):
        names = ["TryHackMe Flag Format"]

        def process(self, match):
            match["Regex Pattern"]["Rarity"] = 0.05
            return match

    assert Identifier(processors=[Lower()]).identify("thm{x}")["Regexes"] is None
    out = Identifier(dist=ALL, processors=[Lower()]).identify("thm{x}")
    assert out["Regexes"]["text"][0]["Regex Pattern"]["Rarity"] == 0.05


def test_processors_run_in_order():
    calls = []

    class Recorder(Processor):
        names = ["Unix Timestamp"]

        def __init__(self, label):
            self.label = label

        def process(self, match):
            calls.append((self.label, match["Regex Pattern"]["Description"]))
            match["Regex Pattern"]["Description"] = self.label
            return match

    identifier = Identifier(
        dist=Distribution(Filter({"Tags": ["UNIX Timestamp"], "MinRarity": 0})),
        processors=[Recorder("first"), UnixTimestampProcessor(), Recorder("second")],
    )
    out = identifier.identify("1637093119")
    unix = [
        m
        for m in out["Regexes"]["text"]
        if m["Regex Pattern"]["Name"] == "Unix Timestamp"
    ]
    assert calls[0][0] == "first"
    assert calls[1] == ("second", "first. Date: November 16, 2021 8:05:19 PM UTC")
    assert unix[0]["Regex Pattern"]["Description"] == "second"


def test_subclass_of_a_processor():
    class Dated(UnixTimestampProcessor):
        def process(self, match):
            match = super().process(match)
            match["Regex Pattern"]["Description"] += "!"
            return match

    out = Identifier(dist=ALL, processors=[Dated()]).identify("1637093119")
    descriptions = [
        m["Regex Pattern"]["Description"]
        for m in out["Regexes"]["text"]
        if m["Regex Pattern"]["Name"] == "Unix Timestamp"
    ]
    assert len(descriptions) == 1
    assert descriptions[0].endswith(". Date: November 16, 2021 8:05:19 PM UTC!")


def test_base_processor():
    assert Processor.names == ()
    match = {"Matched": "x"}
    assert Processor().process(match) is match


class FakeGoogle(GoogleAPIKeyVerifier):
    """Answers without asking Google."""

    def __init__(self, *args, **kwargs):
        self.asked = []

    def verify(self, key):
        self.asked.append(key)
        return "valid, Google accepted the key"


def test_verifier_without_network():
    verifier = FakeGoogle()
    # A regex with boundaries matches whole lines
    out = Identifier(processors=[verifier]).identify(f"{GOOGLE_KEY}\n{GOOGLE_KEY}")
    google = [
        m["Regex Pattern"]["Description"]
        for m in out["Regexes"]["text"]
        if m["Regex Pattern"]["Name"] == "Google API Key"
    ]
    assert len(google) == 2
    assert all(
        d.endswith("Verification: valid, Google accepted the key") for d in google
    )
    assert verifier.asked == [GOOGLE_KEY]  # once per key
    assert verifier.results == {GOOGLE_KEY: "valid, Google accepted the key"}


def test_verifier_attributes():
    verifier = GoogleAPIKeyVerifier(timeout=3)
    assert verifier.timeout == 3
    assert verifier.names == ["Google API Key"]
    assert verifier.url.startswith("https://www.googleapis.com/")
    assert "SERVICE_DISABLED" in verifier.valid_key_reasons
    body = b'{"error": {"details": [{"@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "API_KEY_INVALID"}]}}'
    assert (
        verifier.describe_error(400, body)
        == "invalid, Google rejected the key (API_KEY_INVALID)"
    )
    assert verifier.describe_error(503, b"") == "unknown, Google answered HTTP 503"
    with pytest.raises(ValueError):
        GoogleAPIKeyVerifier(timeout=-1)
