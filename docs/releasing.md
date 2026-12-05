# Releasing pyWhat

pyWhat is released twice from the same commit: the Python package to PyPI and the Rust crate
to crates.io. Both take their version from `Cargo.toml` (`[workspace.package] version`). Cargo
writes pre-releases as `6.0.0-alpha.1`, and maturin turns that into PyPI's `6.0.0a1`.

## Once: set up publishing

- **PyPI:** either add the repository secret `PYPI_API_TOKEN`, or set up
  [trusted publishing](https://docs.pypi.org/trusted-publishers/) for this repository, the
  workflow `release.yml` and the environment `pypi`, and set the repository variable
  `PYPI_TRUSTED_PUBLISHING` to `true`. Without either, the Release workflow builds everything
  and says that nothing was published.
- **crates.io:** `cargo login` with a token that can publish new crates. The name `pywhat` is
  free there.

## Each release

1. On `main`, set the version in `Cargo.toml` (`6.0.0-alpha.1`, `6.0.0`), run `cargo update
   -w` so that `Cargo.lock` has it too, and give the CHANGELOG section a version and a date.
   Merge that, and wait for CI on `main` to pass.
2. Check both packages from that commit:

   ```bash
   cargo publish --dry-run --locked -p pywhat
   ```

   ```bash
   maturin sdist -o dist && maturin build --release -o dist && twine check --strict dist/*
   ```

3. Tag the commit with the PyPI version (`6.0.0a1`, `6.0.0`) and push the tag. The Release
   workflow builds the wheels for every platform and the sdist, installs and runs each one it
   can, and publishes them to PyPI with attestations.

   ```bash
   git tag 6.0.0a1 && git push origin 6.0.0a1
   ```

4. Publish the crate from the same commit:

   ```bash
   cargo publish --locked -p pywhat
   ```

5. Check the results: `pip install --pre pywhat` (`pip install pywhat` for a final release)
   then `pywhat --version`, and `cargo install pywhat --version 6.0.0-alpha.1` (no `--version`
   for a final release) then `what --version`.
6. Make a GitHub release for the tag, with its CHANGELOG section.

## After 6.0.0

- **Homebrew:** the `pywhat` formula builds a Python virtualenv. For 6.0.0 it can build the
  crate instead, like the lemmeknow formula: `depends_on "rust" => :build` and
  `system "cargo", "install", *std_cargo_args`. That installs `what` and `pywhat` without
  Python, but not `--interactive`, which needs the Python package. To keep that, the
  formula can stay a virtualenv whose `pywhat` wheel is built with maturin, which needs
  `depends_on "rust" => :build` as well. The same choice applies to MacPorts.
- **Ciphey:** bee-san/Ciphey#1159 moves Ciphey to this crate. It depends on `main` through
  git until the crate is on crates.io; then its two `pywhat = { git = ... }` lines become
  `version = "6"`.
