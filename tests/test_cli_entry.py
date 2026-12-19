"""
The pywhat and what commands (pywhat.cli): the Rust CLI of the extension module, its
interactive mode included, with a missing extension and PYWHAT_PYTHON_CLI on the click
CLI.
"""
import os
import subprocess
import sys
from typing import Any, Dict, List, Optional

import pytest

from pywhat import cli, what

try:
    from pywhat._pywhat import cli_main
except ImportError:  # pragma: no cover
    cli_main = None  # type: ignore[assignment]

needs_extension = pytest.mark.skipif(
    cli_main is None, reason="the extension module pywhat._pywhat isn't built"
)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def run(
    args: List[str], input: str = "", **env: str
) -> "subprocess.CompletedProcess[str]":
    environment = {k: v for k, v in os.environ.items() if k != "PYWHAT_PYTHON_CLI"}
    environment.update(COLUMNS="10000", PYTHONIOENCODING="utf-8", **env)
    return subprocess.run(
        [sys.executable, "-m", "pywhat", *args],
        cwd=ROOT,
        env=environment,
        input=input,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


@needs_extension
@pytest.mark.parametrize(
    "args",
    [
        ["--format", "%m: %n", "THM{x} bee@skerritt.blog"],
        ["-db", "--json", "fixtures/file"],
        ["--rarity", "x", "y"],
        ["--include", "nope", "y"],
        ["--top", "1", "fixtures/file"],
        [],
    ],
)
def test_rust_prints_what_python_prints(args: List[str]) -> None:
    rust = run(args)
    python = run(args, PYWHAT_PYTHON_CLI="1")
    assert (rust.returncode, rust.stdout) == (python.returncode, python.stdout)


@needs_extension
def test_python_m_pywhat_prints_the_help() -> None:
    result = run([])
    assert result.returncode == 0
    assert result.stdout.startswith("Usage: python -m pywhat [OPTIONS]")


@needs_extension
def test_version_is_the_crates() -> None:
    result = run(["--version"])
    assert result.returncode == 0
    assert result.stdout.startswith("PyWhat version 6.")


@needs_extension
@pytest.mark.parametrize(
    "args, commands",
    [
        (
            ["--interactive", "fixtures/file"],
            'include:"CTF Flag"\ntags\ntop 2\nmore\nnope:x\nhelp top\nquit\n',
        ),
        (["--interactive"], "search\nload THM{x} 1.1.1.1\ninclude IP\n"),
        (["--interactive", "--json", "-r", "1:", "THM{x}"], "search\nrarity:abc\n"),
    ],
)
def test_interactive_mode_prints_what_python_prints(
    args: List[str], commands: str
) -> None:
    rust = run(args, input=commands)
    python = run(args, input=commands, PYWHAT_PYTHON_CLI="1")
    assert rust.stdout.startswith("pyWhat interactive mode.")
    assert (rust.returncode, rust.stdout) == (python.returncode, python.stdout)


@needs_extension
def test_cli_main_reports_invalid_interactive_options(
    capfd: pytest.CaptureFixture[str],
) -> None:
    assert cli_main is not None
    assert cli_main(["what", "--interactive", "--stream", "x"]) == 1
    assert capfd.readouterr().err == "--stream cannot be used with --interactive\n"


@needs_extension
def test_cli_main_takes_arguments_that_are_not_utf8(
    capfd: pytest.CaptureFixture[str],
) -> None:
    assert cli_main is not None
    # sys.argv holds bytes that aren't UTF-8 as surrogate escapes
    assert cli_main(["what", "-db", "--format", "%m", "THM{\udcff}"]) == 0
    assert capfd.readouterr().out == "THM{�}\n"


class ClickMain:
    """Stands in for pywhat.what.main, and records how it is called."""

    def __init__(self) -> None:
        self.calls: List[Dict[str, Any]] = []

    def __call__(self, **kwargs: Any) -> None:
        self.calls.append(kwargs)


@pytest.fixture
def click_main(monkeypatch: pytest.MonkeyPatch) -> ClickMain:
    click_main = ClickMain()
    monkeypatch.setattr(what, "main", click_main)
    return click_main


@needs_extension
def test_interactive_runs_in_rust(
    click_main: ClickMain,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.delenv("PYWHAT_PYTHON_CLI", raising=False)
    # Interactive mode reads its commands from the stdin of the process: none
    stdin = os.dup(0)
    with open(os.devnull) as devnull:
        os.dup2(devnull.fileno(), 0)
    try:
        with pytest.raises(SystemExit) as exit:
            cli.main(["--interactive", "THM{x}"], prog_name="what")
    finally:
        os.dup2(stdin, 0)
        os.close(stdin)
    assert exit.value.code == 0
    assert click_main.calls == []
    output = capfd.readouterr().out
    assert output.startswith("pyWhat interactive mode.")
    assert output.endswith("pywhat> \n")


@pytest.mark.parametrize("value", ["1", "yes"])
def test_pywhat_python_cli_runs_on_click(
    click_main: ClickMain, monkeypatch: pytest.MonkeyPatch, value: str
) -> None:
    monkeypatch.setenv("PYWHAT_PYTHON_CLI", value)
    cli.main(["THM{x}"])
    assert click_main.calls == [{"args": ["THM{x}"], "prog_name": None}]


def test_without_the_extension_it_runs_on_click(
    click_main: ClickMain, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("PYWHAT_PYTHON_CLI", raising=False)
    # An import of a module set to None in sys.modules raises ImportError
    monkeypatch.setitem(sys.modules, "pywhat._pywhat", None)
    cli.main(["THM{x}"], prog_name="pywhat")
    assert click_main.calls == [{"args": ["THM{x}"], "prog_name": "pywhat"}]


@needs_extension
@pytest.mark.parametrize("value", [None, "0", ""])
def test_rust_runs_and_exits(
    click_main: ClickMain, monkeypatch: pytest.MonkeyPatch, value: Optional[str]
) -> None:
    if value is None:
        monkeypatch.delenv("PYWHAT_PYTHON_CLI", raising=False)
    else:
        monkeypatch.setenv("PYWHAT_PYTHON_CLI", value)
    with pytest.raises(SystemExit) as exit:
        cli.main(["--rarity", "x", "y"], prog_name="what")
    assert exit.value.code == 1
    assert click_main.calls == []
