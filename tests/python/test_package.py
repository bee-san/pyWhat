"""Keys, top_matches(), get_link(), the validators, the package and its commands."""
import subprocess
import sys
from importlib.metadata import version

import pytest

import pywhat
from pywhat import Filter, Identifier, Keys
from pywhat.printer import get_link
from pywhat.ranking import top_matches
from pywhat.validators import VALIDATORS, luhn, tc_kimlik

ETH = "0x52908400098527886E0F7030069857D2E4169EE7"
cli = Identifier(boundaryless=Filter())


def match(name, rarity, matched="x", fragment=False):
    return {
        "Matched": matched,
        "Regex Pattern": {"Name": name, "Rarity": rarity},
        "Fragment": fragment,
    }


def test_keys():
    m = match("Name", 0.5, "abc", True)
    assert Keys.NAME(m) == "Name"
    assert Keys.RARITY(m) == 0.5
    assert Keys.MATCHED(m) == "abc"
    assert Keys.LIKELY(m) == (True, -0.5)
    assert Keys.LIKELY(match("Name", 1, fragment=True)) == (False, -1)
    assert Keys.NONE is Keys.NONE and Keys.NONE != Keys.NAME


def test_likely_sorting():
    out = cli.identify(ETH, key=Keys.LIKELY)
    first = out["Regexes"]["text"][0]
    assert first["Regex Pattern"]["Name"] == "Ethereum (ETH) Wallet Address"
    assert first["Fragment"] is False


def test_top_matches():
    identified = cli.identify(ETH)
    top = top_matches(identified, 1)
    assert [m["Matched"] for m in top["Regexes"]["text"]] == [ETH]
    assert top["File Signatures"] is None
    total = len(identified["Regexes"]["text"])
    assert len(top_matches(identified, "all")["Regexes"]["text"]) == total
    assert top_matches(identified, "all") == identified
    assert len(top_matches(identified, "50%")["Regexes"]["text"]) == (total + 1) // 2
    nexts = top_matches(identified, 1, start=1)["Regexes"]["text"]
    assert nexts[0]["Matched"] != ETH
    by_name = top_matches(identified, 3, key=Keys.NAME)["Regexes"]["text"]
    assert [Keys.NAME(m) for m in by_name] == sorted(Keys.NAME(m) for m in by_name)
    assert top_matches({"File Signatures": None, "Regexes": None}, 5)["Regexes"] is None
    assert top_matches(identified, total + 1, start=total + 1)["Regexes"] is None
    for invalid in (0, "0", "150%", "x", -1):
        with pytest.raises(ValueError):
            top_matches(identified, invalid)


def test_top_matches_of_several_locations():
    identified = {
        "Regexes": {
            "a": [match("A", 0.2), match("B", 0.9)],
            "b": [match("C", 0.5)],
        }
    }
    top = top_matches(identified, 2)
    assert list(top["Regexes"]) == ["a", "b"]
    assert [m["Regex Pattern"]["Name"] for m in top["Regexes"]["a"]] == ["B"]


def test_get_link():
    out = Identifier().identify("1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY")
    link = get_link(out["Regexes"]["text"][0])
    assert link.endswith("1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY")
    assert get_link(match("x", 1)) is None
    linked = match("x", 1, "a b")
    linked["Regex Pattern"]["URL"] = "https://example.com/?q="
    assert get_link(linked) == "https://example.com/?q=ab"
    linked["Regex Pattern"]["Link"] = "https://example.com/link"
    assert get_link(linked) == "https://example.com/link"


def test_validators():
    assert {"luhn", "base58check", "cashaddr", "tc-kimlik"} <= set(VALIDATORS)
    assert luhn("4111 1111 1111 1111") and not luhn("4111111111111112")
    assert VALIDATORS["tc-kimlik"] is tc_kimlik
    assert tc_kimlik("10000000146") and not tc_kimlik("10000000147")
    validators = {
        r["Validator"] for r in pywhat.helper.load_regexes() if "Validator" in r
    }
    assert validators <= set(VALIDATORS)


def test_package():
    assert pywhat.__version__ == version("pywhat")
    assert sorted(dir(pywhat)) == sorted(pywhat.__all__ + ["__version__"])
    for module in (
        "identifier",
        "filter",
        "helper",
        "processors",
        "ranking",
        "printer",
    ):
        assert getattr(__import__(f"pywhat.{module}"), module)
    from pywhat.identifier import Identifier as I2  # noqa: N817

    assert I2 is Identifier


def test_python_m_pywhat():
    run = subprocess.run(
        [sys.executable, "-m", "pywhat", "--json", "--only-text", "thm{a_flag}"],
        capture_output=True,
        text=True,
    )
    assert run.returncode == 0, run.stderr
    assert '"Matched": "thm{a_flag}"' in run.stdout
    run = subprocess.run(
        [sys.executable, "-m", "pywhat"], capture_output=True, text=True
    )
    assert run.returncode == 0 and "python -m pywhat" in run.stdout
    run = subprocess.run(
        [sys.executable, "-m", "pywhat", "--rarity", "x", "y"],
        capture_output=True,
        text=True,
    )
    assert run.returncode == 1


def test_main(capfd):
    from pywhat._pywhat import main

    assert main(["--version"]) == 0
    assert capfd.readouterr().out.startswith("PyWhat version 6.")
    assert main(["--only-text", "--no-progress", "nothing"], prog_name="what") == 0
    assert "Nothing found" in capfd.readouterr().out


def test_helpers_of_pywhat_5():
    from pywhat.helper import likelihood, read_json, str_to_key

    assert str_to_key("name") is Keys.NAME
    assert str_to_key("Likely") is Keys.LIKELY
    assert str_to_key("none") is Keys.NONE
    with pytest.raises(ValueError):
        str_to_key("nope")
    assert likelihood(match("x", 0.5, fragment=True)) == (True, -0.5)
    signatures = read_json("file_signatures.json")
    assert any(s.get("ISO 8859-1") for s in signatures)
