"""Nox sessions."""
from os import environ

import nox
from nox.sessions import Session

nox.options.sessions = ["tests"]
# One upload is enough, and codecov is only in requirements.txt for Python 3.10 and newer
if environ.get("CI", None) == "true" and environ.get("PYTHON") == "3.10":
    nox.options.sessions.append("coverage")


@nox.session
def tests(session: Session) -> None:
    """Run the tests of the Python API (the Rust crate has its own: cargo test)."""
    # The tools, at the versions in requirements.txt (see requirements.in)
    session.install("-r", "requirements.txt")
    # Builds the extension module pywhat._pywhat with maturin, which needs a Rust
    # toolchain (cargo). pytest imports pywhat from the checkout, which comes first on
    # sys.path, so the install is editable: maturin puts the extension into pywhat/.
    session.install("-e", ".")
    session.run("pytest", "--cov=./", "--cov-report=xml")


@nox.session
def coverage(session: Session) -> None:
    """Upload coverage data."""
    session.install("--constraint=requirements.txt", "codecov")
    session.run("codecov", "--env", "OS", "PYTHON")
