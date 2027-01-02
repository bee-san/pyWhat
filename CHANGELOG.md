# Changelog

## 6.0.0-alpha.3 (2026-12-23)

- 91 new regexes, so pyWhat knows 504 formats: 15 for cryptocurrencies (#332), 19 for IDs with
  check digits, such as IMEI, VIN, ISIN and national ID numbers (#334), 29 for prefixed API
  tokens (#335), and 28 for URIs, network paths and links (#336). "Added" below lists them.
- 23 new validators check the checksums and check digits of those formats.
- Nano addresses: `v`, which Nano's alphabet doesn't have, no longer matches. The entry is now
  named `Nano (XNO) Wallet Address` (#333, by @dhyabi2).
- The ISBN-13 regex no longer matches ISMNs (979-0) (#334), and Doppler personal tokens match 40
  to 44 characters (#335).

## 6.0.0-alpha.2 (2026-12-20)

- `--verify` checks 45 more services, not only Google API keys (#325).
- The name of the secrets detector database is gone from the data, docs and tests; the regexes,
  examples and source rows stay (#326).
- A GitHub Pages site, https://bee-san.github.io/pyWhat/, with the WebAssembly demo (#327).

## 6.0.0 (unreleased)

The alphas, 6.0.0-alpha.1 to 6.0.0-alpha.3, are on crates.io; the last one has everything below.
They aren't on PyPI yet. docs/releasing.md says how pyWhat is released.

pyWhat 6 is written in Rust: the crate `pywhat` is the search, the filters, the processors and
the `pywhat` and `what` commands, with the same options and output, several times faster. The
Python package is a layer over the crate with pyWhat 5's API, and no dependencies.
It knows 504 formats; pyWhat 5.1.0 knew 139.

### The Rust crate (#291, #299)

- The crate `pywhat` (`Identifier`, `Filter`, processors, `identify_inputs`, JSON output equal
  to `pywhat --json`) reads `pywhat/Data` at compile time. Until the Python implementation was
  removed, a golden test compared it with it on every pull request: 47,971 texts and 158,391
  comparisons, 0 differences.
- For Ciphey, which moves from lemmeknow to this crate: `Identifier::identify_whole` (is the whole
  text a known format), lemmeknow's builder names (`min_rarity`, `max_rarity`, `include_tags`,
  `exclude_tags`, `boundaryless`), and `warm_up`. docs/rust.md has the migration.
- A WebAssembly build (feature `wasm`) and a web page on it (`web/`).
- Features: `parallel`, `files` (files and directories, with the file signatures, which are under
  CC BY-SA 4.0), `children` (the locations of phone numbers in descriptions) and `mac-vendors`
  (the vendors of MAC addresses, 1.6 MB) are on by default. With `default-features = false`, a
  build has only the regexes: the WebAssembly build with `--features wasm` is 1,950,784 bytes
  after `wasm-opt -Oz` (671,147 gzipped).
- Where the crate differs from Python (docs/rust.md, "Differences from Python"): the Unicode
  classes of `\s`, `\w`, `\b`, `(?i)` and `\d`, and combining marks next to a match;
  directories are read in name order instead of the file system's; unreadable files are
  skipped instead of raising an error; `iter_identify` gives a text's matches once the text has
  been searched.
- Rust tests check everything that the Python tests checked (except what only concerns the
  Python binding), and the maintenance scripts are `cargo xtask` tasks with the same output:
  `rarity-score`, `format-regex`, `file-signatures`, `tlds` and `bench-corpus` replace
  `scripts/rarity_score.py`, `format_regex.py`, `get_file_sigs.py`, `get_tlds.py` and
  `bench_corpus.py`.

### The Python package on the crate (#291)

- The Python package's own implementation is gone: `pip install pywhat` installs the crate's
  extension module (`py/`, PyO3) and modules that re-export it. `Identifier`, `Filter`,
  `Distribution`, `Keys`, `Processor` and the processors, `load_regexes()`, `top_matches()`,
  `get_link()` and `pywhat.validators` keep their names and behaviour, and the matches are the
  same dicts. A processor written in Python, a `key=` function and a `progress=` callback still
  work: the crate calls them. Compared through the API with the Python implementation on 47,971
  texts and 13 sets of options (215,241 results), the only difference was the order of
  directories (docs/rust.md, "The Python package").
- `iter_identify()` is an iterator that reads a file when it gets to it, and gives a text's
  matches once the text has been searched. `progress` is called before every regex search and
  once a file has been searched, as before; for a large text, from rayon's threads.
- Removed: the dependencies on click and rich, the `optimize` extra (orjson), `PYWHAT_PYTHON_CLI`
  and the click CLI, and the modules of the Python implementation (`pywhat.regex_identifier`,
  `pywhat.what`, `pywhat.interactive`, `pywhat.magic_numbers`, `pywhat.bitcoin`,
  `pywhat.unicode`, `pywhat.progress`, `pywhat._pywhat.finditer` and `Text`).
  `pywhat.printer.Printing` is gone; `get_link()` stays.
- The golden test and `scripts/parity_cli.py`, which compared the crate with the Python
  implementation, went with it; `tests/python/` tests the Python layer.

### The `what` command in Rust (#291, #305, #308)

- `pywhat` and `what`, from `pip install pywhat` or `cargo install pywhat`, run the crate's CLI:
  the options, defaults, help, error messages and exit codes of the click CLI, and the same
  bytes for raw, `--format`, `--json` and `--stream` output (`scripts/parity_cli.py` compared
  299 command lines on every pull request, until the click CLI was removed). On a 4.2 MB text, `--json` takes 3.05 s instead of
  22.87 s. docs/cli.md lists the differences: the matched text isn't taken for rich markup,
  and `-v` prints the crate's version.
- Interactive mode, `--interactive`, runs in Rust too, on every platform, and `cargo install
  pywhat` has it (#291 phase 8, #318; 6.0.0a1 ran it in Python). The commands, searches,
  messages and output are the Python version's. On a terminal, rustyline reads the lines, with
  the session's history and Tab completion, on Windows too, where Python had no readline.
  docs/cli.md lists the differences.
- `--verify` trusts the operating system's root certificates.

### Changed

- **Checksums** (#300, bee-san/Ciphey#1031): card numbers must pass the Luhn check; Dogecoin,
  Litecoin and XRP addresses their Base58Check; Bitcoin Cash addresses their CashAddr checksum;
  Turkish Identification Numbers their check digits. Bitcoin addresses already had to (#285).
  A regex names its check in a new `"Validator"` key, which the JSON output's `"Regex Pattern"`
  includes.
- **Tighter regexes** (#300): Facebook access tokens must have a lowercase letter, an uppercase
  letter and a digit after `EA` (bee-san/Ciphey#1104); Google reCAPTCHA keys start with `6L`;
  EC2 instance IDs are lowercase; an ARN's partition and service start with a lowercase letter.
- **The `Charset Only` tag** (#300) marks the 29 regexes that only check which characters a text
  has and how long it is. `--exclude "Charset Only"` leaves them out.
- **New regexes go into area files** (#300), `pywhat/Data/regexes/<area>.json`, following
  docs/adding-regexes.md.
- Rust-compatible forms of 6 regexes, with the same matches (#292).
- `Children` prefixes are matched longest first, instead of in set order: the vendors of 3,697
  MAC prefixes, and the locations of some +1 and +7 phone numbers, are listed in the other order
  (#292).
- Matches are substituted literally into `Exploit` texts and `--format`, so a backslash in a
  match no longer raises `re.error`; piped output is no longer wrapped at 80 columns (#292).
- Phone numbers need a `+`, parentheses or separators: plain runs of digits aren't phone numbers
  (#289).

### Added (since 5.1.0)

- Several files, directories and texts as input (#278); Unicode files, stdin and output:
  UTF-16 and UTF-32 with a byte order mark, and the UTF-16 strings of binary files (#275).
- Interactive mode, `--interactive` (#272).
- Progress bars, and `--stream` to print matches as they are found (#287).
- The most likely matches first, and `--top N` or `--top N%` (#286).
- Processors that process matches further, like the date of a Unix timestamp (#274);
  OpenStreetMap links with `--map osm` (#288); verifying Google API keys with `--verify`
  (#281).
- Alternative names for regexes, usable like tags, and `--names` (#279).
- `scripts/rarity_score.py`, which estimates the rarity of a regex (#280).
- Regexes based on gf's patterns (#273) and on the regex101 library (#276), What3Words
  addresses (#265), YouTube links in all common formats (#282), the Italian Fiscal Code (#243),
  and lists of regexes in regex.json (#244).
- 95 regexes in the area files: 55 cloud and SaaS tokens (gitleaks v8.30.1), 8 cryptocurrency
  formats (Tron, Cosmos and Cardano addresses, Lightning invoices, LNURL, BIP 32 extended keys,
  WIF private keys), 6 CTF flag formats, onion addresses, magnet links and database URLs with
  passwords, 9 IDs (CVE, GHSA, CWE, arXiv, ORCID, IBAN, ISBN-13, UK National Insurance number,
  Steam ID), registry keys, OCI digests and defanged indicators, and 9 social and messaging
  formats (Discord, Telegram and WhatsApp links, fediverse handles, Matrix IDs, Nostr keys,
  Bluesky DIDs); the routable forms of GitLab tokens and Notion's `ntn_` tokens. The validators
  `bech32`, `bip32-extended-key`, `bitcoin-wif`, `iban`, `orcid` and `isbn-13` check their
  checksums.
- 140 regexes from a secrets detector database: 110 cloud and SaaS tokens, and 30 URLs, domains
  and connection strings (FTP, LDAP, SQL Server, Azure OpenAI and API Management endpoints, and
  the domains of Aha, ClickHelp, Couchbase, Datadog, Deputy, Duo, Fibery, Freshdesk, HashiCorp
  Cloud, Hasura, InvoiceOcean, Kanban Tool, LiveAgent, Loggly, Mite, OpenVPN, Sauce Labs,
  SignalWire, Sumo Logic, Tines, User.com and ZulipChat).
- `--verify` checks 45 more services, not only Google API keys: xAI, Groq, OpenRouter, Pinecone,
  Baseten, Braintrust, Fireworks AI, ElevenLabs, LangSmith, NVIDIA, Weights & Biases, Cloudflare,
  Tailscale, Unkey, Kong, Lambda, Infisical, GitBook, Resend, LaunchDarkly, CircleCI, Buildkite,
  Figma, SpectralOps, Supabase, Pagar.me, Paystack, Rootly, SaladCloud, Really Simple Systems,
  Flexport, Webex, Zoho CRM, Loops, Prontuno, Humio, SonarCloud, FlightLabs, Adafruit IO, Apify,
  Bannerbear, Caflou, HubSpot, New Relic and Signable, with the requests of a secrets detector
  database. Each key is sent once, and the answer is added to its description.
- 15 cryptocurrency regexes: Polkadot, Kusama, Stellar, Algorand, Tezos, Zcash (transparent and
  Sapling), Dash, Filecoin, Avalanche and Kaspa addresses, Stellar secret seeds, IPFS CIDs (v0
  and v1) and ENS names. New validators check their checksums: `ss58-polkadot`, `ss58-kusama`,
  `stellar-strkey`, `algorand-address`, `tezos-address`, `zcash-transparent-address`,
  `filecoin-address`, `avalanche-address` and `ipfs-cid` (the CID's multihash).
- 19 ID regexes: IMEI, VIN, ISBN-10, ISSN, ISMN, ISIN, LEI, Aadhaar and PAN (India), CNPJ
  (Brazil, numeric and alphanumeric), DNI and NIE (Spain), NIR (France), ABN (Australia),
  Chinese resident ID numbers, UPU S10 and USPS tracking numbers, and IMDb title and name IDs.
  New validators check their check digits: `isbn-10`, `issn`, `vin`, `isin`, `lei`, `aadhaar`,
  `cnpj`, `nif`, `nir`, `abn`, `china-resident-id`, `upu-s10` and `usps-impb`. The ISBN-13
  regex no longer matches ISMNs (979-0).
- 29 prefixed token regexes: Stripe webhook signing secrets, Amazon Bedrock API keys (long and
  short term), Azure Storage connection strings, Kubernetes bootstrap tokens, five more Doppler
  token types, Netlify, Render, Neon, Supabase (secret and publishable), Vercel, Langfuse,
  Tavily, Firecrawl, Browserbase, E2B, Cerebras, Together AI, Axiom, Honeycomb, Polar and
  Bitwarden Secrets Manager. A new validator, `polar-crc32`, checks Polar's checksum. Doppler
  personal tokens now match 40 to 44 characters, as Doppler documents.
- 28 URI and link regexes. Network: data: URIs with a Base64 payload, Git SSH remotes, mailto:
  and tel: URIs, WebSocket URLs, RTSP, SMB and MQTT URLs with a password, Windows UNC paths, I2P
  addresses, IPFS URLs and JDBC URLs. Social and media: Spotify URIs and URLs, Twitch, TikTok,
  Instagram, Reddit (posts and subreddits), X, Vimeo and SoundCloud links, App Store and Google
  Play app links, Signal group links, and Zoom, Google Meet and Microsoft Teams meeting links.
  The generic URL regex still matches the same links.
- `NOTICE`, with the source and licence of the data pyWhat ships (#303).

### Fixed (since 5.1.0)

- Without boundaries, which is the CLI's default, IPv6 addresses, EC2 instance IDs and routable GitLab
  tokens are no longer cut short (`2001:4860:4860::8888` was found as `2001:4860:4860::`), and
  62-character Kaspa addresses and 18 and 19 digit Solo and Switch cards are found.
- The Azure Cosmos DB Key regex is tagged `Charset Only`: the Base64 of any 64 bytes without
  `+` or `/` matched it, so Ciphey stopped at encoded text. `tests/charset_only.rs` now samples
  Base64 with its `=` padding too (#291).
- File signatures are identified from the contents rather than the file name (#294), and read
  completely (#296).
- Recursive results keep their nested paths (#295), and directory names are literal paths, not
  glob patterns (#297).
- URLs are matched fully, and only the URL itself (#277, #290).
- IPv6: hexadecimal characters (#266), and no false positives in boundaryless mode (#271).
- `--json` output is valid JSON on one line, without progress bars in it (#284).
- API key regexes caught by new tests (#283); Google Client ID (#246); Bitcoin addresses with a
  wrong checksum are filtered out (#285).
- Nano addresses: `v`, which Nano's alphabet doesn't have, no longer matches. The entry is now named
  `Nano (XNO) Wallet Address` and links to a live explorer (#333, by @dhyabi2).

### Data and licences

- `pywhat/Data/file_signatures.json` is derived from Wikipedia and is under CC BY-SA 4.0, not
  MIT; the crate's licence is `MIT AND CC-BY-SA-4.0`. NOTICE and docs/data-sources.md give the
  source and licence of every data file (#302, #303).
