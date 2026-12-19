"""Filter, Distribution, CaseInsensitiveSet, the tags and the regexes."""
from collections.abc import Mapping, Set

import pytest

import pywhat
from pywhat import Distribution, Filter
from pywhat.helper import AvailableTags, CaseInsensitiveSet, InvalidTag, load_regexes


def regex(name):
    return next(r for r in load_regexes() if r["Name"] == name)


def test_defaults():
    f = Filter()
    assert isinstance(f, Mapping)
    assert list(f) == ["Tags", "ExcludeTags", "MinRarity", "MaxRarity"]
    assert len(f) == 4
    assert f["Tags"] == CaseInsensitiveSet(pywhat.tags)
    assert len(f["ExcludeTags"]) == 0
    assert (f["MinRarity"], f["MaxRarity"]) == (0.1, 1)
    assert f.get_filter() == dict(f.items())
    assert f.get("Nope", 5) == 5
    with pytest.raises(KeyError):
        f["Nope"]


def test_tags_and_names_are_case_insensitive():
    f = Filter({"Tags": ["networking", "BTC WALLET"], "ExcludeTags": ["ipv4"]})
    assert "Networking" in f["Tags"] and "btc wallet" in f["Tags"]
    assert regex("Bitcoin (₿) Wallet Address") in f
    assert regex("Internet Protocol (IP) Address Version 4") not in f
    assert regex("Internet Protocol (IP) Address Version 6") in f


def test_invalid_tags():
    with pytest.raises(InvalidTag):
        Filter({"Tags": ["Not a tag"]})
    with pytest.raises(InvalidTag):
        Distribution({"ExcludeTags": ["Not a tag either"]})
    assert issubclass(InvalidTag, Exception)


def test_rarity():
    f = Filter({"MinRarity": 0.5, "MaxRarity": 0.7})
    assert all(0.5 <= r["Rarity"] <= 0.7 for r in Distribution(f).get_regexes())
    assert regex("Internet Protocol (IP) Address Version 4") in f
    assert regex("TryHackMe Flag Format") not in f


def test_contains_a_changed_regex():
    pattern = dict(regex("TryHackMe Flag Format"))
    f = Filter({"Tags": ["Finance"]})
    assert pattern not in f
    pattern["Tags"] = ["Finance"]
    assert pattern in f
    pattern["Rarity"] = 0
    assert pattern not in f


def test_and():
    f1 = Filter(
        {"MinRarity": 0.3, "Tags": ["Networking"], "ExcludeTags": ["Identifiers"]}
    )
    f2 = Filter({"MinRarity": 0.4, "MaxRarity": 0.8, "Tags": ["Networking", "Media"]})
    both = f1 & f2
    assert type(both) is Filter
    assert both["Tags"] == CaseInsensitiveSet(["networking"])
    assert len(both["ExcludeTags"]) == 0
    assert (both["MinRarity"], both["MaxRarity"]) == (0.4, 0.8)
    f1 &= f2
    assert f1 == both


def test_or():
    f1 = Filter(
        {"MinRarity": 0.3, "Tags": ["Networking"], "ExcludeTags": ["Identifiers"]}
    )
    f2 = Filter({"MinRarity": 0.4, "MaxRarity": 0.8, "Tags": ["Media"]})
    either = f1 | f2
    assert either["Tags"] == CaseInsensitiveSet(["networking", "media"])
    assert either["ExcludeTags"] == CaseInsensitiveSet(["identifiers"])
    assert (either["MinRarity"], either["MaxRarity"]) == (0.3, 1)
    f1 |= f2
    assert f1 == either


def test_and_with_names():
    # "BTC Wallet" is a name, which is in both if the other has a tag of its regex
    both = Filter({"Tags": ["Finance"]}) & Filter({"Tags": ["BTC Wallet"]})
    assert [r["Name"] for r in Distribution(both).get_regexes()] == [
        "Bitcoin (₿) Wallet Address"
    ]


def test_distributions():
    d1 = Distribution(Filter({"Tags": ["Networking"]}))
    d2 = Distribution({"Tags": ["Networking"], "MinRarity": 0.5})
    assert isinstance(d1, Filter)
    combined = d1 & d2
    assert type(combined) is Distribution
    assert combined.get_regexes() == d2.get_regexes()
    assert type(d1 | d2) is Distribution
    with pytest.raises(TypeError):
        d1 & Filter()
    with pytest.raises(TypeError):
        Filter() | d1
    regexes = Distribution().get_regexes()
    assert [r["Rarity"] for r in regexes] == sorted(
        (r["Rarity"] for r in regexes), reverse=True
    )
    assert all(r["Rarity"] >= 0.1 for r in regexes)


def test_repr():
    text = repr(Filter({"Tags": ["AWS"]}))
    assert text.startswith(
        "Filter({'Tags': {'aws'}, 'ExcludeTags': set(), 'MinRarity': 0.1"
    )
    assert repr(Distribution()).startswith("Distribution({'Tags': {")


def test_subclasses():
    class MyFilter(Filter):
        pass

    combined = MyFilter({"Tags": ["AWS"]}) & MyFilter()
    assert type(combined) is MyFilter


def test_case_insensitive_set():
    s = CaseInsensitiveSet(["A", "b", "a"])
    assert isinstance(s, Set)
    assert len(s) == 2 and sorted(s) == ["a", "b"]
    assert "A" in s and "B" in s and "c" not in s and 1 not in s
    assert s == {"a", "b"} and s != {"a"}
    assert s.issubset(["a", "b", "c"]) and not s.issubset(["a"])
    assert s.isdisjoint(["C"]) and not s.isdisjoint(["B"])
    assert sorted(s | ["C"]) == ["a", "b", "c"]
    assert sorted(s & ["B", "c"]) == ["b"]
    assert repr(CaseInsensitiveSet()) == "set()"


def test_tags():
    assert pywhat.tags == pywhat.pywhat_tags == AvailableTags().get_tags()
    assert isinstance(pywhat.tags, set)
    assert {"Networking", "Credentials", "Charset Only"} <= pywhat.tags
    assert pywhat.tags == {t for r in load_regexes() for t in r["Tags"]}


def test_load_regexes():
    regexes = load_regexes()
    assert len(regexes) > 150
    assert [r["Rarity"] for r in regexes] == sorted(
        (r["Rarity"] for r in regexes), reverse=True
    )
    for r in regexes:
        assert {"Name", "Regex", "Rarity", "Tags", "Boundaryless Regex"} <= set(r)
        for kind in ("Valid", "Invalid"):
            assert all(isinstance(e, str) for e in r.get("Examples", {}).get(kind, []))
    # A copy every time
    regexes[0]["Name"] = "Changed"
    assert load_regexes()[0]["Name"] != "Changed"
