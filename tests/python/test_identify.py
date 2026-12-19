"""
The Python API: identify(), identify_inputs() and iter_identify(), with their options,
on the pywhat crate. What the crate finds is tested by its own tests (cargo test); these
check what the Python layer adds: the dicts, the options, the callbacks and the errors.
"""
import json
import os
import sys
import threading
from pathlib import Path

import pytest

from pywhat import Distribution, Filter, Identifier, Keys, Processor, Progress
from pywhat.helper import FRAGMENT

ROOT = Path(__file__).resolve().parents[2]
FILE = str(ROOT / "fixtures" / "file")
FIXTURES = str(ROOT / "fixtures")

r = Identifier()


def names(identified, location="text"):
    return [m["Regex Pattern"]["Name"] for m in identified["Regexes"][location]]


def test_identify_returns_regexes_and_file_signatures():
    out = r.identify("DANHz6EQVoWyZ9rER56DwTXHWUxfkv9k2o")
    assert list(out) == ["File Signatures", "Regexes"]
    assert out["File Signatures"] is None
    assert names(out) == ["Dogecoin (DOGE) Wallet Address"]


def test_nothing_found_is_none():
    assert r.identify("") == {"File Signatures": None, "Regexes": None}
    assert r.identify("nothing to see here") == {
        "File Signatures": None,
        "Regexes": None,
    }


def test_match_dicts():
    (match,) = r.identify("thm{a_flag}")["Regexes"]["text"]
    assert list(match) == ["Matched", "Regex Pattern", "Fragment"]
    assert match["Matched"] == "thm{a_flag}"
    assert match[FRAGMENT] is False
    pattern = match["Regex Pattern"]
    assert pattern["Name"] == "TryHackMe Flag Format"
    assert pattern["Rarity"] == 1
    assert pattern["Tags"] == ["CTF Flag"]
    assert pattern["Regex"].startswith("(?i)^")
    assert "Boundaryless Regex" in pattern and "Children" not in pattern
    assert list(pattern)[-1] == "Boundaryless Regex"
    # Every match has dicts and lists of its own
    again = r.identify("thm{a_flag}")["Regexes"]["text"][0]
    match["Regex Pattern"]["Tags"].append("Changed")
    match["Regex Pattern"]["Name"] = "Changed"
    assert again["Regex Pattern"]["Tags"] == ["CTF Flag"]
    assert r.identify("thm{a_flag}")["Regexes"]["text"][0]["Regex Pattern"]["Name"] == (
        "TryHackMe Flag Format"
    )


def test_json_of_the_result_is_the_cli_json(capfd):
    from pywhat._pywhat import main

    identifier = Identifier(boundaryless=Filter())
    text = "Mail bee@skerritt.blog from 192.168.0.1 at 1637093119"
    assert main(["--json", "--no-progress", "--only-text", text]) == 0
    assert capfd.readouterr().out.strip() == json.dumps(identifier.identify(text))


def test_exploit_gets_the_match():
    key = "AIzaSy" + "C9Lr8YHz7uQ5HO_yeEhCZz5i9wY9d0x00"
    match = next(
        m
        for m in r.identify(key)["Regexes"]["text"]
        if m["Regex Pattern"]["Name"] == "Google API Key"
    )
    assert key in match["Regex Pattern"]["Exploit"]
    assert "_HERE" not in match["Regex Pattern"]["Exploit"]


def test_children_describe_the_match():
    # The country of a phone number, the vendor of a MAC address
    out = r.identify("+1-202-555-0156")
    assert "United States" in out["Regexes"]["text"][0]["Regex Pattern"]["Description"]
    out = r.identify("00:00:0C:12:34:56", dist=Distribution(Filter({"MinRarity": 0})))
    descriptions = [m["Regex Pattern"]["Description"] for m in out["Regexes"]["text"]]
    assert any("Cisco" in (d or "") for d in descriptions)


def test_boundaryless():
    assert r.identify("abcthm{kgh}jk")["Regexes"] is None
    out = r.identify("abcthm{kgh}jk", boundaryless=Filter({"Tags": ["CTF Flag"]}))
    assert out["Regexes"]["text"][0]["Matched"] == "thm{kgh}"
    assert Identifier(boundaryless=Filter()).identify("abcthm{kgh}jk")["Regexes"]


def test_fragments():
    out = Identifier(boundaryless=Filter()).identify("github@skerritt.blog")
    fragments = {m["Matched"]: m[FRAGMENT] for m in out["Regexes"]["text"]}
    assert fragments == {"skerritt.blog": True, "github@skerritt.blog": False}


def test_dist():
    networking = Distribution(Filter({"Tags": ["Networking"]}))
    out = r.identify(FILE, only_text=False, dist=networking)
    for match in out["Regexes"]["file"]:
        assert "Networking" in match["Regex Pattern"]["Tags"]
    # The identifier's own distribution, and a Filter or a filter dict work too
    assert r.identify("thm{x}", dist=Filter({"Tags": ["CTF Flag"]}))["Regexes"]
    assert Identifier(dist=Distribution({"Tags": ["Networking"]})).identify(
        "thm{x}"
    ) == {
        "File Signatures": None,
        "Regexes": None,
    }


def test_only_text():
    assert r.identify(FILE)["Regexes"] is None
    out = r.identify(FILE, only_text=False)
    assert list(out["Regexes"]) == ["file"]
    assert "Ethereum (ETH) Wallet Address" in names(out, "file")


def test_directory():
    out = r.identify(FIXTURES, only_text=False)
    locations = set(out["Regexes"])
    assert locations == {os.sep + "file", os.sep + os.path.join("test", "file")}


def test_include_filenames(tmp_path):
    path = tmp_path / "thm{in_the_name}"
    path.write_text("nothing")
    assert r.identify(str(path), only_text=False)["Regexes"] is None
    out = r.identify(str(path), only_text=False, include_filenames=True)
    assert out["Regexes"][path.name][0]["Matched"] == "thm{in_the_name}"


def test_file_signatures(tmp_path):
    path = tmp_path / "image"
    path.write_bytes(b"\x89PNG\r\n\x1a\nthm{x}")
    out = r.identify_inputs([str(path), "thm{y}"], only_text=False)
    assert out["File Signatures"][str(path)]["Filename Extension"] == "png"
    assert set(out["Regexes"]) == {str(path), "text"}


def test_identify_inputs():
    assert r.identify_inputs([FILE], only_text=False) == r.identify(
        FILE, only_text=False
    )
    out = r.identify_inputs(["thm{a}", FILE, "thm{b}"], only_text=False)
    assert list(out["Regexes"]) == ["text", FILE]
    assert [m["Matched"] for m in out["Regexes"]["text"]] == ["thm{a}", "thm{b}"]
    # A generator of inputs
    out = r.identify_inputs(text for text in ["thm{a}", "thm{b}"])
    assert len(out["Regexes"]["text"]) == 2


def test_sorting():
    out = r.identify(FILE, only_text=False, key=Keys.RARITY, reverse=True)
    rarities = [m["Regex Pattern"]["Rarity"] for m in out["Regexes"]["file"]]
    assert rarities == sorted(rarities, reverse=True)
    out = Identifier(key=Keys.NAME).identify(FILE, only_text=False)
    assert names(out, "file") == sorted(names(out, "file"))
    # Any function of a match, and the identifier's key can be turned off per call
    out = r.identify(FILE, only_text=False, key=lambda m: len(m["Matched"]))
    lengths = [len(m["Matched"]) for m in out["Regexes"]["file"]]
    assert lengths == sorted(lengths)
    unsorted = r.identify(FILE, only_text=False)
    assert (
        Identifier(key=Keys.NAME).identify(FILE, only_text=False, key=Keys.NONE)
        == unsorted
    )


def test_iter_identify_finds_what_identify_finds():
    found = list(r.iter_identify(["thm{a}", FILE], only_text=False))
    kinds = {kind for kind, _, _ in found}
    assert kinds == {"Regexes"}
    out = r.identify_inputs(["thm{a}", FILE], only_text=False)
    assert [m for kind, location, m in found if location == FILE] == out["Regexes"][
        FILE
    ]
    assert all(FRAGMENT in m for _, _, m in found)


def test_iter_identify_is_lazy(tmp_path):
    for name in "abc":
        (tmp_path / name).write_text(f"thm{{{name}}}")
    progress = []
    found = r.iter_identify(str(tmp_path), only_text=False, progress=progress.append)
    assert progress == []
    kind, location, match = next(found)
    assert (location, match["Matched"]) == (os.sep + "a", "thm{a}")
    # Only the first file has been searched
    assert {p.location for p in progress} == {os.sep + "a"}
    assert iter(found) is found
    assert [m["Matched"] for _, _, m in found] == ["thm{b}", "thm{c}"]
    with pytest.raises(StopIteration):
        next(found)


def test_iter_identify_file_signature_first(tmp_path):
    path = tmp_path / "x.png"
    path.write_bytes(b"\x89PNG\r\n\x1a\nthm{x}")
    found = list(r.iter_identify(str(path), only_text=False))
    assert [kind for kind, _, _ in found] == ["File Signatures", "Regexes"]
    assert found[0][2]["Filename Extension"] == "png"


def test_progress_of_a_text():
    progress = []
    r.identify("thm{x}", progress=progress.append)
    regexes = len(r.distribution.get_regexes())
    assert len(progress) == regexes + 1
    assert all(isinstance(p, Progress) and isinstance(p, tuple) for p in progress)
    assert progress[0] == Progress("text", 0, 1, 0, regexes, progress[0].regex)
    assert [p.regexes_done for p in progress[:-1]] == list(range(regexes))
    assert progress[-1] == ("text", 1, 1, regexes, regexes, None)
    assert [p.regex for p in progress[:-1]] == [
        x["Name"] for x in r.distribution.get_regexes()
    ]


def test_progress_of_a_large_text():
    # Over 4 KB, the regexes are searched for in parallel: still one call before every
    # regex, with how many searches started before it
    text = "thm{x} 192.168.0.1 " * 1000
    progress = []
    r.identify(text, progress=progress.append)
    regexes = len(r.distribution.get_regexes())
    assert len(progress) == regexes + 1
    assert sorted(p.regexes_done for p in progress[:-1]) == list(range(regexes))
    assert sorted(p.regex for p in progress[:-1]) == sorted(
        x["Name"] for x in r.distribution.get_regexes()
    )
    assert progress[-1].regex is None


def test_progress_of_a_directory():
    progress = []
    out = r.identify(FIXTURES, only_text=False, progress=progress.append)
    regexes = len(r.distribution.get_regexes())
    done = [p for p in progress if p.regex is None]
    assert [p.files_done for p in done] == [1, 2]
    assert all(p.files == 2 and p.regexes_done == p.regexes == regexes for p in done)
    assert {p.location for p in done} == set(out["Regexes"])
    assert len(progress) == 2 * (regexes + 1)


def test_errors_in_callbacks_are_raised():
    class Oops(Exception):
        pass

    def progress(_):
        raise Oops

    with pytest.raises(Oops):
        r.identify("thm{x}", progress=progress)

    class Failing(Processor):
        names = ["TryHackMe Flag Format"]

        def process(self, match):
            raise Oops

    with pytest.raises(Oops):
        r.identify("thm{x}", processors=[Failing()])
    found = r.iter_identify(["x", "thm{x}"], processors=[Failing()])
    with pytest.raises(Oops):
        list(found)


@pytest.mark.skipif(
    sys.platform == "win32" or not hasattr(os, "geteuid") or os.geteuid() == 0,
    reason="needs a file that the user can't read",
)
def test_unreadable_file_raises(tmp_path):
    path = tmp_path / "secret"
    path.write_text("thm{x}")
    path.chmod(0)
    try:
        with pytest.raises(PermissionError) as raised:
            r.identify(str(path), only_text=False)
        assert raised.value.filename == str(path)
    finally:
        path.chmod(0o644)


def test_identifiers_work_in_threads():
    expected = r.identify(FILE, only_text=False)
    results = []

    def run():
        results.append(r.identify(FILE, only_text=False))

    threads = [threading.Thread(target=run) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 4


def test_identifier_attributes():
    identifier = Identifier()
    assert isinstance(identifier.distribution, Distribution)
    assert isinstance(identifier.boundaryless, Filter)
    assert len(identifier.boundaryless["Tags"]) == 0
    assert [type(p).__name__ for p in identifier.processors] == [
        "UnixTimestampProcessor",
        "BitcoinAddressProcessor",
        "ValidatorProcessor",
    ]
    identifier.distribution = Distribution(Filter({"Tags": ["CTF Flag"]}))
    assert names(identifier.identify("thm{x}")) == ["TryHackMe Flag Format"]
    with pytest.raises(TypeError):
        Identifier(Distribution())  # keyword-only
