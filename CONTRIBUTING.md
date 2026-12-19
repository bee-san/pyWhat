New regexes go into the file of their area in `pywhat/Data/regexes/`, and must work the same in
Python and in Rust: [docs/adding-regexes.md](docs/adding-regexes.md) is the checklist (test the
regex in regex101's Rust flavour, examples, checksums, rarity, the `Charset Only` tag, false
positives), and its tests run in CI.

The wiki (https://github.com/bee-san/pyWhat/wiki/Adding-your-own-Regex) predates the area files
and the Rust crate: where it differs, follow docs/adding-regexes.md.

To pick the rarity of a new regex, `cargo xtask rarity-score 'REGEX'` estimates it from the regex. `cargo xtask format-regex` writes the regex files in their format.

Every regex needs at least one valid example in its `"Examples"`, as the examples are run as tests. Please add invalid examples too, like values that look similar but must not match.

Secret scanners take fake API keys, like a Stripe or Shopify key, for leaked secrets: GitHub may block the push, and SonarCloud fails the pull request. To avoid that, write such an example as a list of parts, which pyWhat joins when it loads the regexes:

```json
"Valid": [
   [
      "sk_live_",
      "tkOg6ekCDvaFSDfSfyQqMfA0"
   ]
]
```

## Running the tests

pyWhat is the Rust crate at the root of the repository; the Python package is its extension module `pywhat._pywhat` (`py/`) and the modules that re-export it. Building either needs [Rust](https://rustup.rs). Most tests are the crate's:

```console
$ cargo test
```

The tests of the Python API are in `tests/python/`:

```console
$ pip install -r requirements.txt
$ pip install -e .     # builds the extension into pywhat/; run it again after changing Rust code
$ pytest
```

`nox` runs the Python tests the way CI does. [docs/rust.md](docs/rust.md) has the crate's API and how the Python package maps onto it.
