//! Interactive mode, `what --interactive` (issue #233), a port of `pywhat/interactive.py`:
//! the input is identified once, with every regex, and the matches are kept in memory. They
//! can then be searched as often as needed without scanning the input again, with searches
//! such as
//!
//! ```text
//! location:"/", include:"Bug Bounty", exclude:"Credit Card", rarity:"0.1:0.6"
//! ```
//!
//! It prints what the Python version prints, which was a `cmd.Cmd` shell with rich's
//! console: on a terminal, lines are read with rustyline, with history and Tab completion
//! like readline's; otherwise they are read from stdin after the prompt.

use super::output::Printer;
use super::progress;
use super::python;
use super::query::{complete_query, readline_matches, Query, QueryError};
use super::style::{is_dumb, Colors, Text, DIM, ERROR};
use super::{Environment, Streams};
use crate::files::{group_by_location, Identified, InputOptions, Progress};
use crate::identify::Match;
use crate::ranking::{select, Key, Top};
use crate::Identifier;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(crate) const PROMPT: &str = "pywhat> ";
pub(crate) const NOTHING_LOADED: &str =
    "Nothing is loaded yet, use 'load FILE, DIRECTORY or TEXT'.";
const NO_MORE: &str = "No more matches.";

/// "There are 157 results, would you like to only show the top 10?": without 'top', the
/// shell suggests showing the `SUGGESTED_TOP` most likely matches when a search finds more
/// than `SUGGEST_TOP_AFTER` of them.
const SUGGESTED_TOP: usize = 10;
const SUGGEST_TOP_AFTER: usize = 20;

/// The commands, in the order of `cmd.Cmd.get_names()`.
const COMMANDS: [&str; 11] = [
    "clear", "exclude", "exit", "help", "include", "load", "more", "quit", "search", "tags", "top",
];

/// What 'help' prints: `cmd.Cmd.do_help()` without an argument.
const HELP: &str = "
Documented commands (type help <topic>):
========================================
clear  exclude  exit  help  include  load  more  quit  search  tags  top

";

/// The help of a command, 'help COMMAND'.
fn command_help(command: &str) -> Option<&'static str> {
    Some(match command {
        "load" => {
            "load FILE, DIRECTORY or TEXT

Identify everything in the input and keep the matches in memory, to
search through them without scanning the input again. Replaces what
was loaded before."
        }
        "search" => {
            r#"search [SEARCH]

Show the loaded matches that the search finds. A line that is not a
command is a search too, and 'search' alone shows the current search
again. Every part of a search has to match:

    location:PATH       the path of the file contains PATH
    include:TAG[,TAG]   the match has at least one of the tags
    exclude:TAG[,TAG]   the match has none of the tags
    rarity:MIN:MAX      the rarity is in the range (0.1:1 by default).
                        0.1 - 0.6, 0.5: and :0.5 work too, and a single
                        number such as 0.5 is that exact rarity.
    TEXT                the matched text or a name of the regex
                        contains TEXT

The names of the regexes work like tags, e.g. include:"BTC Wallet".
Run 'pywhat --names' to see them with their alternative names.

Values with spaces need quotes, parts can be separated with commas:

    location:"/", include:"Bug Bounty", exclude:"Credit Card", rarity:"0.1:0.6"

Press Tab to complete search keys, tags, names, rarities and locations.
After 'top N', a search shows its N most likely matches."#
        }
        "include" => {
            r#"include TAG[,TAG...]

Narrow the current search down to the matches with at least one of
the tags, by adding include:"TAG[,TAG...]" to it. The names of the
regexes work like tags, e.g. 'include BTC Wallet,ETH Wallet'."#
        }
        "exclude" => {
            r#"exclude TAG[,TAG...]

Remove the matches with any of the tags from the current search, by
adding exclude:"TAG[,TAG...]" to it. The names of the regexes work
like tags."#
        }
        "tags" => {
            "tags

Show the tags of the matches that the current search finds, with the
number of matches for each tag. Use 'include TAG' or 'exclude TAG' to
narrow the search down."
        }
        "top" => {
            "top [N, N% or all]

Only show the N most likely matches of a search, then 'more' shows
the next N. 'top 5%' shows the most likely 5 percent of the matches,
and 'top all' all of them in the order they were found, as pyWhat
does by default. 'top' alone tells how many matches are shown.

The most likely matches have the highest rarity, but fragments of a
longer word or match, which boundaryless mode finds, are less likely
unless their rarity is 1. They are shown first, unless pyWhat was
started with --key to sort them."
        }
        "more" => {
            "more

Show the next most likely matches of the search, after 'top N' showed
the N most likely ones."
        }
        "clear" => {
            "clear

Go back to the search that pyWhat started with (the one of the
--rarity, --include and --exclude options) and show its matches."
        }
        "quit" | "exit" => {
            "quit

Leave interactive mode. 'exit' and Ctrl+D work too."
        }
        "help" => {
            "help [COMMAND]

Show the commands, or the help of a command."
        }
        _ => return None,
    })
}

/// The options of interactive mode, which are the ones of the command line.
pub(crate) struct Options {
    /// The search to start with, the one of --rarity, --include and --exclude.
    pub(crate) query: String,
    /// Identifies the input with every regex (the search filters the matches), with the
    /// boundaryless mode and the processors of the options.
    pub(crate) identifier: Identifier,
    pub(crate) input_options: InputOptions,
    pub(crate) key: Key,
    pub(crate) reverse: bool,
    /// How many of the most likely matches a search shows at a time, if --top is given.
    pub(crate) top: Option<Top>,
    pub(crate) json: bool,
    pub(crate) format: Option<String>,
    pub(crate) print_tags: bool,
    /// Progress bars while input is loaded, on a terminal.
    pub(crate) progress: bool,
}

/// Shows the progress of a load: the progress bars, or what a test records.
pub(crate) trait LoadProgress: Sync {
    fn update(&self, progress: Progress<'_>);
    fn finish(self: Box<Self>);
}

impl LoadProgress for progress::Bars {
    fn update(&self, progress: Progress<'_>) {
        progress::Bars::update(self, progress);
    }

    fn finish(self: Box<Self>) {
        progress::Bars::finish(*self);
    }
}

/// Starts showing the progress of a load, if it is shown.
pub(crate) type ProgressBars = Box<dyn Fn() -> Option<Box<dyn LoadProgress>>>;

/// Where the shell prints: like rich's console, and `self.stdout` of `cmd.Cmd`.
struct Console<W> {
    out: W,
    colors: Colors,
    /// The width of the terminal, for the table of `--format pretty` and the columns of tags.
    width: usize,
}

impl<W: Write> Console<W> {
    /// `console.print(text)`: wrapped at the width of the console.
    fn print(&mut self, text: &Text) -> io::Result<()> {
        let wrapped = text.wrapped(self.width);
        self.print_soft_wrapped(&wrapped)
    }

    /// `console.print(text, soft_wrap=True)`: the lines as they are, which the terminal
    /// wraps.
    fn print_soft_wrapped(&mut self, text: &Text) -> io::Result<()> {
        self.printer().print(text)
    }

    fn print_plain(&mut self, text: &str) -> io::Result<()> {
        let mut plain = Text::new();
        plain.plain(text);
        self.print(&plain)
    }

    /// `console.print()`: an empty line.
    fn newline(&mut self) -> io::Result<()> {
        self.out.write_all(b"\n")
    }

    /// `self.stdout.write(text)`.
    fn write(&mut self, text: &str) -> io::Result<()> {
        self.out.write_all(text.as_bytes())
    }

    fn printer(&mut self) -> Printer<'_> {
        Printer {
            out: &mut self.out,
            colors: self.colors,
        }
    }
}

/// What reading a line gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
    Text(String),
    /// Ctrl-C: the line is cancelled.
    Interrupted,
    /// The end of the input, or Ctrl-D.
    Eof,
}

/// Reads the commands, after the prompt.
pub(crate) trait LineReader {
    /// Shows `prompt` (on `out` unless it is a terminal) and reads a line.
    fn read_line(&mut self, prompt: &str, out: &mut dyn Write) -> io::Result<Line>;

    /// Whether the line editor goes to the next line itself on Ctrl-C and Ctrl-D, where
    /// Python prints the line break.
    fn ends_lines(&self) -> bool {
        false
    }

    /// What Tab completes, which changes with what is loaded.
    fn set_completion(&mut self, _: Completion) {}
}

/// Reads lines from a stream, as Python's `input()` does without a terminal: the prompt is
/// written to stdout, and lines end with `\n`, `\r\n` or `\r` (universal newlines).
pub(crate) struct PlainReader<R> {
    input: R,
}

impl<R: BufRead> PlainReader<R> {
    pub(crate) fn new(input: R) -> Self {
        PlainReader { input }
    }

    fn fill(&mut self) -> io::Result<&[u8]> {
        loop {
            match self.input.fill_buf() {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
                Ok(_) => break,
            }
        }
        self.input.fill_buf()
    }
}

impl<R: BufRead> LineReader for PlainReader<R> {
    fn read_line(&mut self, prompt: &str, out: &mut dyn Write) -> io::Result<Line> {
        out.write_all(prompt.as_bytes())?;
        out.flush()?;
        let mut line = Vec::new();
        loop {
            let buffer = self.fill()?;
            if buffer.is_empty() {
                break;
            }
            match buffer.iter().position(|&b| b == b'\n' || b == b'\r') {
                Some(end) => {
                    line.extend_from_slice(&buffer[..end]);
                    let carriage_return = buffer[end] == b'\r';
                    self.input.consume(end + 1);
                    if carriage_return && self.fill()?.first() == Some(&b'\n') {
                        self.input.consume(1);
                    }
                    return Ok(Line::Text(String::from_utf8_lossy(&line).into_owned()));
                }
                None => {
                    line.extend_from_slice(buffer);
                    let length = buffer.len();
                    self.input.consume(length);
                }
            }
        }
        if line.is_empty() {
            Ok(Line::Eof)
        } else {
            Ok(Line::Text(String::from_utf8_lossy(&line).into_owned()))
        }
    }
}

/// `_count_matches()`.
fn count_matches(number: usize) -> String {
    if number == 1 {
        "1 match".to_string()
    } else {
        format!("{number} matches")
    }
}

/// `str(Decimal(number))` of the number of a percentage, as [`Top::parse`] gives it:
/// digits with an optional decimal point. Python shows `.5%` as `0.5%`, and very small
/// numbers in scientific notation (`1E-7%`).
fn decimal_text(number: &str) -> String {
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_start_matches('0');
    let digits = if significant.is_empty() {
        "0"
    } else {
        significant
    };
    let exponent = -(fraction.len() as i64);
    let adjusted = exponent + digits.len() as i64 - 1;
    if adjusted >= -6 {
        if exponent == 0 {
            return digits.to_string();
        }
        let point = digits.len() as i64 + exponent;
        if point > 0 {
            let point = point as usize;
            return format!("{}.{}", &digits[..point], &digits[point..]);
        }
        return format!("0.{}{digits}", "0".repeat((-point) as usize));
    }
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    format!("{first}{rest}E{adjusted}")
}

/// `str(error)` of Python's `OSError` for a file: `[Errno 13] Permission denied:
/// 'secret.txt'`.
fn os_error(path: &Path, error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(code) => {
            let message = error.to_string();
            let suffix = format!(" (os error {code})");
            let message = message.strip_suffix(&suffix).unwrap_or(&message);
            format!(
                "[Errno {code}] {message}: {}",
                python::repr(&path.to_string_lossy())
            )
        }
        None => error.to_string(),
    }
}

/// `_SEARCH_LINE.match(line)`: the line starts with `key:`, so it is a search even if the
/// key is a command (`include:"Bug Bounty"`).
fn is_search_line(line: &str) -> bool {
    let rest = python::lstrip(line);
    let letters = rest.len()
        - rest
            .trim_start_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    letters > 0 && rest[letters..].starts_with(':')
}

/// The command, its argument and the line, stripped, as `cmd.Cmd.parseline()` and the
/// shell's version of it give them. No command (`None`) for an empty line, or one that
/// starts with `!`.
fn parseline(line: &str) -> (Option<String>, String, String) {
    if is_search_line(line) {
        let line = python::strip(line).to_string();
        return (Some("search".to_string()), line.clone(), line);
    }
    let mut line = python::strip(line).to_string();
    if line.is_empty() || line.starts_with('!') {
        return (None, String::new(), line);
    }
    if let Some(rest) = line.strip_prefix('?') {
        line = format!("help {rest}");
    }
    let end = line
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(line.len());
    let command = line[..end].to_string();
    let arg = python::strip(&line[end..]).to_string();
    (Some(command), arg, line)
}

/// `_argument_start()`: where the argument starts in a command line such as `load file`.
fn argument_start(line: &str) -> usize {
    let rest = match python::lstrip(line).split(python::is_space).next() {
        Some(word) if !word.is_empty() => line.get(word.len()..).unwrap_or(""),
        _ => "",
    };
    line.len() - python::lstrip(rest).len()
}

/// The paths that start with `typed`, like `glob.glob(glob.escape(typed) + "*")`: in the
/// directory of `typed`, without the hidden files unless `typed` names one, joined with
/// the directory, and with a separator after the directories.
fn paths_starting_with(typed: &str) -> Vec<String> {
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    // os.path.split()
    let (directory, name) = match typed.rfind(separators) {
        Some(index) => {
            let head = &typed[..=index];
            let trimmed = head.trim_end_matches(separators);
            (
                if trimmed.is_empty() { head } else { trimmed },
                &typed[index + 1..],
            )
        }
        None => ("", typed),
    };
    let entries = match std::fs::read_dir(if directory.is_empty() {
        Path::new(".")
    } else {
        Path::new(directory)
    }) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let fold = |text: &str| {
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text.to_string()
        }
    };
    let prefix = fold(name);
    let mut paths: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|entry| {
            (name.starts_with('.') || !entry.starts_with('.')) && fold(entry).starts_with(&prefix)
        })
        .map(|entry| {
            // os.path.join()
            let path = if directory.is_empty() {
                entry
            } else if directory.ends_with(separators) {
                format!("{directory}{entry}")
            } else {
                format!("{directory}{MAIN_SEPARATOR}{entry}")
            };
            if Path::new(&path).is_dir() {
                format!("{path}{MAIN_SEPARATOR}")
            } else {
                path
            }
        })
        .collect();
    paths.sort();
    paths
}

/// What Tab completes, from what is loaded: the methods of `InteractiveShell` that
/// complete, and `cmd.Cmd.complete()`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Completion {
    /// The tags of the loaded matches and the names of their regexes (all of them if
    /// nothing is loaded), what include and exclude complete.
    tags_and_names: Vec<String>,
    /// The rarities of the loaded matches.
    rarities: Vec<f64>,
    /// The locations of the loaded matches.
    locations: Vec<String>,
}

impl Completion {
    /// `_complete_search()`.
    fn search_at(
        &self,
        line: &str,
        query_start: usize,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        let before = line.get(query_start..endidx).unwrap_or("");
        let (start, completions) = complete_query(
            before,
            &self.tags_and_names,
            &self.rarities,
            &self.locations,
        );
        readline_matches(line, begidx, query_start + start, completions)
    }

    /// `completenames()`: the first word is a command or the start of a search.
    pub(crate) fn completenames(&self, text: &str, _: &str, _: usize, _: usize) -> Vec<String> {
        let mut found: Vec<String> = COMMANDS
            .iter()
            .filter(|command| command.starts_with(text))
            .map(|command| command.to_string())
            .collect();
        found.extend(self.search_at(text, 0, 0, text.len()));
        found
    }

    /// `complete_help()`: the commands only.
    pub(crate) fn complete_help(
        &self,
        text: &str,
        line: &str,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        let mut found: Vec<String> = self
            .completenames(text, line, begidx, endidx)
            .into_iter()
            .filter(|name| !name.contains(':'))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// `completedefault()`: a search that does not start with a search key, e.g.
    /// `bitcoin rar`. The commands without a complete_ method have no arguments.
    pub(crate) fn completedefault(
        &self,
        _: &str,
        line: &str,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        if let (Some(command), _, _) = parseline(line) {
            if COMMANDS.contains(&command.as_str()) || command == "EOF" {
                return Vec::new();
            }
        }
        self.search_at(line, 0, begidx, endidx)
    }

    /// `complete_search()`; searches such as `include:"Bug` come here too.
    pub(crate) fn complete_search(
        &self,
        _: &str,
        line: &str,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        let query_start = if is_search_line(line) {
            0
        } else {
            argument_start(line)
        };
        self.search_at(line, query_start, begidx, endidx)
    }

    /// `complete_include()` and `complete_exclude()`: the tag after the last comma, if there
    /// is one that is not in a name such as "EUI-48 Identifier (Ethernet, ...".
    pub(crate) fn complete_include(
        &self,
        _: &str,
        line: &str,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        let typed = line.get(..endidx).unwrap_or(line);
        let last = crate::filter::split_tags(typed).pop().unwrap_or_default();
        let mut start = argument_start(typed).max(typed.len() - last.len());
        start += typed[start..].len() - python::lstrip(&typed[start..]).len();
        let prefix = typed[start..].to_lowercase();
        let found = self
            .tags_and_names
            .iter()
            .filter(|tag| tag.to_lowercase().starts_with(&prefix))
            .cloned()
            .collect();
        readline_matches(line, begidx, start, found)
    }

    /// `complete_top()`.
    pub(crate) fn complete_top(&self, text: &str, _: &str, _: usize, _: usize) -> Vec<String> {
        let text = text.to_lowercase();
        [
            SUGGESTED_TOP.to_string(),
            "5%".to_string(),
            "all".to_string(),
        ]
        .into_iter()
        .filter(|value| value.starts_with(&text))
        .collect()
    }

    /// `complete_load()`: paths.
    pub(crate) fn complete_load(
        &self,
        _: &str,
        line: &str,
        begidx: usize,
        endidx: usize,
    ) -> Vec<String> {
        let typed = line.get(..endidx).unwrap_or(line);
        let start = argument_start(typed);
        readline_matches(line, begidx, start, paths_starting_with(&typed[start..]))
    }

    /// What Tab completes at `pos` in `line`, like `cmd.Cmd.complete()` with readline,
    /// whose words are only separated by whitespace (the shell's completer delimiters): the
    /// start of the text that the matches replace, and the matches.
    pub(crate) fn complete(&self, original: &str, pos: usize) -> (usize, Vec<String>) {
        let pos = (0..=pos.min(original.len()))
            .rev()
            .find(|&index| original.is_char_boundary(index))
            .unwrap_or(0);
        let word_start = original[..pos]
            .rfind([' ', '\t', '\n'])
            .map_or(0, |index| index + 1);
        let text = &original[word_start..pos];
        let line = python::lstrip(original);
        let stripped = original.len() - line.len();
        let (begidx, endidx) = (
            word_start.saturating_sub(stripped),
            pos.saturating_sub(stripped),
        );
        let matches = if begidx > 0 {
            match parseline(line).0.as_deref() {
                None => Vec::new(),
                Some("search") => self.complete_search(text, line, begidx, endidx),
                Some("include" | "exclude") => self.complete_include(text, line, begidx, endidx),
                Some("top") => self.complete_top(text, line, begidx, endidx),
                Some("load") => self.complete_load(text, line, begidx, endidx),
                Some("help") => self.complete_help(text, line, begidx, endidx),
                Some(_) => self.completedefault(text, line, begidx, endidx),
            }
        } else {
            self.completenames(text, line, begidx, endidx)
        };
        (word_start, matches)
    }
}

/// The lines of rich's `Columns(cells, padding=(0, 3), column_first=True)`, for a terminal
/// `width` characters wide: as many columns as fit, filled from top to bottom, 3 spaces
/// apart, every cell as wide as its column. A cell wider than the terminal isn't wrapped.
fn columns(cells: &[Text], width: usize) -> Vec<Text> {
    const PADDING: usize = 3;
    let count = cells.len();
    if count == 0 {
        return Vec::new();
    }
    let lengths: Vec<usize> = cells
        .iter()
        .map(|cell| cell.to_plain().chars().count())
        .collect();
    // rich measures a cell as at most as wide as the terminal
    let widths: Vec<usize> = lengths.iter().map(|&length| length.min(width)).collect();
    // The cells, row after row, for `columns` columns: None where a row ends early
    let order = |columns: usize| -> Vec<Option<usize>> {
        let mut lengths = vec![count / columns; columns];
        for length in lengths.iter_mut().take(count % columns) {
            *length += 1;
        }
        let rows = count.div_ceil(columns);
        let mut grid = vec![vec![None; columns]; rows];
        let (mut row, mut column) = (0, 0);
        for index in 0..count {
            grid[row][column] = Some(index);
            lengths[column] -= 1;
            if lengths[column] > 0 {
                row += 1;
            } else {
                column += 1;
                row = 0;
            }
        }
        let mut cells: Vec<Option<usize>> = grid
            .into_iter()
            .flatten()
            .take_while(Option::is_some)
            .collect();
        if !count.is_multiple_of(columns) {
            cells.extend(std::iter::repeat_n(None, columns - count % columns));
        }
        cells
    };
    let mut columns = count;
    while columns > 1 {
        let mut column_widths: Vec<usize> = Vec::new();
        let mut column = 0;
        let mut fits = true;
        for cell in order(columns) {
            if column == column_widths.len() {
                column_widths.push(0);
            }
            column_widths[column] =
                column_widths[column].max(cell.map_or(0, |index| widths[index]));
            let total = column_widths.iter().sum::<usize>() + PADDING * (column_widths.len() - 1);
            if total > width {
                columns = (column_widths.len() - 1).max(1);
                fits = false;
                break;
            }
            column = (column + 1) % columns;
        }
        if fits {
            break;
        }
    }
    let layout = order(columns);
    let mut column_widths = vec![0; columns];
    for (position, cell) in layout.iter().enumerate() {
        let column = position % columns;
        column_widths[column] = column_widths[column].max(cell.map_or(0, |index| widths[index]));
    }
    layout
        .chunks(columns)
        .map(|row| {
            let mut line = Text::new();
            for (column, cell) in row.iter().enumerate() {
                let used = match cell {
                    Some(index) => {
                        line.append(cells[*index].clone());
                        lengths[*index]
                    }
                    None => 0,
                };
                // Padding between the columns, not after the last one
                let mut padding = column_widths[column].saturating_sub(used);
                if column + 1 < columns {
                    padding += PADDING;
                }
                line.plain(&" ".repeat(padding));
            }
            line
        })
        .collect()
}

/// The intro: "pyWhat interactive mode. Type 'help' ...".
fn intro() -> Text {
    let mut text = Text::new();
    text.label("pyWhat interactive mode").plain(
        ". Type 'help' for the commands, 'help search' for the search syntax and 'quit' to \
         leave.",
    );
    text
}

/// pyWhat's interactive mode (`InteractiveShell`): load input into memory, then search
/// through the matches. [`Shell::start`] loads the input, [`Shell::cmdloop`] reads the
/// commands.
pub(crate) struct Shell<W> {
    console: Console<W>,
    initial_query: Query,
    query: Query,
    identifier: Identifier,
    input_options: InputOptions,
    key: Key,
    reverse: bool,
    /// None until 'top' (or --top) chooses how many matches to show.
    top: Option<Top>,
    json: bool,
    format: Option<String>,
    print_tags: bool,
    bars: ProgressBars,
    /// What is loaded: the file, directory or text, or several of them.
    input: Option<Vec<String>>,
    /// The loaded matches, with their locations.
    matches: Vec<(String, Match)>,
    signatures: Vec<(String, &'static Map<String, Value>)>,
    /// How many of the most likely matches of the search have been shown.
    shown: usize,
    suggested_top: bool,
    /// Set by Ctrl-C while a command runs; a load stops when it is set.
    interrupted: Arc<AtomicBool>,
    /// How many times input was loaded, to update the completion.
    loads: usize,
}

impl<W: Write> Shell<W> {
    /// A shell that prints to `out`, in `colors`, for a terminal `width` characters wide.
    /// `bars` shows the progress of loads. Fails if the search of the options is invalid.
    pub(crate) fn new(
        options: Options,
        out: W,
        colors: Colors,
        width: usize,
        bars: ProgressBars,
        interrupted: Arc<AtomicBool>,
    ) -> Result<Shell<W>, QueryError> {
        let query = Query::parse(&options.query)?;
        Ok(Shell {
            console: Console { out, colors, width },
            initial_query: query.clone(),
            query,
            identifier: options.identifier,
            input_options: options.input_options,
            key: options.key,
            reverse: options.reverse,
            top: options.top,
            json: options.json,
            format: options.format,
            print_tags: options.print_tags,
            bars,
            input: None,
            matches: Vec::new(),
            signatures: Vec::new(),
            shown: 0,
            suggested_top: false,
            interrupted,
            loads: 0,
        })
    }

    /// The first part of `run()`: the intro, and `inputs` loaded if there are any.
    pub(crate) fn start(&mut self, inputs: Option<Vec<String>>) -> io::Result<()> {
        self.console.print(&intro())?;
        match inputs {
            None => self.console.print_plain(NOTHING_LOADED),
            Some(inputs) => self.load(inputs),
        }
    }

    /// `cmdloop()`: reads and runs commands until 'quit', 'exit' or the end of the input.
    /// Ctrl-C cancels the line or the command (e.g. a long load), it doesn't leave
    /// interactive mode.
    pub(crate) fn cmdloop(&mut self, reader: &mut dyn LineReader) -> io::Result<()> {
        let mut completion_of = None;
        loop {
            if completion_of != Some(self.loads) {
                reader.set_completion(self.completion());
                completion_of = Some(self.loads);
            }
            match reader.read_line(PROMPT, &mut self.console.out)? {
                Line::Text(line) => {
                    self.interrupted.store(false, Ordering::SeqCst);
                    let stop = self.onecmd(&line)?;
                    if self.interrupted.swap(false, Ordering::SeqCst) {
                        self.console.newline()?;
                    }
                    if stop {
                        return self.console.out.flush();
                    }
                }
                Line::Interrupted => {
                    if !reader.ends_lines() {
                        self.console.newline()?;
                    }
                }
                // do_EOF()
                Line::Eof => {
                    if !reader.ends_lines() {
                        self.console.newline()?;
                    }
                    return self.console.out.flush();
                }
            }
        }
    }

    /// `onecmd()`: runs a line, returns whether to stop.
    fn onecmd(&mut self, line: &str) -> io::Result<bool> {
        let (command, arg, line) = parseline(line);
        if line.is_empty() {
            // emptyline() doesn't repeat the last command
            return Ok(false);
        }
        match command.as_deref() {
            Some("load") => self.do_load(&arg)?,
            Some("search") => self.do_search(&arg)?,
            Some(key @ ("include" | "exclude")) => self.add_to_search(key, &arg)?,
            Some("tags") => self.do_tags()?,
            Some("top") => self.do_top(&arg)?,
            Some("more") => self.do_more()?,
            Some("clear") => self.do_clear()?,
            Some("quit" | "exit") => return Ok(true),
            Some("EOF") => {
                self.console.newline()?;
                return Ok(true);
            }
            Some("help") => self.do_help(&arg)?,
            // default(): a line that is not a command is a search
            _ => self.do_search(&line)?,
        }
        Ok(false)
    }

    /// What Tab completes now.
    pub(crate) fn completion(&self) -> Completion {
        let mut names: Vec<String> = Vec::new();
        let mut tags: Vec<String> = Vec::new();
        for (_, found) in &self.matches {
            names.extend(found.regex.names().map(str::to_string));
            tags.extend(found.tags.iter().cloned());
        }
        if names.is_empty() {
            names = crate::regexes()
                .iter()
                .flat_map(|entry| entry.names().map(str::to_string))
                .collect();
        }
        // A name that is a tag too is only completed once, as the tag
        let mut values: HashMap<String, String> = HashMap::new();
        for name in names {
            values.entry(name.to_lowercase()).or_insert(name);
        }
        for tag in self.tags() {
            values.insert(tag.to_lowercase(), tag);
        }
        let mut tags_and_names: Vec<String> = values.into_values().collect();
        tags_and_names.sort_by_cached_key(|value| value.to_lowercase());
        Completion {
            tags_and_names,
            rarities: self.matches.iter().map(|(_, found)| found.rarity).collect(),
            locations: self
                .matches
                .iter()
                .map(|(location, _)| location.clone())
                .collect(),
        }
    }

    /// `_tags()`: the tags of the loaded matches, all tags if there are none.
    fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self
            .matches
            .iter()
            .flat_map(|(_, found)| found.tags.iter().cloned())
            .collect();
        if tags.is_empty() {
            tags = crate::tags().into_iter().map(str::to_string).collect();
        }
        tags.sort();
        tags.dedup();
        tags.sort_by_cached_key(|tag| tag.to_lowercase());
        tags
    }

    /// `load()`: identifies everything in the inputs and keeps it in memory.
    fn load(&mut self, inputs: Vec<String>) -> io::Result<()> {
        self.console.out.flush()?;
        let bars = (self.bars)();
        let failed = AtomicBool::new(false);
        let interrupted = Arc::clone(&self.interrupted);
        let stop = || failed.load(Ordering::SeqCst) || interrupted.load(Ordering::SeqCst);
        let mut identified = Identified::default();
        let mut failure: Option<String> = None;
        {
            let update = |progress: Progress<'_>| {
                if let Some(bars) = &bars {
                    bars.update(progress);
                }
            };
            let progress: Option<&(dyn Fn(Progress<'_>) + Sync)> =
                bars.as_ref().map(|_| &update as _);
            self.identifier.iter_identify_until(
                &inputs,
                self.input_options,
                &mut |found| {
                    super::collect(&mut identified, found);
                    !stop()
                },
                &mut |_, path, error| {
                    // Python stops at the first file that can't be read
                    if failure.is_none() {
                        failure = Some(os_error(path, &error));
                    }
                    failed.store(true, Ordering::SeqCst);
                },
                progress,
                &stop,
            );
        }
        if let Some(bars) = bars {
            bars.finish();
        }
        if self.interrupted.load(Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(error) = failure {
            let name = if inputs.len() == 1 {
                format!("'{}'", inputs[0])
            } else {
                format!("the {} inputs", inputs.len())
            };
            return self.error(&format!("Could not load {name}: {error}"));
        }
        self.signatures = identified.signatures;
        self.matches = identified
            .regexes
            .into_iter()
            .flat_map(|(location, matches)| {
                matches
                    .into_iter()
                    .map(move |found| (location.clone(), found))
            })
            .collect();
        self.shown = 0;
        self.loads += 1;
        let only_text = self.input_options.only_text;
        let source = if inputs.len() != 1 {
            format!("{} inputs", inputs.len())
        } else if !only_text && Path::new(&inputs[0]).is_dir() {
            format!("directory '{}'", inputs[0])
        } else if !only_text && Path::new(&inputs[0]).is_file() {
            format!("file '{}'", inputs[0])
        } else {
            "the text".to_string()
        };
        self.input = Some(inputs);
        self.console.print_plain(&format!(
            "Loaded {} from {source}.",
            count_matches(self.matches.len())
        ))?;
        self.do_tags()
    }

    /// `search()`: the loaded matches that the current search finds, by index.
    fn search(&self) -> Vec<usize> {
        self.matches
            .iter()
            .enumerate()
            .filter(|(_, (location, found))| self.query.matches(location, found))
            .map(|(index, _)| index)
            .collect()
    }

    /// `show_matches()`: prints the matches of the current search, like pyWhat does. After
    /// 'top N', only N of them: the most likely ones after the `start` most likely ones.
    fn show_matches(&mut self, start: usize) -> io::Result<()> {
        let found = self.search();
        self.print_search(found.len())?;
        let top = self.top.clone().unwrap_or_default();
        let candidates: Vec<(usize, &Match)> = found
            .iter()
            .map(|&index| (index, &self.matches[index].1))
            .collect();
        let shown: Vec<usize> = select(&candidates, &top, start, |candidate| candidate.1)
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        self.shown = start + shown.len();
        let identified = Identified {
            // The next matches ('more') are shown without the file signatures again
            signatures: if start == 0 {
                self.signatures
                    .iter()
                    .filter(|(location, _)| self.query.matches_location(location))
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            },
            regexes: group_by_location(
                shown
                    .iter()
                    .map(|&index| self.matches[index].clone())
                    .collect(),
                self.key,
                self.reverse,
            ),
        };
        // str(format).strip()
        let format_name = self.format.as_deref().map(python::strip);
        let inputs = self.input.clone().unwrap_or_default();
        let (print_tags, width) = (self.print_tags, self.console.width);
        if self.json || format_name == Some("json") {
            let mut json = identified.to_json();
            json.push('\n');
            self.console.write(&json)?;
        } else if format_name == Some("pretty") {
            self.console
                .printer()
                .pretty_print(&identified, &inputs, print_tags, width)?;
        } else if let Some(format) = self.format.clone() {
            self.console.printer().format_print(&identified, &format)?;
        } else {
            self.console
                .printer()
                .print_raw(&identified, &inputs, print_tags, None)?;
        }
        self.print_paging(start, found.len())
    }

    /// `_print_paging()`: which of the found matches are shown, and how to see the others.
    fn print_paging(&mut self, start: usize, found: usize) -> io::Result<()> {
        let Some(top) = self.top.clone() else {
            if found > SUGGEST_TOP_AFTER && !self.suggested_top {
                // Once, "There are 157 results, would you like to only show the top 10?"
                self.suggested_top = true;
                return self.console.print_plain(&format!(
                    "\nThere are {found} matches. Type 'top {SUGGESTED_TOP}' to only see the \
                     {SUGGESTED_TOP} most likely, then 'more' to see the next ones."
                ));
            }
            return Ok(());
        };
        if top == Top::All || (start == 0 && self.shown == found) {
            return Ok(()); // all matches are shown
        }
        let mut note = if start == 0 {
            format!("Showing the {} most likely of {found} matches.", self.shown)
        } else {
            format!(
                "Showing matches {} to {} of {found}.",
                start + 1,
                self.shown
            )
        };
        if self.shown < found {
            let next = top.of(found).min(found - self.shown);
            note.push_str(&format!(" Type 'more' to see the next {next}."));
        }
        self.console.print_plain(&format!("\n{note}"))
    }

    /// `_describe_top()`.
    fn describe_top(&self) -> String {
        let how_many = match &self.top {
            None | Some(Top::All) => {
                return "Searches show all of their matches. Use 'top N' to only see the N most \
                        likely ones."
                    .to_string()
            }
            Some(Top::Number(number)) => count_matches(*number),
            Some(Top::Percent(percent)) => format!("{}% of their matches", decimal_text(percent)),
        };
        format!("Searches show the most likely {how_many}, 'more' shows the next ones.")
    }

    /// `_print_search()`: "Search: ... (5 of 113 matches)".
    fn print_search(&mut self, found: usize) -> io::Result<()> {
        let mut text = Text::new();
        text.label("Search:").plain(&format!(
            " {} ({found} of {})",
            self.query,
            count_matches(self.matches.len())
        ));
        self.console.print_soft_wrapped(&text)
    }

    /// `_error()`: the message in bold red.
    fn error(&mut self, message: &str) -> io::Result<()> {
        let mut text = Text::new();
        text.styled(message, ERROR);
        self.console.print(&text)
    }

    /// `_loaded()`: whether something is loaded, and says so if not.
    fn loaded(&mut self) -> io::Result<bool> {
        if self.input.is_none() {
            self.console.print_plain(NOTHING_LOADED)?;
        }
        Ok(self.input.is_some())
    }

    /// `_add_to_search()`, the include and exclude commands.
    fn add_to_search(&mut self, key: &str, tags: &str) -> io::Result<()> {
        // include "Bug Bounty" works too
        let tags = tags.replace('"', "");
        let tags = python::strip(&tags);
        if tags.is_empty() {
            return self.error(&format!("Which tags? Use '{key} TAG[,TAG...]'."));
        }
        let search = format!("{}, {key}:\"{tags}\"", self.query);
        self.do_search(&search)
    }

    /// `do_load()`.
    fn do_load(&mut self, arg: &str) -> io::Result<()> {
        let arg = python::strip(arg);
        if arg.is_empty() {
            return self.error("What should be loaded? Use 'load FILE, DIRECTORY or TEXT'.");
        }
        self.load(vec![arg.to_string()])
    }

    /// `do_search()`: 'search' alone shows the current search again.
    fn do_search(&mut self, arg: &str) -> io::Result<()> {
        if !python::strip(arg).is_empty() {
            match Query::parse(arg) {
                Ok(query) => self.query = query,
                Err(error) => return self.error(&error.0),
            }
        }
        if self.loaded()? {
            self.show_matches(0)?;
        }
        Ok(())
    }

    /// `do_tags()`: the tags of the matches that the search finds, with how many matches
    /// have each of them, in columns.
    fn do_tags(&mut self) -> io::Result<()> {
        if !self.loaded()? {
            return Ok(());
        }
        let found = self.search();
        self.print_search(found.len())?;
        let mut counts: Vec<(&str, usize)> = Vec::new();
        let mut positions: HashMap<&str, usize> = HashMap::new();
        for &index in &found {
            for tag in &self.matches[index].1.tags {
                match positions.get(tag.as_str()) {
                    Some(&position) => counts[position].1 += 1,
                    None => {
                        positions.insert(tag, counts.len());
                        counts.push((tag, 1));
                    }
                }
            }
        }
        if counts.is_empty() {
            return self.console.print_plain("Nothing found!");
        }
        counts.sort_by_cached_key(|&(tag, count)| (std::cmp::Reverse(count), tag.to_lowercase()));
        let cells: Vec<Text> = counts
            .iter()
            .map(|(tag, count)| {
                let mut cell = Text::new();
                cell.plain(tag)
                    .plain(" ")
                    .styled(&format!("({count})"), DIM);
                cell
            })
            .collect();
        // Columns that fit the width of the console, which aren't wrapped again
        for line in columns(&cells, self.console.width) {
            self.console.print_soft_wrapped(&line)?;
        }
        Ok(())
    }

    /// `do_top()`.
    fn do_top(&mut self, arg: &str) -> io::Result<()> {
        if !python::strip(arg).is_empty() {
            match super::parse_top(arg) {
                Ok(top) => self.top = Some(top),
                Err(error) => return self.error(&error),
            }
            if self.input.is_some() {
                return self.show_matches(0);
            }
        }
        let description = self.describe_top();
        self.console.print_plain(&description)
    }

    /// `do_more()`.
    fn do_more(&mut self) -> io::Result<()> {
        if !self.loaded()? {
            return Ok(());
        }
        match self.top {
            None | Some(Top::All) => self.console.print_plain(
                "All matches of the search are shown. Use 'top N' to see N of them at a time.",
            ),
            _ if self.shown >= self.search().len() => self.console.print_plain(NO_MORE),
            _ => self.show_matches(self.shown),
        }
    }

    /// `do_clear()`: back to the search of the options.
    fn do_clear(&mut self) -> io::Result<()> {
        self.query = self.initial_query.clone();
        if self.loaded()? {
            self.show_matches(0)?;
        }
        Ok(())
    }

    /// `do_help()`: the commands, or the help of a command.
    fn do_help(&mut self, arg: &str) -> io::Result<()> {
        let arg = python::strip(arg);
        if arg.is_empty() {
            return self.console.write(HELP);
        }
        match command_help(arg) {
            Some(help) => self.console.write(&format!("{help}\n")),
            None => self.console.write(&format!("*** No help on {arg}\n")),
        }
    }
}

/// Reads the lines on a terminal with rustyline: history, and Tab completion like readline's
/// (the longest common prefix, then the list of matches on a second Tab).
mod editor {
    use super::{Completion, Line, LineReader};
    use rustyline::completion::Completer;
    use rustyline::error::ReadlineError;
    use rustyline::highlight::Highlighter;
    use rustyline::hint::Hinter;
    use rustyline::history::MemHistory;
    use rustyline::validate::Validator;
    use rustyline::{CompletionType, Config, Context, Editor, Helper};
    use std::io::{self, Write};

    /// Completes with the shell's [`Completion`].
    pub(crate) struct ShellHelper(pub(crate) Completion);

    impl Completer for ShellHelper {
        type Candidate = String;

        fn complete(
            &self,
            line: &str,
            pos: usize,
            _: &Context<'_>,
        ) -> rustyline::Result<(usize, Vec<String>)> {
            let (start, mut matches) = self.0.complete(line, pos);
            // readline shows the matches sorted, once each
            matches.sort();
            matches.dedup();
            Ok((start, matches))
        }
    }

    impl Hinter for ShellHelper {
        type Hint = String;
    }

    impl Highlighter for ShellHelper {}

    impl Validator for ShellHelper {}

    impl Helper for ShellHelper {}

    pub(crate) struct EditorReader {
        editor: Editor<ShellHelper, MemHistory>,
    }

    impl EditorReader {
        pub(crate) fn new() -> rustyline::Result<EditorReader> {
            let config = Config::builder()
                .completion_type(CompletionType::List)
                .auto_add_history(false)
                .build();
            let mut editor = Editor::with_history(config, MemHistory::new())?;
            editor.set_helper(Some(ShellHelper(Completion::default())));
            Ok(EditorReader { editor })
        }
    }

    impl LineReader for EditorReader {
        fn read_line(&mut self, prompt: &str, out: &mut dyn Write) -> io::Result<Line> {
            out.flush()?;
            match self.editor.readline(prompt) {
                Ok(line) => {
                    // readline's history: every line that isn't empty, once if repeated
                    if !line.is_empty() {
                        let _ = self.editor.add_history_entry(line.as_str());
                    }
                    Ok(Line::Text(line))
                }
                Err(ReadlineError::Interrupted) => Ok(Line::Interrupted),
                Err(ReadlineError::Eof) => Ok(Line::Eof),
                Err(ReadlineError::Io(error)) => Err(error),
                Err(error) => Err(io::Error::other(error)),
            }
        }

        fn ends_lines(&self) -> bool {
            true
        }

        fn set_completion(&mut self, completion: Completion) {
            if let Some(helper) = self.editor.helper_mut() {
                helper.0 = completion;
            }
        }
    }
}

/// The terminals that rustyline can't edit lines on, where it reads them like
/// [`PlainReader`].
fn is_unsupported_terminal(term: Option<&str>) -> bool {
    term.is_some_and(|term| {
        ["dumb", "cons25", "emacs"]
            .iter()
            .any(|unsupported| unsupported.eq_ignore_ascii_case(term))
    })
}

/// The width and colours of the progress bars of loads: on stdout if it is a terminal, as
/// rich's progress bars of the Python version, unless --no-progress turns them off.
pub(crate) fn bars_on(env: &Environment, enabled: bool) -> Option<(usize, Colors)> {
    if !enabled || !env.stdout.terminal || is_dumb(env.var("TERM").as_deref()) {
        return None;
    }
    Some((super::bars_width(env, &env.stdout), env.colors(&env.stdout)))
}

/// Runs interactive mode: `InteractiveShell(...).run(inputs)`.
pub(crate) fn run(
    options: Options,
    inputs: Option<Vec<String>>,
    env: &Environment,
    streams: &mut Streams<'_>,
) -> io::Result<i32> {
    let bars: ProgressBars = match bars_on(env, options.progress) {
        Some((width, colors)) => Box::new(move || {
            let bars = progress::Bars::start(progress::Target::Stdout, width, colors);
            Some(Box::new(bars) as Box<dyn LoadProgress>)
        }),
        None => Box::new(|| None),
    };
    let interrupted = Arc::new(AtomicBool::new(false));
    let Streams { stdin, stdout, .. } = streams;
    let mut shell = match Shell::new(
        options,
        &mut **stdout,
        env.colors(&env.stdout),
        env.rich_width(),
        bars,
        Arc::clone(&interrupted),
    ) {
        Ok(shell) => shell,
        Err(error) => return Err(io::Error::new(io::ErrorKind::InvalidInput, error.0)),
    };
    shell.start(inputs)?;
    let editor = if env.interrupts
        && env.stdin.terminal
        && env.stdout.terminal
        && !is_unsupported_terminal(env.var("TERM").as_deref())
    {
        editor::EditorReader::new().ok()
    } else {
        None
    };
    // Ctrl-C while a command runs cancels it, instead of ending the process
    let signal = if env.interrupts {
        signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&interrupted)).ok()
    } else {
        None
    };
    let result = match editor {
        Some(mut editor) => shell.cmdloop(&mut editor),
        None => shell.cmdloop(&mut PlainReader::new(io::BufReader::new(&mut **stdin))),
    };
    if let Some(signal) = signal {
        signal_hook::low_level::unregister(signal);
    }
    result.map(|()| 0)
}

/// The tests of `tests/test_interactive.py`, on the shell (the searches are in query.rs, the
/// command line in tests/cli.rs).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::Filter;
    use crate::processors::default_processors;
    use std::collections::BTreeSet;
    use std::sync::Mutex;

    fn options() -> Options {
        // The defaults of InteractiveShell()
        Options {
            query: String::new(),
            identifier: Identifier::new(
                Filter::default().with_min_rarity(0.0),
                Filter::default(),
                default_processors(),
            ),
            input_options: InputOptions::default(),
            key: Key::None,
            reverse: false,
            top: None,
            json: false,
            format: None,
            print_tags: false,
            progress: true,
        }
    }

    fn shell_with(
        options: Options,
        bars: ProgressBars,
        interrupted: Arc<AtomicBool>,
    ) -> Shell<Vec<u8>> {
        Shell::new(options, Vec::new(), Colors::PLAIN, 200, bars, interrupted).unwrap()
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    /// The output of the shell, split at the prompts: the output of starting (and of
    /// loading `input`), then the output of every command.
    fn outputs(shell: &Shell<Vec<u8>>) -> Vec<String> {
        String::from_utf8(shell.console.out.clone())
            .unwrap()
            .split(PROMPT)
            .map(str::to_string)
            .collect()
    }

    /// Runs interactive mode on `input` with the commands, as stdin without a terminal.
    fn run_shell_on(
        commands: &[&str],
        input: Option<&[&str]>,
        change: impl FnOnce(&mut Options),
    ) -> (Shell<Vec<u8>>, Vec<String>) {
        let mut options = options();
        change(&mut options);
        let mut shell = shell_with(options, Box::new(|| None), Arc::default());
        run_commands(&mut shell, commands, input);
        let outputs = outputs(&shell);
        (shell, outputs)
    }

    fn run_commands(shell: &mut Shell<Vec<u8>>, commands: &[&str], input: Option<&[&str]>) {
        shell.start(input.map(strings)).unwrap();
        let stdin: String = commands
            .iter()
            .map(|command| format!("{command}\n"))
            .collect();
        shell
            .cmdloop(&mut PlainReader::new(stdin.as_bytes()))
            .unwrap();
    }

    fn run_shell(commands: &[&str]) -> (Shell<Vec<u8>>, Vec<String>) {
        run_shell_on(commands, Some(&["fixtures/file"]), |_| {})
    }

    impl Shell<Vec<u8>> {
        fn found(&self) -> Vec<&(String, Match)> {
            self.search()
                .into_iter()
                .map(|index| &self.matches[index])
                .collect()
        }
    }

    fn has_tag(found: &Match, tag: &str) -> bool {
        found.tags.iter().any(|t| t == tag)
    }

    #[test]
    fn load() {
        let (shell, outputs) = run_shell(&[]);
        let total = shell.matches.len();
        assert!(outputs[0].contains(&format!(
            "Loaded {total} matches from file 'fixtures/file'."
        )));
        let found = shell.found().len();
        assert!(outputs[0].contains(&format!(
            "Search: rarity:\"0.1:1\" ({found} of {total} matches)"
        )));
        assert!(outputs[0].contains("CTF Flag ("));
        // The input is identified with every regex, the search filters the matches
        assert!(shell.matches.iter().any(|(_, found)| found.rarity == 0.0));
        assert!(shell.found().iter().all(|(_, found)| found.rarity >= 0.1));
    }

    #[test]
    fn search() {
        let (shell, outputs) = run_shell(&["search include:\"CTF Flag\""]);
        assert!(outputs[1].contains("Search: include:\"CTF Flag\", rarity:\"0.1:1\""));
        assert!(outputs[1].contains("THM{this is a flag}"));
        assert!(!outputs[1].contains("Email Address"));
        assert!(!shell.found().is_empty());
        for (_, found) in shell.found() {
            assert!(has_tag(found, "CTF Flag"));
        }
    }

    #[test]
    fn line_that_is_not_a_command_is_a_search() {
        let (_, outputs) = run_shell(&["include:\"CTF Flag\"", "hackthebox", "search"]);
        // include:... is not the include command
        assert!(outputs[1].contains("Search: include:\"CTF Flag\", rarity:\"0.1:1\""));
        assert!(outputs[2].contains("Search: \"hackthebox\", rarity:\"0.1:1\""));
        assert!(outputs[2].contains("htb{4111111111111111}"));
        assert!(!outputs[2].contains("THM{this is a flag}"));
        // 'search' alone shows the current search again
        assert_eq!(outputs[3], outputs[2]);
    }

    #[test]
    fn include_and_exclude() {
        let (shell, outputs) = run_shell(&["include Identifiers", "exclude Email"]);
        assert!(outputs[1].contains("Search: include:\"Identifiers\", rarity:\"0.1:1\""));
        assert!(outputs[1].contains("Name: Email Address"));
        assert!(outputs[2]
            .contains("Search: include:\"Identifiers\", exclude:\"Email\", rarity:\"0.1:1\""));
        assert!(!outputs[2].contains("Name: Email Address"));
        for (_, found) in shell.found() {
            assert!(has_tag(found, "Identifiers"));
            assert!(!has_tag(found, "Email"));
        }
    }

    #[test]
    fn include_and_exclude_need_tags() {
        let (_, outputs) = run_shell(&["include", "exclude  ", "include nope"]);
        assert!(outputs[1].contains("Which tags? Use 'include TAG[,TAG...]'."));
        assert!(outputs[2].contains("Which tags? Use 'exclude TAG[,TAG...]'."));
        assert!(outputs[3].contains("Unknown tag 'nope'"));
    }

    #[test]
    fn include_and_exclude_names() {
        let (shell, outputs) = run_shell(&[
            "include THM Flag,HTB Flag",
            "exclude HackTheBox Flag Format",
        ]);
        assert!(outputs[1].contains("Search: include:\"THM Flag,HTB Flag\", rarity:\"0.1:1\""));
        assert!(outputs[1].contains("Name: TryHackMe Flag Format"));
        assert!(outputs[1].contains("Name: HackTheBox Flag Format"));
        assert!(!outputs[2].contains("Name: HackTheBox Flag Format"));
        let names: BTreeSet<&str> = shell
            .found()
            .iter()
            .map(|(_, found)| found.regex.name.as_str())
            .collect();
        assert_eq!(names, BTreeSet::from(["TryHackMe Flag Format"]));
    }

    #[test]
    fn completion_of_names() {
        let (shell, _) = run_shell(&[]);
        let completion = shell.completion();
        // The names of the regexes of the loaded matches are completed like tags
        assert_eq!(
            completion.complete_include("TH", "include TH", 8, 10),
            ["THM Flag"]
        );
        let line = "include:\"EUI-48 Identifier (Ethernet, Wi";
        assert_eq!(
            completion.completenames(line, line, 0, line.len()),
            ["include:\"EUI-48 Identifier (Ethernet, WiFi, Bluetooth, etc)\""]
        );
        let line = "exclude EUI-48 Identifier (Ethernet, Wi";
        assert_eq!(
            completion.complete_include("Wi", line, line.len() - 2, line.len()),
            ["WiFi, Bluetooth, etc)"]
        );
        // A name that only differs from a tag in case is completed once
        assert_eq!(
            completion.complete_include("MAC", "include MAC", 8, 11),
            ["Mac Address"]
        );
    }

    #[test]
    fn include_quoted_tags() {
        let (_, outputs) = run_shell(&["include \"CTF Flag\"", "exclude \"\""]);
        assert!(outputs[1].contains("Search: include:\"CTF Flag\", rarity:\"0.1:1\""));
        assert!(outputs[2].contains("Which tags?"));
    }

    #[test]
    fn tags() {
        let (shell, outputs) = run_shell(&["include:\"CTF Flag\"", "tags"]);
        assert!(outputs[2].contains(&format!("CTF Flag ({})", shell.found().len())));
        assert!(!outputs[2].contains("Bug Bounty ("));
    }

    #[test]
    fn invalid_search() {
        let (_, outputs) = run_shell(&[
            "include:\"CTF Flag\"",
            "include:nope",
            "rarity:abc",
            "search",
        ]);
        assert!(outputs[2].contains("Unknown tag 'nope'"));
        assert!(outputs[3].contains("Invalid rarity 'abc'"));
        // The search has not changed
        assert_eq!(outputs[4], outputs[1]);
    }

    #[test]
    fn clear() {
        let (_, outputs) = run_shell_on(
            &["search rarity:0:", "clear"],
            Some(&["fixtures/file"]),
            |options| options.query = "include:\"CTF Flag\"".to_string(),
        );
        assert!(outputs[0].contains("Search: include:\"CTF Flag\", rarity:\"0.1:1\""));
        assert!(outputs[1].contains("Search: rarity:\"0:1\""));
        assert!(outputs[2].contains("Search: include:\"CTF Flag\", rarity:\"0.1:1\""));
    }

    #[test]
    fn directory() {
        let (shell, outputs) = run_shell_on(&["location:test"], Some(&["fixtures"]), |_| {});
        assert!(outputs[0].contains("from directory 'fixtures'"));
        let sep = MAIN_SEPARATOR;
        let locations: BTreeSet<String> = shell.matches.iter().map(|(l, _)| l.clone()).collect();
        assert_eq!(
            locations,
            BTreeSet::from([format!("{sep}file"), format!("{sep}test{sep}file")])
        );
        let found: BTreeSet<String> = shell.found().iter().map(|(l, _)| l.clone()).collect();
        assert_eq!(found, BTreeSet::from([format!("{sep}test{sep}file")]));
        assert!(outputs[1].contains("File: "));
    }

    #[test]
    fn text() {
        let (shell, outputs) =
            run_shell_on(&[], Some(&["THM{hello} github@skerritt.blog"]), |_| {});
        assert!(outputs[0].contains("from the text."));
        let matched: BTreeSet<&str> = shell
            .matches
            .iter()
            .map(|(_, f)| f.matched.as_str())
            .collect();
        assert!(matched.contains("THM{hello}"));
        assert!(matched.contains("github@skerritt.blog"));
    }

    #[test]
    fn several_inputs() {
        // Issue #171
        let inputs = ["fixtures/file", "fixtures/test/file", "THM{hello}"];
        let (shell, outputs) = run_shell_on(&["location:test"], Some(&inputs), |_| {});
        assert_eq!(shell.input, Some(strings(&inputs)));
        assert!(outputs[0].contains(&format!(
            "Loaded {} matches from 3 inputs.",
            shell.matches.len()
        )));
        let locations: BTreeSet<&str> = shell.matches.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            locations,
            BTreeSet::from(["fixtures/file", "fixtures/test/file", "text"])
        );
        let found: BTreeSet<&str> = shell.found().iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(found, BTreeSet::from(["fixtures/test/file"]));
        assert!(outputs[1].contains("File: fixtures/test/file"));
    }

    #[test]
    fn single_input_in_a_list() {
        // Python keeps a single input as a string; here it is a list of one, which is
        // shown as that input
        let (shell, outputs) = run_shell(&[]);
        assert_eq!(shell.input, Some(strings(&["fixtures/file"])));
        assert!(outputs[0].contains("from file 'fixtures/file'."));
    }

    #[test]
    fn json() {
        let (_, outputs) = run_shell_on(&["include:\"CTF Flag\""], Some(&["fixtures/file"]), |o| {
            o.json = true;
        });
        let identified: Value = serde_json::from_str(outputs[1].lines().last().unwrap()).unwrap();
        assert_eq!(identified["File Signatures"], Value::Null);
        let found = identified["Regexes"]["file"].as_array().unwrap();
        assert!(found
            .iter()
            .any(|f| f["Regex Pattern"]["Name"] == "TryHackMe Flag Format"));
        for f in found {
            let tags = f["Regex Pattern"]["Tags"].as_array().unwrap();
            assert!(tags.iter().any(|tag| tag == "CTF Flag"));
        }
    }

    #[test]
    fn sorting() {
        let (_, outputs) = run_shell_on(&["search"], Some(&["fixtures/file"]), |o| {
            o.key = Key::Name;
            o.reverse = true;
        });
        let names: Vec<&str> = outputs[1]
            .lines()
            .filter_map(|line| line.strip_prefix("Name: "))
            .collect();
        assert!(!names.is_empty());
        let mut sorted = names.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(names, sorted);
    }

    #[test]
    fn nothing_loaded() {
        let (shell, outputs) = run_shell_on(
            &["search", "tags", "clear", "load fixtures/file"],
            None,
            |_| {},
        );
        for output in &outputs[..4] {
            assert!(output.contains(NOTHING_LOADED), "{output}");
        }
        assert!(outputs[4].contains("Loaded "));
        assert_eq!(shell.input, Some(strings(&["fixtures/file"])));
    }

    #[test]
    fn load_errors() {
        let (shell, outputs) = run_shell(&["load"]);
        assert!(outputs[1].contains("What should be loaded?"));
        assert!(shell.input.is_some());
        // Python's message for an OSError
        if cfg!(unix) {
            assert_eq!(
                os_error(Path::new("secret.txt"), &io::Error::from_raw_os_error(13)),
                "[Errno 13] Permission denied: 'secret.txt'"
            );
        }
        assert_eq!(os_error(Path::new("x"), &io::Error::other("odd")), "odd");
    }

    #[cfg(unix)]
    #[test]
    fn load_unreadable_file() {
        use std::os::unix::fs::PermissionsExt;
        let directory =
            std::env::temp_dir().join(format!("pywhat-interactive-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let secret = directory.join("secret.txt");
        std::fs::write(&secret, "THM{secret}").unwrap();
        std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::read(&secret).is_ok(); // as root
        let path = secret.to_string_lossy().into_owned();
        let (shell, outputs) = run_shell(&[&format!("load {path}")]);
        std::fs::remove_dir_all(&directory).unwrap();
        if readable {
            return;
        }
        assert!(
            outputs[1].contains(&format!(
                "Could not load '{path}': [Errno 13] Permission denied: '{path}'"
            )),
            "{}",
            outputs[1]
        );
        // What was loaded before is kept
        assert_eq!(shell.input, Some(strings(&["fixtures/file"])));
        assert!(!shell.matches.is_empty());
    }

    /// What a load reported: the location, files done, files, regexes done, regexes and
    /// the regex.
    type Reported = (String, usize, usize, usize, usize, Option<&'static str>);

    /// Records the progress of every load.
    struct Recorder {
        loads: Arc<Mutex<Vec<Vec<Reported>>>>,
        load: usize,
    }

    impl LoadProgress for Recorder {
        fn update(&self, p: Progress<'_>) {
            self.loads.lock().unwrap()[self.load].push((
                p.location.to_string(),
                p.files_done,
                p.files,
                p.regexes_done,
                p.regexes,
                p.regex,
            ));
        }

        fn finish(self: Box<Self>) {}
    }

    fn recorder(loads: &Arc<Mutex<Vec<Vec<Reported>>>>) -> ProgressBars {
        let loads = Arc::clone(loads);
        Box::new(move || {
            let load = {
                let mut all = loads.lock().unwrap();
                all.push(Vec::new());
                all.len() - 1
            };
            Some(Box::new(Recorder {
                loads: Arc::clone(&loads),
                load,
            }) as Box<dyn LoadProgress>)
        })
    }

    #[test]
    fn load_progress() {
        // Progress bars while loading (issue #189), instead of "Loading..."
        let loads = Arc::new(Mutex::new(Vec::new()));
        let mut shell = shell_with(options(), recorder(&loads), Arc::default());
        run_commands(&mut shell, &["load fixtures"], Some(&["fixtures/file"]));
        let loads = loads.lock().unwrap();
        assert_eq!(loads.len(), 2);
        let last = loads[0].last().unwrap().clone();
        assert_eq!(last, ("file".to_string(), 1, 1, last.4, last.4, None));
        let last = loads[1].last().unwrap();
        assert_eq!((last.1, last.2), (2, 2));
    }

    #[test]
    fn empty_line() {
        // does not repeat the last command
        let (_, outputs) = run_shell(&["include:\"CTF Flag\"", ""]);
        assert_eq!(outputs[2], "");
    }

    #[test]
    fn help() {
        let (_, outputs) = run_shell(&["help", "help search", "?include", "help EOF", "help nope"]);
        assert!(outputs[1].contains("search"));
        assert!(!outputs[1].contains("EOF"));
        assert_eq!(outputs[1], HELP);
        assert!(outputs[2].starts_with("search [SEARCH]\n"));
        assert!(outputs[2].contains(
            "location:\"/\", include:\"Bug Bounty\", exclude:\"Credit Card\", rarity:\"0.1:0.6\""
        ));
        assert!(outputs[3].starts_with("include TAG[,TAG...]\n"));
        assert_eq!(outputs[4], "*** No help on EOF\n");
        assert_eq!(outputs[5], "*** No help on nope\n");
    }

    #[test]
    fn quit() {
        for command in ["quit", "exit", "EOF"] {
            let (_, outputs) = run_shell(&[command, "tags"]);
            // 'tags' is not run
            assert_eq!(outputs.len(), 2, "{command}");
        }
        // The end of the input is 'EOF' (Ctrl-D), which prints a line break
        let (_, outputs) = run_shell(&[]);
        assert_eq!(outputs[1], "\n");
    }

    #[test]
    fn ctrl_c() {
        // Ctrl-C during a load: the load stops, and leaves nothing loaded
        let interrupted: Arc<AtomicBool> = Arc::default();
        let set = Arc::clone(&interrupted);
        let bars: ProgressBars = Box::new(move || {
            set.store(true, Ordering::SeqCst);
            None
        });
        let mut shell = shell_with(options(), bars, Arc::clone(&interrupted));
        run_commands(&mut shell, &["load fixtures", "tags"], None);
        let outputs = outputs(&shell);
        // Ctrl+C does not leave interactive mode
        assert_eq!(outputs[1], "\n");
        assert!(outputs[2].contains(NOTHING_LOADED));
        assert!(shell.input.is_none());
    }

    /// Gives the lines, then the end of the input.
    struct Lines {
        lines: Vec<Line>,
        ends_lines: bool,
    }

    impl LineReader for Lines {
        fn read_line(&mut self, prompt: &str, out: &mut dyn Write) -> io::Result<Line> {
            out.write_all(prompt.as_bytes())?;
            Ok(if self.lines.is_empty() {
                Line::Eof
            } else {
                self.lines.remove(0)
            })
        }

        fn ends_lines(&self) -> bool {
            self.ends_lines
        }
    }

    #[test]
    fn ctrl_c_and_ctrl_d_at_the_prompt() {
        for ends_lines in [false, true] {
            let mut shell = shell_with(options(), Box::new(|| None), Arc::default());
            shell.start(None).unwrap();
            let lines = vec![Line::Interrupted, Line::Text("tags".to_string())];
            shell.cmdloop(&mut Lines { lines, ends_lines }).unwrap();
            let outputs = outputs(&shell);
            // Ctrl-C cancels the line, Ctrl-D leaves: with a line break, unless the line
            // editor has already gone to the next line
            let line_break = if ends_lines { "" } else { "\n" };
            assert_eq!(outputs[1], line_break);
            assert_eq!(outputs[2], format!("{NOTHING_LOADED}\n"));
            assert_eq!(outputs[3], line_break);
        }
    }

    #[test]
    fn completion() {
        let (shell, _) = run_shell(&[]);
        let completion = shell.completion();
        // The first word: a command or a search key
        assert_eq!(
            completion.completenames("in", "in", 0, 2),
            ["include", "include:"]
        );
        assert_eq!(completion.completenames("rar", "rar", 0, 3), ["rarity:"]);
        assert_eq!(
            completion.completenames("include:\"CTF F", "include:\"CTF F", 0, 14),
            ["include:\"CTF Flag\""]
        );
        let rarities = completion.completenames("rarity:", "rarity:", 0, 7);
        assert!(rarities.contains(&"rarity:\"0.5\"".to_string()));
        assert!(rarities
            .iter()
            .all(|rarity| rarity.starts_with("rarity:\"")));
        // Searches
        let line = "search include:\"CTF F";
        assert_eq!(
            completion.complete_search("F", line, 20, line.len()),
            ["Flag\""]
        );
        assert_eq!(
            completion.complete_search("F", &line[7..], 13, line[7..].len()),
            ["Flag\""]
        );
        assert_eq!(
            completion.completedefault("rar", "bitcoin rar", 8, 11),
            ["rarity:"]
        );
        // tags, clear and quit have no arguments
        assert!(completion.completedefault("", "tags ", 5, 5).is_empty());
        // include and exclude
        assert_eq!(
            completion.complete_include("B", "include Bug B", 12, 13),
            ["Bounty"]
        );
        let line = "exclude Bug Bounty, Cred";
        assert_eq!(
            completion.complete_include("Cred", line, 20, line.len()),
            ["Credentials", "Credit Card"]
        );
        // Paths
        assert_eq!(
            completion.complete_load("fixtures/fi", "load fixtures/fi", 5, 16),
            [format!("fixtures{MAIN_SEPARATOR}file")]
        );
        assert_eq!(
            completion.complete_load("fixt", "load fixt", 5, 9),
            [format!("fixtures{MAIN_SEPARATOR}")]
        );
        // help completes commands only
        assert_eq!(completion.complete_help("in", "help in", 5, 7), ["include"]);
        assert_eq!(
            completion.complete_top("", "top ", 4, 4),
            ["10", "5%", "all"]
        );
    }

    #[test]
    fn completion_of_locations() {
        let (shell, _) = run_shell_on(&[], Some(&["fixtures"]), |_| {});
        let sep = MAIN_SEPARATOR;
        let line = format!("location:{sep}t");
        assert_eq!(
            shell
                .completion()
                .completenames(&line, &line, 0, line.len()),
            [format!("location:\"{sep}test{sep}file\"")]
        );
    }

    #[test]
    fn words_are_separated_by_whitespace_only() {
        // test_completer_delims: Python sets readline's word delimiters to whitespace, so
        // that search parts such as include:"Bug Bounty" are completed as a whole. Here
        // complete() finds the word that Tab completes the same way.
        let (shell, _) = run_shell(&[]);
        let completion = shell.completion();
        let complete = |line: &str| completion.complete(line, line.len());
        assert_eq!(
            complete("search include:\"Bug Bo"),
            (20, strings(&["Bounty\""]))
        );
        assert_eq!(complete("include:\"CTF F"), (13, strings(&["Flag\""])));
        assert_eq!(complete("  inc"), (2, strings(&["include", "include:"])));
        assert_eq!(
            complete("load fixt"),
            (5, vec![format!("fixtures{MAIN_SEPARATOR}")])
        );
        assert_eq!(complete("top a"), (4, strings(&["all"])));
        assert_eq!(complete("help t"), (5, strings(&["tags", "top"])));
        assert_eq!(complete("tags x"), (5, Vec::new()));
        assert_eq!(complete("!x y"), (3, Vec::new()));
        let (start, matches) = complete("exclude:b");
        assert_eq!(start, 0);
        assert!(
            matches.contains(&"exclude:\"Bug Bounty\"".to_string()),
            "{matches:?}"
        );
        // In the middle of the line: up to the cursor
        assert_eq!(
            completion.complete("rar foo", 3),
            (0, strings(&["rarity:"]))
        );
        // What rustyline gets: sorted, once each
        let helper = editor::ShellHelper(completion.clone());
        let history = rustyline::history::MemHistory::new();
        let context = rustyline::Context::new(&history);
        use rustyline::completion::Completer as _;
        assert_eq!(
            helper.complete("in", 2, &context).unwrap(),
            (0, strings(&["include", "include:"]))
        );
    }

    #[test]
    fn lines_without_a_terminal() {
        // Python's input() on a pipe: the prompt, then lines ending with \n, \r\n or \r
        let mut reader = PlainReader::new(&b"a\r\nb\rc\nd"[..]);
        let mut out = Vec::new();
        let mut read = || reader.read_line(PROMPT, &mut out).unwrap();
        assert_eq!(read(), Line::Text("a".to_string()));
        assert_eq!(read(), Line::Text("b".to_string()));
        assert_eq!(read(), Line::Text("c".to_string()));
        assert_eq!(read(), Line::Text("d".to_string()));
        assert_eq!(read(), Line::Eof);
        assert_eq!(out, PROMPT.repeat(5).as_bytes());
    }

    #[test]
    fn parse_lines_like_cmd() {
        let parse = |line: &str| {
            let (command, arg, line) = parseline(line);
            (command.unwrap_or_else(|| "None".to_string()), arg, line)
        };
        let owned = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(parse("  load  x y "), owned("load", "x y", "load  x y"));
        assert_eq!(parse("?include"), owned("help", "include", "help include"));
        assert_eq!(parse("!x"), owned("None", "", "!x"));
        assert_eq!(parse("   "), owned("None", "", ""));
        assert_eq!(
            parse(" include:\"a b\" "),
            owned("search", "include:\"a b\"", "include:\"a b\"")
        );
        assert_eq!(parse("tags,x"), owned("tags", ",x", "tags,x"));
        assert_eq!(parse("-x"), owned("", "-x", "-x"));
        assert!(is_search_line(" rarity:"));
        assert!(!is_search_line("rarity"));
        assert!(!is_search_line("1rarity:"));
        assert_eq!(argument_start("load  fixtures"), 6);
        assert_eq!(argument_start("load"), 4);
        assert_eq!(argument_start(""), 0);
    }

    #[test]
    fn commands_like_python() {
        // Commands are case-sensitive: QUIT is a search; tags takes no argument
        let (_, outputs) = run_shell(&[
            "QUIT", "tags,x", "top", "more", "top 2", "more", "more", "top 5%", "top",
        ]);
        assert!(outputs[1].starts_with("Search: \"QUIT\", rarity:\"0.1:1\" (0 of 236 matches)\n"));
        assert!(outputs[2].starts_with("Search: \"QUIT\""));
        assert_eq!(
            outputs[3],
            "Searches show all of their matches. Use 'top N' to only see the N most likely ones.\n"
        );
        assert_eq!(
            outputs[4],
            "All matches of the search are shown. Use 'top N' to see N of them at a time.\n"
        );
        assert_eq!(
            outputs[5],
            "Search: \"QUIT\", rarity:\"0.1:1\" (0 of 236 matches)\nNothing found!\n"
        );
        assert_eq!(outputs[6], format!("{NO_MORE}\n"));
        assert_eq!(
            outputs[9],
            "Searches show the most likely 5% of their matches, 'more' shows the next ones.\n"
        );
        // Paging
        let (_, outputs) = run_shell(&["top 2", "more", "top all", "top x"]);
        assert!(outputs[1].ends_with(
            "\nShowing the 2 most likely of 219 matches. Type 'more' to see the next 2.\n"
        ));
        assert!(outputs[2]
            .ends_with("\nShowing matches 3 to 4 of 219. Type 'more' to see the next 2.\n"));
        assert!(!outputs[3].contains("Showing"));
        assert_eq!(
            outputs[4],
            "Invalid top 'x', use a number of matches such as 10, a percentage of them such as \
             5% or all\n"
        );
        // Without 'top', the suggestion is made once
        let (_, outputs) = run_shell(&["search", "search"]);
        let suggestion =
            "\nThere are 219 matches. Type 'top 10' to only see the 10 most likely, then \
                          'more' to see the next ones.\n";
        assert!(outputs[1].ends_with(suggestion));
        assert!(!outputs[2].contains("There are"));
    }

    #[test]
    fn tags_in_columns_like_rich() {
        let cells = |names: &[&str]| -> Vec<Text> {
            names
                .iter()
                .map(|name| {
                    let (tag, count) = name.split_once(' ').unwrap();
                    let mut cell = Text::new();
                    cell.plain(tag).plain(" ").styled(count, DIM);
                    cell
                })
                .collect()
        };
        let lines = |names: &[&str], width| -> String {
            columns(&cells(names), width)
                .iter()
                .map(|line| format!("{}\n", line.to_plain()))
                .collect()
        };
        // rich 12.2.0's Columns(..., padding=(0, 3), column_first=True)
        assert_eq!(
            lines(&["a (1)", "bb (2)", "ccc (3)", "dddd (4)", "e (5)"], 20),
            "a (1)     dddd (4)\nbb (2)    e (5)   \nccc (3)           \n"
        );
        assert_eq!(
            lines(
                &["a (1)", "bb (2)", "ccc (3)", "dddd (4)", "e (5)", "f (6)", "g (7)"],
                30
            ),
            "a (1)     dddd (4)   f (6)\nbb (2)    e (5)      g (7)\nccc (3)                   \n"
        );
        assert_eq!(lines(&["x (1)", "y (2)"], 200), "x (1)   y (2)\n");
        assert_eq!(
            lines(&["abc (1)", "d (2)", "e (3)"], 8),
            "abc (1)\nd (2)  \ne (3)  \n"
        );
        // rich wraps a cell that is wider than the terminal; it is left as it is
        assert_eq!(
            lines(&["Charset (39)", "b (1)"], 10),
            "Charset (39)\nb (1)     \n"
        );
        // The counts are dim
        let colors = Colors {
            system: super::super::style::ColorSystem::Standard,
            no_color: false,
        };
        let line = &columns(&cells(&["Tag (5)", "Other (10)"]), 80)[0];
        assert_eq!(
            line.render(colors),
            "Tag \x1b[2m(5)\x1b[0m   Other \x1b[2m(10)\x1b[0m"
        );
    }

    #[test]
    fn errors_are_bold_red() {
        let colors = Colors {
            system: super::super::style::ColorSystem::TrueColor,
            no_color: false,
        };
        let mut shell = Shell::new(
            options(),
            Vec::new(),
            colors,
            80,
            Box::new(|| None),
            Arc::default(),
        )
        .unwrap();
        shell.error("oops").unwrap();
        assert_eq!(shell.console.out, b"\x1b[1;31moops\x1b[0m\n");
    }

    #[test]
    fn percentages_like_decimal() {
        for (number, expected) in [
            ("5", "5"),
            ("1.5", "1.5"),
            (".5", "0.5"),
            ("007", "7"),
            ("5.000", "5.000"),
            ("0.000001", "0.000001"),
            ("0.0000001", "1E-7"),
            ("0.00000010", "1.0E-7"),
            ("100", "100"),
        ] {
            assert_eq!(decimal_text(number), expected, "{number}");
        }
    }

    #[test]
    fn invalid_search_of_the_options() {
        let mut options = options();
        options.query = "rarity:abc".to_string();
        let shell = Shell::new(
            options,
            Vec::new(),
            Colors::PLAIN,
            80,
            Box::new(|| None),
            Arc::default(),
        );
        assert!(shell.is_err());
    }

    // The tests of interactive mode in tests/test_ranking.py: top and more

    /// The matched texts in raw output.
    fn matched_texts(output: &str) -> Vec<&str> {
        output
            .lines()
            .filter_map(|line| line.strip_prefix("Matched on: "))
            .collect()
    }

    /// The names of the matches in raw output.
    fn shown_names(output: &str) -> Vec<&str> {
        output
            .lines()
            .filter_map(|line| line.strip_prefix("Name: "))
            .collect()
    }

    /// The names of the `count` most likely matches of the search.
    fn most_likely_names(shell: &Shell<Vec<u8>>, count: usize) -> Vec<String> {
        let mut likely: Vec<&Match> = shell.found().into_iter().map(|(_, found)| found).collect();
        likely.sort_by(|a, b| crate::ranking::likelihood_order(a, b));
        likely
            .into_iter()
            .take(count)
            .map(|found| found.regex.name.clone())
            .collect()
    }

    #[test]
    fn top_and_more() {
        let (shell, outputs) =
            run_shell(&["include:\"CTF Flag\"", "top 2", "more", "more", "more"]);
        let found = shell.search().len();
        assert_eq!(found, matched_texts(&outputs[1]).len());
        assert!(found > 4, "{found}");
        assert!(outputs[2].contains(&format!("Showing the 2 most likely of {found} matches.")));
        assert!(outputs[2].contains("Type 'more' to see the next 2."));
        assert_eq!(matched_texts(&outputs[2]).len(), 2);
        assert!(outputs[3].contains(&format!("Showing matches 3 to 4 of {found}.")));
        assert_eq!(matched_texts(&outputs[3]).len(), 2);
        // Every match is shown once
        let mut shown = Vec::new();
        let mut output = 2;
        while !outputs[output].contains(NO_MORE) {
            shown.extend(matched_texts(&outputs[output]));
            output += 1;
        }
        let mut all = matched_texts(&outputs[1]);
        all.sort_unstable();
        shown.sort_unstable();
        assert_eq!(shown, all);
    }

    #[test]
    fn top_shows_the_most_likely_matches() {
        let (shell, outputs) = run_shell(&["top 3"]);
        assert_eq!(shown_names(&outputs[1]), most_likely_names(&shell, 3));
        assert!(outputs[1].contains("Search: "));
    }

    #[test]
    fn more_shows_the_rest() {
        let (shell, outputs) = run_shell(&["include:\"Email Address\"", "top 2", "more", "more"]);
        let found = shell.search().len();
        assert_eq!(found, 3);
        assert!(outputs[3].contains(&format!("Showing matches 3 to 3 of {found}.")));
        assert!(!outputs[3].contains("Type 'more'"));
        assert!(outputs[4].contains(NO_MORE));
    }

    #[test]
    fn top_percent() {
        let (shell, outputs) = run_shell(&["top 5%"]);
        let found = shell.search().len();
        let shown = (found * 5).div_ceil(100);
        assert_eq!(matched_texts(&outputs[1]).len(), shown);
        assert!(outputs[1].contains(&format!(
            "Showing the {shown} most likely of {found} matches."
        )));
    }

    #[test]
    fn top_of_a_directory() {
        let (_, outputs) = run_shell_on(&["top 1", "rarity:0.7"], Some(&["fixtures"]), |_| {});
        // The most likely matches of all files
        let sep = std::path::MAIN_SEPARATOR;
        assert!(
            outputs[1].contains(&format!("File: {sep}file")),
            "{}",
            outputs[1]
        );
        assert!(!outputs[1].contains(&format!("File: {sep}test{sep}file")));
        assert_eq!(matched_texts(&outputs[2]).len(), 1);
    }

    #[test]
    fn new_search_starts_again() {
        let (_, outputs) = run_shell(&["top 1", "more", "include:Email"]);
        assert!(outputs[2].contains("Showing matches 2 to 2"));
        assert!(outputs[3].contains("Showing the 1 most likely of 40 matches."));
    }

    #[test]
    fn top_all() {
        let (shell, outputs) = run_shell(&["top 2", "top all", "more", "top"]);
        assert_eq!(matched_texts(&outputs[2]).len(), shell.search().len());
        assert!(!outputs[2].contains("Showing"));
        assert!(outputs[3].contains("All matches of the search are shown."));
        assert!(outputs[4].contains("Searches show all of their matches."));
    }

    #[test]
    fn describe_top() {
        let (_, outputs) = run_shell_on(&["top", "top 10", "top", "top 5%", "top"], None, |_| {});
        assert!(outputs[1].contains("Searches show all of their matches."));
        assert!(outputs[3].contains("Searches show the most likely 10 matches"));
        assert!(outputs[5].contains("Searches show the most likely 5% of their matches"));
    }

    #[test]
    fn invalid_top() {
        let (shell, outputs) = run_shell(&["top 2", "top 0", "more"]);
        assert!(outputs[2].contains("Invalid top '0'"));
        // The top is not changed
        assert_eq!(shell.top, Some(Top::Number(2)));
        assert!(outputs[3].contains("Showing matches 3 to 4"));
    }

    #[test]
    fn more_when_nothing_is_loaded() {
        let (_, outputs) = run_shell_on(&["more", "top 1", "more"], None, |_| {});
        assert!(outputs[1].contains(NOTHING_LOADED));
        assert!(outputs[3].contains(NOTHING_LOADED));
    }

    #[test]
    fn more_without_top() {
        let (_, outputs) = run_shell(&["more"]);
        assert!(outputs[1].contains("All matches of the search are shown."));
    }

    #[test]
    fn suggests_top() {
        // "There are 157 results, would you like to only show the top 10?"
        let (shell, outputs) = run_shell(&["search", "search", "include:\"CTF Flag\""]);
        let found = shell.search().len();
        let suggestion =
            format!("Type 'top {SUGGESTED_TOP}' to only see the {SUGGESTED_TOP} most likely");
        assert!(outputs[1].contains(&suggestion), "{}", outputs[1]);
        // Only once
        assert!(!outputs[2].contains(&suggestion));
        assert!(found < 20);
        assert!(!outputs[3].contains(&suggestion));
    }

    #[test]
    fn does_not_suggest_top_for_few_matches() {
        let (_, outputs) = run_shell(&["include:\"CTF Flag\""]);
        assert!(!outputs[1].contains("Type 'top"));
    }

    #[test]
    fn top_option() {
        let (shell, outputs) = run_shell_on(&["search", "more"], Some(&["fixtures/file"]), |o| {
            o.top = Some(Top::parse("2").unwrap());
        });
        assert_eq!(shell.top, Some(Top::Number(2)));
        assert_eq!(matched_texts(&outputs[1]).len(), 2);
        assert!(outputs[2].contains("Showing matches 3 to 4"));
    }

    #[test]
    fn more_does_not_show_file_signatures_again() {
        let directory = std::env::temp_dir().join(format!(
            "pywhat-top-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let image = directory.join("flags.png");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\n\nTHM{a}\nTHM{b}\nTHM{c}\n").unwrap();
        let image_path = image.to_string_lossy().into_owned();
        let (_, outputs) = run_shell_on(&["top 1", "more"], Some(&[image_path.as_str()]), |_| {});
        std::fs::remove_dir_all(&directory).unwrap();
        assert!(
            outputs[1].contains("File Identified: flags.png"),
            "{}",
            outputs[1]
        );
        assert_eq!(matched_texts(&outputs[1]), ["THM{a}"]);
        assert!(!outputs[2].contains("File Identified"));
        assert_eq!(matched_texts(&outputs[2]), ["THM{b}"]);
    }

    #[test]
    fn load_starts_again() {
        let (_, outputs) = run_shell(&["top 1", "more", "load fixtures/file", "more"]);
        assert!(outputs[2].contains("Showing matches 2 to 2"));
        assert!(outputs[4].contains("Showing the 1 most likely of"));
    }

    #[test]
    fn top_json() {
        let (_, outputs) = run_shell_on(&["top 2"], Some(&["fixtures/file"]), |o| o.json = true);
        let line = outputs[1]
            .lines()
            .find(|line| line.starts_with('{'))
            .expect("JSON output");
        let identified: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(identified["Regexes"]["file"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn top_and_key() {
        let (shell, outputs) =
            run_shell_on(&["top 4"], Some(&["fixtures/file"]), |o| o.key = Key::Name);
        let mut likely = most_likely_names(&shell, 4);
        likely.sort();
        assert_eq!(shown_names(&outputs[1]), likely);
    }

    #[test]
    fn top_completion() {
        let (shell, _) = run_shell(&[]);
        let completion = shell.completion();
        assert_eq!(
            completion.complete_top("", "top ", 4, 4),
            [
                SUGGESTED_TOP.to_string(),
                "5%".to_string(),
                "all".to_string()
            ]
        );
        assert_eq!(completion.complete_top("a", "top a", 4, 5), ["all"]);
        assert!(completion
            .completenames("to", "to", 0, 2)
            .contains(&"top".to_string()));
        assert!(completion
            .completenames("mo", "mo", 0, 2)
            .contains(&"more".to_string()));
    }

    #[test]
    fn help_of_top_and_more() {
        let (_, outputs) = run_shell(&["help", "help top", "help more"]);
        assert!(outputs[1].contains("top") && outputs[1].contains("more"));
        assert!(
            outputs[2].starts_with("top [N, N% or all]\n"),
            "{}",
            outputs[2]
        );
        assert!(outputs[3].starts_with("more\n"), "{}", outputs[3]);
    }

    // The tests of interactive mode in tests/test_processors.py

    const TIMESTAMPS_SEARCH: &str = "include:\"UNIX Timestamp\", rarity:\"0:\"";
    /// The date of 1637093119 (issue #234).
    const DATE: &str = "Date: November 16, 2021 8:05:19 PM UTC";

    fn unix_timestamp_description() -> String {
        crate::data::regexes()
            .iter()
            .find(|entry| entry.name == "Unix Timestamp")
            .and_then(|entry| entry.description.clone())
            .expect("the description of Unix Timestamp")
    }

    #[test]
    fn adds_dates_to_unix_timestamps() {
        let (_, outputs) = run_shell_on(&[TIMESTAMPS_SEARCH], Some(&["1637093119"]), |_| {});
        let description = unix_timestamp_description();
        assert!(outputs
            .concat()
            .contains(&format!("Description: {description}. {DATE}\n")));
    }

    #[test]
    fn disable_processing() {
        let (_, outputs) = run_shell_on(&[TIMESTAMPS_SEARCH], Some(&["1637093119"]), |o| {
            o.identifier = Identifier::new(
                Filter::default().with_min_rarity(0.0),
                Filter::default(),
                Vec::new(),
            );
        });
        let output = outputs.concat();
        let description = unix_timestamp_description();
        assert!(output.contains(&format!("Description: {description}\n")));
        assert!(!output.contains("Date:"));
    }
}
