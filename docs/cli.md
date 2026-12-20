# The `what` command

`cargo install pywhat` installs `what` and `pywhat`: pyWhat's command line, with the options,
defaults, help, error messages and exit codes of pyWhat 5's click CLI (`what --help`), and the same
output. `pywhat::cli::main(std::env::args_os())` runs it and returns the exit code. Both binaries
do just that. The `pywhat` and `what` commands of the Python package run it too
(`pywhat._pywhat.main`, through `pywhat::cli::main_python`), and so does `python -m pywhat`. It is
the crate's `cli` feature, and `--verify` is its `verify` feature (both are default features, and
add nothing on wasm32). Until 6.0 (#291), the Python package had its own CLI on click and rich;
"the Python CLI" below is that one.

- The arguments are parsed the way click parses them: `-br`, `-db` and the other options with
  several letters after one `-`, clusters such as `-ok name`, `--top=5`, `--` before inputs that
  start with `-`, and unknown options are inputs (`what -1606586780` searches `-1606586780`).
- Raw output, custom `--format` strings, `--json`, `--stream` (with `--json`: a JSON object per
  line, without `"Fragment"`) and `Nothing found!` are byte for byte what the Python CLI prints.
  `--format pretty` has the same cells, in a table that comfy-table draws.
- Colours (bold `#D7AFFF` labels) only on a terminal, without colours if `NO_COLOR` is set.
  Progress bars follow the Python CLI's rules: only on a terminal, after half a second, on stderr
  if stdout is a file, never into a pipe, and `--no-progress` turns them off.
- `--verify` sends each Google API key to Google once, like `GoogleAPIKeyVerifier`, with the same
  messages. It reads Google's answer as Python's `json.loads()` does, and connects like
  `urlopen(..., timeout=10)`: 10 s to connect and for every read, redirects (301, 302, 303 and 307)
  followed, and the common network errors described the same way (`timed out`, `<urlopen error
  [Errno 111] Connection refused>`). It trusts the operating system's root certificates, as Python
  does (rustls-platform-verifier), and has no list of its own. The verifier is `pywhat::cli::verify::GoogleApiKeyVerifier`, a
  `Processor` whose `with_http` takes the HTTP call, so that tests don't send anything.
  `pywhat::cli::verify::KeyVerifier` does the same for the 45 other services in
  `verify::SERVICES` (xAI, Groq, OpenRouter, Pinecone, ElevenLabs, Cloudflare, CircleCI, Figma,
  Supabase, ...), with the requests of a secrets detector database: a 2xx status is valid, 401
  and 403 invalid (some services treat 403 as valid), anything else unknown. A service that
  needs a domain, an account or a second key is not verified.
- `--interactive` runs the interactive mode of `src/cli/interactive.rs` and `src/cli/query.rs`,
  a port of the Python package's `pywhat/interactive.py`: the same commands, searches, error messages, paging and
  output, with the options of the command line (`--rarity`, `--include` and `--exclude` are the
  search to start with). It prints what the Python version printed, including rich's wrapping
  of its messages at the width of the terminal and its columns of tags.
  - On a terminal (stdin and stdout), rustyline reads the lines, with a history of the session
    and Tab completion of commands, search keys, tags and names, rarities and paths. Only
    whitespace separates words, as the Python version set readline up, so that
    `include:"Bug Bo` is completed as a whole. Tab completes the longest common prefix of the
    matches, and the next Tab lists them (readline wanted one more Tab when the first one had
    added to the line).
  - Without a terminal, the prompt is written to stdout and the lines are read from stdin (ending
    with `\n`, `\r\n` or `\r`), as Python's `input()` does: `printf 'tags\n' | what --interactive
    file` works.
  - Ctrl-C cancels the line, or the command that runs, without leaving interactive mode: a load
    stops before its next regex search, and what was loaded before is kept. Ctrl-D, `quit`,
    `exit` and the end of stdin leave it.

## Differences from the Python CLI

- The matched text and the file names are printed as they are. The Python CLI takes them for rich
  markup and emoji codes: `pywhat 'thm{[bold]x[/bold]}'` prints `thm{x}`, and `pywhat 'thm{[/x]}'`
  crashes with a `MarkupError` (#291, Python bug 4). The markup in the data files (some
  descriptions) and in `--format` strings is rendered as rich renders it. A `--format` string with
  a closing tag that closes nothing (`[/b]%m`) prints nothing and exits with 1 in both; Rust says
  why on stderr (`Error: closing tag '[/b]' at position 0 doesn't match any open tag`), where
  Python shows a traceback. Emoji codes such as `:smile:` in a `--format` string are printed as
  they are, where rich prints the emoji.
- In `--format pretty`, a tab in a file name is shown expanded on one line; rich counts it as 0
  columns wide when it sizes the column, and then wraps the cell.
- The width of the terminal (or `COLUMNS`) only changes the table of `--format pretty` and the
  help. rich also wraps the lines that pyWhat doesn't print with `soft_wrap` (the tags of `--tags`,
  `Nothing found!`, the file lines above the table) when they are wider than the terminal, removes
  spaces at the end of lines that are wider than it, and prints nothing at all with `COLUMNS=0`.
  These are the wrapping problems of #291's Python bug 3, which Rust doesn't have.
- On a terminal, the colours of raw and custom output are written as rich writes them, for the same
  `TERM`, `COLORTERM` and `NO_COLOR`. The table has comfy-table's escape sequences; rich gives the
  links in the data's markup a random `id`, and colours the numbers of the tags of `--tags`
  separately.
- `-v` prints the version of the crate.
- Directories are searched in the order of their names, where Python takes the order of the file
  system (#291, Python bug 5). A file that can't be read is skipped and reported on stderr, with
  exit code 1, where Python stops with a traceback.
- The output is always UTF-8. Where stdout's encoding can't encode a character (output redirected
  to a file on Windows, or `PYTHONIOENCODING=latin-1`), Python writes an escape such as `\u20bf`.
  Arguments and the names of files in directories that aren't valid UTF-8 get U+FFFD for the
  invalid bytes, where Python keeps them as surrogate escapes (`\udcff`).
- Ctrl-C ends the command at once (exit code 130), and can leave the last line of the progress
  bars on the terminal; Python prints `Aborted!` and exits with 1.
- Without arguments, `what` reads stdin, as `pywhat` does; `python -m pywhat` shows the help.
- Interactive mode completes with Tab on Windows too, where Python had no readline. A tag in the
  columns of `tags` that is wider than the terminal stays on one line, where rich wraps it inside
  its column. Ctrl-C doesn't stop the printing of a search's matches once it has started, and
  does nothing at the prompt when stdin is not a terminal; in Python both raised
  `KeyboardInterrupt`, which cancelled the command or the line.

## Tests

`tests/cli.rs` (and `tests/cli/`) runs the `what` binary: the cases of the Python CLI's test file
`tests/test_click.py`, ported (#319), the argument parser, the output formats and interactive
mode. Until the Python CLI was removed, `scripts/parity_cli.py` also compared the stdout, stderr
and exit codes of 299 command lines with it on every pull request: 289 were the same, and the 10
others are the differences above.

## Measurements

`hyperfine -N` (hyperfine 2.0.0), with 5 runs for the big file and 10 for the others, on a shared
64-core machine with a load average of 61 to 83, JSON to `/dev/null`. `target/bench.txt` is the
4.2 MB text that `python scripts/bench_corpus.py` wrote then (see [rust.md](rust.md#measurements);
`cargo xtask bench-corpus` writes it now, from the Rust tests instead of the Python ones):

| | `what` (Rust) | `pywhat` (Python 3.10) |
|---|---|---|
| `--json --no-progress target/bench.txt` | 3.05 s wall, 3.64 s user, 366 MiB | 22.87 s wall, 21.72 s user, 632 MiB |
| `--json --no-progress fixtures/file` | 0.14 s wall | 0.36 s wall |
| `--no-progress 'THM{a}'` | 0.12 s wall | 0.30 s wall |

Both print the same 296,955,554 bytes for `target/bench.txt` (`cmp`).
