//! `cargo xtask rarity-score`: estimates the rarity of a regex from the regex itself
//! (issue #238), as scripts/rarity_score.py did.
//!
//! The rarity of a regex is how unlikely a match is to be a false positive. This task
//! measures it instead of guessing: it counts how many bits of information a regex
//! requires of the text that it matches, log2(1 / the chance that random text matches it).
//! 20 bits, a chance of about one in a million, is a rarity of 1, 10 bits is 0.5 and so on,
//! rounded to one decimal place.
//!
//! The regexes are parsed like Python's `re` parses them (`re._parser`, sre_parse), so that
//! the estimates are the ones that the Python script printed: [`parse`] builds the same
//! tree, with the same optimisations (common prefixes of alternatives taken out,
//! alternatives of single characters made a character class, non-capturing groups without
//! flags unpacked).

use crate::{data, pyjson, Failure};
use std::collections::HashMap;

const HELP: &str = "\
usage: cargo xtask rarity-score [-h] [--database] [--min-difference DIFFERENCE] [REGEX ...]

Estimate the rarity of a regex from the regex itself (issue #238).

The rarity of a regex is how unlikely a match is to be a false positive. This
task measures it instead of guessing: it counts how many bits of information
a regex requires of the text that it matches, log2(1 / the chance that random
text matches it). 20 bits, a chance of about one in a million, is a rarity of
1, 10 bits is 0.5 and so on, rounded to one decimal place.

Random text is made of the same kinds of characters as a match: lowercase
letters, uppercase letters, digits and symbols. What makes a regex rare are the
specific characters that a match has to contain, not that it is made of
letters or digits, because text is full of hashes, IDs and numbers:

* A letter is 1 in 26 (4.7 bits), whatever its case, and a digit 1 in 10
  (3.3 bits). The separators \" -._/:,\" are 4 in 59 (3.9 bits) each, any
  other symbol or character is 1 in 59 (5.9 bits).
* A character class counts the kind of characters that it matches the largest
  share of: [a-f] is 6 in 26 lowercase letters (2.1 bits) and [13] 2 in 10
  digits (2.3 bits). [0-9a-f], [A-Za-z0-9+/] and . match all digits, so they
  are 0 bits.
* x{3} is 3 times x, x+ is x, x? and x* are 0 bits.
* The chances of alternatives add up: abc|xyz is twice as likely to match as
  abc, which is 1 bit less.
* A lookahead and what follows it match the same text, so only the rarer of
  them counts. Lookbehinds, negative lookarounds, anchors and backreferences
  are 0 bits.

A list of regexes, which \"Regex\" in regex.json can be, matches if any of them
matches. The regexes are read as Python's re reads them.

The estimate is a starting point for picking a rarity, not a replacement for
judgement: it only counts the characters that a match has to contain, so it
does not know how common a format or a word is in real text.

Usage:

    cargo xtask rarity-score '^(ghp_[0-9a-zA-Z]{36})$'
    cargo xtask rarity-score --database
    cargo xtask rarity-score --database --min-difference 0.3

positional arguments:
  REGEX                 a regex to estimate the rarity of, e.g. '^(ghp_[0-9a-zA-Z]{36})$'

options:
  -h, --help            show this help message and exit
  --database            compare the rarity of every regex in the regex files with its estimate
  --min-difference DIFFERENCE
                        with --database, only show the regexes whose rarity differs from the
                        estimate by at least DIFFERENCE, e.g. 0.3
";

const USAGE: &str =
    "usage: cargo xtask rarity-score [-h] [--database] [--min-difference DIFFERENCE] [REGEX ...]\n";
const PROG: &str = "cargo xtask rarity-score";

/// The area files, after regex.json (`REGEX_AREAS` of the Python package, the
/// `REGEX_AREA_FILES` of src/data.rs).
const AREAS: [&str; 7] = [
    "crypto", "cloud", "ctf", "network", "ids", "files", "social",
];

/// The number of bits of a regex with a rarity of 1: a chance of about one in a million
/// (2 ** 20).
const RARITY_1_BITS: f64 = 20.0;

/// The chance that a random character of a kind is a given character.
const LETTER: f64 = 1.0 / 26.0;
const DIGIT: f64 = 1.0 / 10.0;
const SEPARATORS: &str = " -._/:,";
/// There are 38 ASCII symbols, including whitespace. The 7 separators are 4 times as
/// common as the 31 others: 7 * 4 + 31 = 59.
const SEPARATOR: f64 = 4.0 / 59.0;
const SYMBOL: f64 = 1.0 / 59.0;

/// The number of characters outside ASCII (`sys.maxunicode + 1 - 128`).
const NON_ASCII: u64 = 0x11_0000 - 128;
/// What `\s` matches in ASCII.
const WHITESPACE: &str = " \t\n\r\x0b\x0c\x1c\x1d\x1e\x1f";

// Parsing regexes like Python's re._parser

/// `re.error`: a message and the position in the regex.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReError {
    pub(crate) msg: String,
    pub(crate) pos: usize,
}

impl std::fmt::Display for ReError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at position {}", self.msg, self.pos)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Category {
    Digit,
    NotDigit,
    Space,
    NotSpace,
    Word,
    NotWord,
}

/// An item of a character class.
#[derive(Debug, Clone, PartialEq)]
enum SetItem {
    Negate,
    Literal(u32),
    Range(u32, u32),
    Category(Category),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum At {
    Beginning,
    BeginningString,
    End,
    EndString,
    Boundary,
    NonBoundary,
}

/// The opcodes of `re._parser`, with their arguments.
#[derive(Debug, Clone)]
enum Op {
    Literal(u32),
    NotLiteral(u32),
    In(Vec<SetItem>),
    Any,
    At(At),
    /// MAX_REPEAT, MIN_REPEAT and POSSESSIVE_REPEAT
    Repeat {
        min: u64,
        item: Vec<Op>,
    },
    Subpattern {
        group: Option<usize>,
        add_flags: u32,
        del_flags: u32,
        pattern: Vec<Op>,
    },
    Branch(Vec<Vec<Op>>),
    GroupRef,
    GroupRefExists {
        yes: Vec<Op>,
        no: Option<Vec<Op>>,
    },
    /// ASSERT (`lookahead` is the direction)
    Assert {
        lookahead: bool,
        pattern: Vec<Op>,
    },
    AssertNot,
    Failure,
    AtomicGroup(Vec<Op>),
}

impl Op {
    /// `item[0] != prefix` of `_parse_sub()`: opcodes whose argument holds a subpattern
    /// are never equal, as Python compares subpatterns by identity.
    fn same(&self, other: &Op) -> bool {
        match (self, other) {
            (Op::Literal(a), Op::Literal(b)) | (Op::NotLiteral(a), Op::NotLiteral(b)) => a == b,
            (Op::In(a), Op::In(b)) => a == b,
            (Op::Any, Op::Any) | (Op::Failure, Op::Failure) => true,
            (Op::At(a), Op::At(b)) => a == b,
            _ => false,
        }
    }
}

const FLAG_IGNORECASE: u32 = 2;
const FLAG_LOCALE: u32 = 4;
const FLAG_MULTILINE: u32 = 8;
const FLAG_DOTALL: u32 = 16;
const FLAG_UNICODE: u32 = 32;
const FLAG_VERBOSE: u32 = 64;
const FLAG_ASCII: u32 = 256;
const TYPE_FLAGS: u32 = FLAG_ASCII | FLAG_LOCALE | FLAG_UNICODE;
const MAXREPEAT: u64 = 4_294_967_295;
const MAXGROUPS: usize = 1_073_741_823;

fn flag(c: char) -> Option<u32> {
    Some(match c {
        'i' => FLAG_IGNORECASE,
        'L' => FLAG_LOCALE,
        'm' => FLAG_MULTILINE,
        's' => FLAG_DOTALL,
        'x' => FLAG_VERBOSE,
        'a' => FLAG_ASCII,
        'u' => FLAG_UNICODE,
        _ => return None,
    })
}

/// `re._parser.Tokenizer`: the characters of a regex, an escape (`\x`) being one token.
struct Source {
    chars: Vec<char>,
    index: usize,
    next: Option<String>,
}

impl Source {
    fn new(pattern: &str) -> Result<Source, ReError> {
        let mut source = Source {
            chars: pattern.chars().collect(),
            index: 0,
            next: None,
        };
        source.advance()?;
        Ok(source)
    }

    fn advance(&mut self) -> Result<(), ReError> {
        let mut index = self.index;
        let Some(&c) = self.chars.get(index) else {
            self.next = None;
            return Ok(());
        };
        let mut token = c.to_string();
        if c == '\\' {
            index += 1;
            match self.chars.get(index) {
                Some(&escaped) => token.push(escaped),
                None => {
                    return Err(ReError {
                        msg: "bad escape (end of pattern)".into(),
                        pos: self.chars.len() - 1,
                    })
                }
            }
        }
        self.index = index + 1;
        self.next = Some(token);
        Ok(())
    }

    fn next_is(&self, token: &str) -> bool {
        self.next.as_deref() == Some(token)
    }

    fn next_in(&self, set: &str) -> bool {
        match &self.next {
            Some(token) => token.chars().count() == 1 && set.contains(token.as_str()),
            None => false,
        }
    }

    fn matches(&mut self, token: &str) -> Result<bool, ReError> {
        if self.next_is(token) {
            self.advance()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn get(&mut self) -> Result<Option<String>, ReError> {
        let this = self.next.take();
        self.next = this.clone();
        self.advance()?;
        Ok(this)
    }

    fn getwhile(&mut self, n: usize, charset: &str) -> Result<String, ReError> {
        let mut result = String::new();
        for _ in 0..n {
            if !self.next_in(charset) {
                break;
            }
            result.push_str(self.next.as_deref().unwrap_or(""));
            self.advance()?;
        }
        Ok(result)
    }

    fn getuntil(&mut self, terminator: char, name: &str) -> Result<String, ReError> {
        let mut result = String::new();
        loop {
            let c = self.next.clone();
            self.advance()?;
            match c {
                None if result.is_empty() => return Err(self.error(format!("missing {name}"), 0)),
                None => {
                    let length = result.chars().count();
                    return Err(
                        self.error(format!("missing {terminator}, unterminated name"), length)
                    );
                }
                Some(c) if c == terminator.to_string() => {
                    if result.is_empty() {
                        return Err(self.error(format!("missing {name}"), 1));
                    }
                    return Ok(result);
                }
                Some(c) => result.push_str(&c),
            }
        }
    }

    fn tell(&self) -> usize {
        self.index - self.next.as_ref().map_or(0, |token| token.chars().count())
    }

    fn seek(&mut self, index: usize) -> Result<(), ReError> {
        self.index = index;
        self.advance()
    }

    fn error(&self, msg: impl Into<String>, offset: usize) -> ReError {
        ReError {
            msg: msg.into(),
            pos: self.tell().saturating_sub(offset),
        }
    }

    fn check_group_name(&self, name: &str, offset: usize) -> Result<(), ReError> {
        let mut chars = name.chars();
        let identifier = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
            && chars.all(|c| c == '_' || c.is_alphanumeric());
        if !identifier {
            return Err(self.error(
                format!("bad character in group name '{name}'"),
                name.chars().count() + offset,
            ));
        }
        Ok(())
    }
}

/// `re._parser.State`.
#[derive(Default)]
struct State {
    flags: u32,
    groupdict: HashMap<String, usize>,
    /// Whether each group is closed (group 0 is the whole match)
    closed: Vec<bool>,
    lookbehind_groups: Option<usize>,
    grouprefpos: HashMap<usize, usize>,
}

impl State {
    fn groups(&self) -> usize {
        self.closed.len()
    }

    fn open_group(&mut self, name: Option<&str>) -> Result<usize, String> {
        let gid = self.groups();
        self.closed.push(false);
        if self.groups() > MAXGROUPS {
            return Err("too many groups".into());
        }
        if let Some(name) = name {
            if let Some(old) = self.groupdict.get(name) {
                return Err(format!(
                    "redefinition of group name '{name}' as group {gid}; was group {old}"
                ));
            }
            self.groupdict.insert(name.to_string(), gid);
        }
        Ok(gid)
    }

    fn check_group(&self, gid: usize) -> bool {
        gid < self.groups() && self.closed[gid]
    }

    fn check_lookbehind_group(&self, gid: usize, source: &Source) -> Result<(), ReError> {
        if let Some(lookbehind_groups) = self.lookbehind_groups {
            if !self.check_group(gid) {
                return Err(source.error("cannot refer to an open group", 0));
            }
            if gid >= lookbehind_groups {
                return Err(source.error(
                    "cannot refer to group defined in the same lookbehind subpattern",
                    0,
                ));
            }
        }
        Ok(())
    }
}

const DIGITS: &str = "0123456789";
const OCTDIGITS: &str = "01234567";
const HEXDIGITS: &str = "0123456789abcdefABCDEF";
const SPECIAL_CHARS: &str = ".\\[{()*+?^$|";
const REPEAT_CHARS: &str = "*+?{";
const VERBOSE_WHITESPACE: &str = " \t\n\r\x0b\x0c";

fn first_char(token: &str) -> char {
    token.chars().next().unwrap_or('\0')
}

fn second_char(token: &str) -> Option<char> {
    token.chars().nth(1)
}

/// `ESCAPES` of re._parser.
fn escapes(escape: &str) -> Option<u32> {
    Some(match escape {
        "\\a" => 7,
        "\\b" => 8,
        "\\f" => 12,
        "\\n" => 10,
        "\\r" => 13,
        "\\t" => 9,
        "\\v" => 11,
        "\\\\" => '\\' as u32,
        _ => return None,
    })
}

/// `CATEGORIES` of re._parser.
fn categories(escape: &str) -> Option<Op> {
    let category = |c| Some(Op::In(vec![SetItem::Category(c)]));
    match escape {
        "\\A" => Some(Op::At(At::BeginningString)),
        "\\b" => Some(Op::At(At::Boundary)),
        "\\B" => Some(Op::At(At::NonBoundary)),
        "\\d" => category(Category::Digit),
        "\\D" => category(Category::NotDigit),
        "\\s" => category(Category::Space),
        "\\S" => category(Category::NotSpace),
        "\\w" => category(Category::Word),
        "\\W" => category(Category::NotWord),
        "\\Z" => Some(Op::At(At::EndString)),
        _ => None,
    }
}

/// The hexadecimal escapes \x, \u and \U, which both `_escape()` and `_class_escape()`
/// read.
fn hex_escape(source: &mut Source, escape: &str, c: char) -> Result<Option<u32>, ReError> {
    let digits = match c {
        'x' => 2,
        'u' => 4,
        'U' => 8,
        _ => return Ok(None),
    };
    let escape = format!("{escape}{}", source.getwhile(digits, HEXDIGITS)?);
    let length = escape.chars().count();
    if length != digits + 2 {
        return Err(source.error(format!("incomplete escape {escape}"), length));
    }
    let code = u32::from_str_radix(&escape[2..], 16).unwrap_or(u32::MAX);
    if c == 'U' && char::from_u32(code).is_none() && code > 0x10ffff {
        return Err(source.error(format!("bad escape {escape}"), length));
    }
    Ok(Some(code))
}

fn named_escape(source: &mut Source) -> Result<u32, ReError> {
    if !source.matches("{")? {
        return Err(source.error("missing {", 0));
    }
    let name = source.getuntil('}', "character name")?;
    // Python looks the name up in the Unicode database (unicodedata.lookup()), which this
    // task does not have
    Err(source.error(
        format!("named Unicode characters are not supported: \\N{{{name}}}"),
        name.chars().count() + 4,
    ))
}

/// `_class_escape()`: an escape in a character class.
fn class_escape(source: &mut Source, escape: &str) -> Result<SetItem, ReError> {
    if let Some(code) = escapes(escape) {
        return Ok(SetItem::Literal(code));
    }
    if let Some(Op::In(items)) = categories(escape) {
        return Ok(items[0].clone());
    }
    let c = second_char(escape).unwrap_or('\0');
    if let Some(code) = hex_escape(source, escape, c)? {
        return Ok(SetItem::Literal(code));
    }
    if c == 'N' {
        return named_escape(source).map(SetItem::Literal);
    }
    if OCTDIGITS.contains(c) {
        let escape = format!("{escape}{}", source.getwhile(2, OCTDIGITS)?);
        let code = u32::from_str_radix(&escape[1..], 8).unwrap_or(u32::MAX);
        if code > 0o377 {
            return Err(source.error(
                format!("octal escape value {escape} outside of range 0-0o377"),
                escape.chars().count(),
            ));
        }
        return Ok(SetItem::Literal(code));
    }
    if !DIGITS.contains(c) && escape.chars().count() == 2 && !c.is_ascii_alphabetic() {
        return Ok(SetItem::Literal(c as u32));
    }
    Err(source.error(format!("bad escape {escape}"), escape.chars().count()))
}

/// `_escape()`: an escape outside character classes.
fn escape(source: &mut Source, escape: &str, state: &State) -> Result<Op, ReError> {
    if let Some(op) = categories(escape) {
        return Ok(op);
    }
    if let Some(code) = escapes(escape) {
        return Ok(Op::Literal(code));
    }
    let c = second_char(escape).unwrap_or('\0');
    if let Some(code) = hex_escape(source, escape, c)? {
        return Ok(Op::Literal(code));
    }
    if c == 'N' {
        return named_escape(source).map(Op::Literal);
    }
    if c == '0' {
        let escape = format!("{escape}{}", source.getwhile(2, OCTDIGITS)?);
        return Ok(Op::Literal(
            u32::from_str_radix(&escape[1..], 8).unwrap_or(0),
        ));
    }
    if DIGITS.contains(c) {
        let mut escape = escape.to_string();
        if source.next_in(DIGITS) {
            escape.push_str(&source.get()?.unwrap_or_default());
            let chars: Vec<char> = escape.chars().collect();
            if OCTDIGITS.contains(chars[1])
                && OCTDIGITS.contains(chars[2])
                && source.next_in(OCTDIGITS)
            {
                escape.push_str(&source.get()?.unwrap_or_default());
                let code = u32::from_str_radix(&escape[1..], 8).unwrap_or(u32::MAX);
                if code > 0o377 {
                    return Err(source.error(
                        format!("octal escape value {escape} outside of range 0-0o377"),
                        escape.chars().count(),
                    ));
                }
                return Ok(Op::Literal(code));
            }
        }
        let group: usize = escape[1..].parse().unwrap_or(usize::MAX);
        if group < state.groups() {
            if !state.check_group(group) {
                return Err(source.error("cannot refer to an open group", escape.chars().count()));
            }
            state.check_lookbehind_group(group, source)?;
            return Ok(Op::GroupRef);
        }
        return Err(source.error(
            format!("invalid group reference {group}"),
            escape.chars().count() - 1,
        ));
    }
    if escape.chars().count() == 2 && !c.is_ascii_alphabetic() {
        return Ok(Op::Literal(c as u32));
    }
    Err(source.error(format!("bad escape {escape}"), escape.chars().count()))
}

/// `_uniq()`: the items without repeats, in their order.
fn uniq(items: Vec<SetItem>) -> Vec<SetItem> {
    let mut unique: Vec<SetItem> = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    unique
}

/// `_parse_sub()`: an alternation, a|b|c.
fn parse_sub(
    source: &mut Source,
    state: &mut State,
    mut verbose: bool,
    nested: usize,
) -> Result<Vec<Op>, ReError> {
    let mut items: Vec<Vec<Op>> = Vec::new();
    loop {
        let first = nested == 0 && items.is_empty();
        items.push(parse(source, state, verbose, nested + 1, first)?);
        if !source.matches("|")? {
            break;
        }
        if nested == 0 {
            verbose = state.flags & FLAG_VERBOSE != 0;
        }
    }
    if items.len() == 1 {
        return Ok(items.pop().unwrap_or_default());
    }
    let mut subpattern = Vec::new();
    // Check if all items share a common prefix
    while let Some(prefix) = items[0].first().cloned() {
        if !items
            .iter()
            .all(|item| item.first().is_some_and(|op| op.same(&prefix)))
        {
            break;
        }
        for item in &mut items {
            item.remove(0);
        }
        subpattern.push(prefix);
    }
    // Check if the branch can be replaced by a character set
    let mut set = Vec::new();
    let mut all_characters = true;
    for item in &items {
        match item.as_slice() {
            [Op::Literal(code)] => set.push(SetItem::Literal(*code)),
            [Op::In(class)] if class.first() != Some(&SetItem::Negate) => {
                set.extend(class.iter().cloned())
            }
            _ => {
                all_characters = false;
                break;
            }
        }
    }
    if all_characters {
        subpattern.push(Op::In(uniq(set)));
        return Ok(subpattern);
    }
    subpattern.push(Op::Branch(items));
    Ok(subpattern)
}

/// `_parse_flags()`: the flags of `(?i)` or `(?i-m:...)`. `None` for global flags.
fn parse_flags(
    source: &mut Source,
    state: &mut State,
    mut c: String,
) -> Result<Option<(u32, u32)>, ReError> {
    let mut add_flags = 0;
    let mut del_flags = 0;
    if c != "-" {
        loop {
            let bit = flag(first_char(&c)).unwrap_or(0);
            if c == "L" {
                return Err(source.error(
                    "bad inline flags: cannot use 'L' flag with a str pattern",
                    0,
                ));
            }
            add_flags |= bit;
            if bit & TYPE_FLAGS != 0 && add_flags & TYPE_FLAGS != bit {
                return Err(source.error(
                    "bad inline flags: flags 'a', 'u' and 'L' are incompatible",
                    0,
                ));
            }
            c = match source.get()? {
                Some(c) => c,
                None => return Err(source.error("missing -, : or )", 0)),
            };
            if c == ")" || c == "-" || c == ":" {
                break;
            }
            if c.chars().count() != 1 || flag(first_char(&c)).is_none() {
                let msg = if first_char(&c).is_alphabetic() {
                    "unknown flag"
                } else {
                    "missing -, : or )"
                };
                return Err(source.error(msg, c.chars().count()));
            }
        }
    }
    if c == ")" {
        state.flags |= add_flags;
        return Ok(None);
    }
    if c == "-" {
        c = match source.get()? {
            Some(c) => c,
            None => return Err(source.error("missing flag", 0)),
        };
        if c.chars().count() != 1 || flag(first_char(&c)).is_none() {
            let msg = if first_char(&c).is_alphabetic() {
                "unknown flag"
            } else {
                "missing flag"
            };
            return Err(source.error(msg, c.chars().count()));
        }
        loop {
            let bit = flag(first_char(&c)).unwrap_or(0);
            if bit & TYPE_FLAGS != 0 {
                return Err(source.error(
                    "bad inline flags: cannot turn off flags 'a', 'u' and 'L'",
                    0,
                ));
            }
            del_flags |= bit;
            c = match source.get()? {
                Some(c) => c,
                None => return Err(source.error("missing :", 0)),
            };
            if c == ":" {
                break;
            }
            if c.chars().count() != 1 || flag(first_char(&c)).is_none() {
                let msg = if first_char(&c).is_alphabetic() {
                    "unknown flag"
                } else {
                    "missing :"
                };
                return Err(source.error(msg, c.chars().count()));
            }
        }
    }
    if add_flags & del_flags != 0 {
        return Err(source.error("bad inline flags: flag turned on and off", 1));
    }
    Ok(Some((add_flags, del_flags)))
}

/// `_parse()`: a sequence of items.
fn parse(
    source: &mut Source,
    state: &mut State,
    mut verbose: bool,
    nested: usize,
    first: bool,
) -> Result<Vec<Op>, ReError> {
    let mut subpattern: Vec<Op> = Vec::new();
    loop {
        let this = match &source.next {
            None => break,
            Some(this) if this == "|" || this == ")" => break,
            Some(this) => this.clone(),
        };
        source.advance()?;
        if verbose {
            if this.chars().count() == 1 && VERBOSE_WHITESPACE.contains(this.as_str()) {
                continue;
            }
            if this == "#" {
                loop {
                    match source.get()? {
                        None => break,
                        Some(c) if c == "\n" => break,
                        Some(_) => {}
                    }
                }
                continue;
            }
        }
        let c = first_char(&this);
        if c == '\\' {
            subpattern.push(escape(source, &this, state)?);
        } else if !SPECIAL_CHARS.contains(c) {
            subpattern.push(Op::Literal(c as u32));
        } else if c == '[' {
            let here = source.tell() - 1;
            let mut set: Vec<SetItem> = Vec::new();
            let negate = source.matches("^")?;
            loop {
                let this = match source.get()? {
                    Some(this) => this,
                    None => {
                        return Err(ReError {
                            msg: "unterminated character set".into(),
                            pos: here,
                        })
                    }
                };
                if this == "]" && !set.is_empty() {
                    break;
                }
                let code1 = if first_char(&this) == '\\' {
                    class_escape(source, &this)?
                } else {
                    SetItem::Literal(first_char(&this) as u32)
                };
                if source.matches("-")? {
                    let that = match source.get()? {
                        Some(that) => that,
                        None => {
                            return Err(ReError {
                                msg: "unterminated character set".into(),
                                pos: here,
                            })
                        }
                    };
                    if that == "]" {
                        set.push(code1);
                        set.push(SetItem::Literal('-' as u32));
                        break;
                    }
                    let code2 = if first_char(&that) == '\\' {
                        class_escape(source, &that)?
                    } else {
                        SetItem::Literal(first_char(&that) as u32)
                    };
                    let length = this.chars().count() + 1 + that.chars().count();
                    let range = format!("bad character range {this}-{that}");
                    let (SetItem::Literal(lo), SetItem::Literal(hi)) = (code1, code2) else {
                        return Err(source.error(range, length));
                    };
                    if hi < lo {
                        return Err(source.error(range, length));
                    }
                    set.push(SetItem::Range(lo, hi));
                } else {
                    set.push(code1);
                }
            }
            let mut set = uniq(set);
            match set.as_slice() {
                [SetItem::Literal(code)] if negate => subpattern.push(Op::NotLiteral(*code)),
                [SetItem::Literal(code)] => subpattern.push(Op::Literal(*code)),
                _ => {
                    if negate {
                        set.insert(0, SetItem::Negate);
                    }
                    subpattern.push(Op::In(set));
                }
            }
        } else if REPEAT_CHARS.contains(c) {
            let here = source.tell();
            let (min, max) = match c {
                '?' => (0, 1),
                '*' => (0, MAXREPEAT),
                '+' => (1, MAXREPEAT),
                _ => {
                    if source.next_is("}") {
                        subpattern.push(Op::Literal('{' as u32));
                        continue;
                    }
                    let (mut min, mut max) = (0, MAXREPEAT);
                    let mut lo = String::new();
                    let mut hi = String::new();
                    while source.next_in(DIGITS) {
                        lo.push_str(&source.get()?.unwrap_or_default());
                    }
                    if source.matches(",")? {
                        while source.next_in(DIGITS) {
                            hi.push_str(&source.get()?.unwrap_or_default());
                        }
                    } else {
                        hi = lo.clone();
                    }
                    if !source.matches("}")? {
                        subpattern.push(Op::Literal('{' as u32));
                        source.seek(here)?;
                        continue;
                    }
                    if !lo.is_empty() {
                        min = lo.parse().unwrap_or(u64::MAX);
                        if min >= MAXREPEAT {
                            return Err(source.error("the repetition number is too large", 0));
                        }
                    }
                    if !hi.is_empty() {
                        max = hi.parse().unwrap_or(u64::MAX);
                        if max >= MAXREPEAT {
                            return Err(source.error("the repetition number is too large", 0));
                        }
                        if max < min {
                            return Err(source.error(
                                "min repeat greater than max repeat",
                                source.tell() - here,
                            ));
                        }
                    }
                    (min, max)
                }
            };
            let _ = max;
            let offset = source.tell() - here + this.chars().count();
            let item = match subpattern.pop() {
                None | Some(Op::At(_)) => {
                    return Err(source.error("nothing to repeat", offset));
                }
                Some(Op::Repeat { .. }) => {
                    return Err(source.error("multiple repeat", offset));
                }
                Some(Op::Subpattern {
                    group: None,
                    add_flags: 0,
                    del_flags: 0,
                    pattern,
                }) => pattern,
                Some(op) => vec![op],
            };
            // Lazy (?) and possessive (+) repeats count like greedy ones
            if !source.matches("?")? {
                source.matches("+")?;
            }
            subpattern.push(Op::Repeat { min, item });
        } else if c == '.' {
            subpattern.push(Op::Any);
        } else if c == '(' {
            let start = source.tell() - 1;
            let mut capture = true;
            let mut atomic = false;
            let mut name: Option<String> = None;
            let mut add_flags = 0;
            let mut del_flags = 0;
            if source.matches("?")? {
                let Some(c) = source.get()? else {
                    return Err(source.error("unexpected end of pattern", 0));
                };
                if c == "P" {
                    if source.matches("<")? {
                        let group_name = source.getuntil('>', "group name")?;
                        source.check_group_name(&group_name, 1)?;
                        name = Some(group_name);
                    } else if source.matches("=")? {
                        let group_name = source.getuntil(')', "group name")?;
                        source.check_group_name(&group_name, 1)?;
                        let length = group_name.chars().count() + 1;
                        let Some(&gid) = state.groupdict.get(&group_name) else {
                            return Err(
                                source.error(format!("unknown group name '{group_name}'"), length)
                            );
                        };
                        if !state.check_group(gid) {
                            return Err(source.error("cannot refer to an open group", length));
                        }
                        state.check_lookbehind_group(gid, source)?;
                        subpattern.push(Op::GroupRef);
                        continue;
                    } else {
                        let Some(c) = source.get()? else {
                            return Err(source.error("unexpected end of pattern", 0));
                        };
                        return Err(
                            source.error(format!("unknown extension ?P{c}"), c.chars().count() + 2)
                        );
                    }
                } else if c == ":" {
                    capture = false;
                } else if c == "#" {
                    loop {
                        if source.next.is_none() {
                            return Err(source
                                .error("missing ), unterminated comment", source.tell() - start));
                        }
                        if source.get()?.as_deref() == Some(")") {
                            break;
                        }
                    }
                    continue;
                } else if c == "=" || c == "!" || c == "<" {
                    let mut kind = c.clone();
                    let mut lookahead = true;
                    let mut lookbehind_groups = None;
                    if kind == "<" {
                        kind = match source.get()? {
                            Some(c) => c,
                            None => return Err(source.error("unexpected end of pattern", 0)),
                        };
                        if kind != "=" && kind != "!" {
                            return Err(source.error(
                                format!("unknown extension ?<{kind}"),
                                kind.chars().count() + 2,
                            ));
                        }
                        lookahead = false;
                        lookbehind_groups = state.lookbehind_groups;
                        if lookbehind_groups.is_none() {
                            state.lookbehind_groups = Some(state.groups());
                        }
                    }
                    let pattern = parse_sub(source, state, verbose, nested + 1)?;
                    if !lookahead && lookbehind_groups.is_none() {
                        state.lookbehind_groups = None;
                    }
                    if !source.matches(")")? {
                        return Err(source
                            .error("missing ), unterminated subpattern", source.tell() - start));
                    }
                    if kind == "=" {
                        subpattern.push(Op::Assert { lookahead, pattern });
                    } else if !pattern.is_empty() {
                        subpattern.push(Op::AssertNot);
                    } else {
                        subpattern.push(Op::Failure);
                    }
                    continue;
                } else if c == "(" {
                    let condname = source.getuntil(')', "group name")?;
                    let length = condname.chars().count() + 1;
                    let condgroup = if condname.bytes().all(|b| b.is_ascii_digit()) {
                        let condgroup: usize = condname.parse().unwrap_or(usize::MAX);
                        if condgroup == 0 {
                            return Err(source.error("bad group number", length));
                        }
                        if condgroup >= MAXGROUPS {
                            return Err(source
                                .error(format!("invalid group reference {condgroup}"), length));
                        }
                        let position = source.tell() - length;
                        state.grouprefpos.entry(condgroup).or_insert(position);
                        condgroup
                    } else {
                        source.check_group_name(&condname, 1)?;
                        match state.groupdict.get(&condname) {
                            Some(&gid) => gid,
                            None => {
                                return Err(source
                                    .error(format!("unknown group name '{condname}'"), length))
                            }
                        }
                    };
                    state.check_lookbehind_group(condgroup, source)?;
                    let yes = parse(source, state, verbose, nested + 1, false)?;
                    let no = if source.matches("|")? {
                        let no = parse(source, state, verbose, nested + 1, false)?;
                        if source.next_is("|") {
                            return Err(
                                source.error("conditional backref with more than two branches", 0)
                            );
                        }
                        Some(no)
                    } else {
                        None
                    };
                    if !source.matches(")")? {
                        return Err(source
                            .error("missing ), unterminated subpattern", source.tell() - start));
                    }
                    subpattern.push(Op::GroupRefExists { yes, no });
                    continue;
                } else if c == ">" {
                    capture = false;
                    atomic = true;
                } else if c == "-" || (c.chars().count() == 1 && flag(first_char(&c)).is_some()) {
                    match parse_flags(source, state, c)? {
                        None => {
                            if !first || !subpattern.is_empty() {
                                return Err(source.error(
                                    "global flags not at the start of the expression",
                                    source.tell() - start,
                                ));
                            }
                            verbose = state.flags & FLAG_VERBOSE != 0;
                            continue;
                        }
                        Some((add, del)) => {
                            add_flags = add;
                            del_flags = del;
                            capture = false;
                        }
                    }
                } else {
                    return Err(
                        source.error(format!("unknown extension ?{c}"), c.chars().count() + 1)
                    );
                }
            }
            let group = if capture {
                match state.open_group(name.as_deref()) {
                    Ok(group) => Some(group),
                    Err(msg) => {
                        let length = name.as_deref().map_or(0, |name| name.chars().count()) + 1;
                        return Err(source.error(msg, length));
                    }
                }
            } else {
                None
            };
            let sub_verbose =
                (verbose || add_flags & FLAG_VERBOSE != 0) && del_flags & FLAG_VERBOSE == 0;
            let pattern = parse_sub(source, state, sub_verbose, nested + 1)?;
            if !source.matches(")")? {
                return Err(
                    source.error("missing ), unterminated subpattern", source.tell() - start)
                );
            }
            if let Some(group) = group {
                state.closed[group] = true;
            }
            if atomic {
                subpattern.push(Op::AtomicGroup(pattern));
            } else {
                subpattern.push(Op::Subpattern {
                    group,
                    add_flags,
                    del_flags,
                    pattern,
                });
            }
        } else if c == '^' {
            subpattern.push(Op::At(At::Beginning));
        } else if c == '$' {
            subpattern.push(Op::At(At::End));
        }
    }
    // Unpack non-capturing groups
    let mut unpacked = Vec::with_capacity(subpattern.len());
    for op in subpattern {
        match op {
            Op::Subpattern {
                group: None,
                add_flags: 0,
                del_flags: 0,
                pattern,
            } => unpacked.extend(pattern),
            op => unpacked.push(op),
        }
    }
    Ok(unpacked)
}

/// `re._parser.parse()`, and the global flags of the regex.
fn parse_regex(regex: &str) -> Result<(Vec<Op>, u32), ReError> {
    let mut source = Source::new(regex)?;
    let mut state = State {
        closed: vec![true],
        ..State::default()
    };
    let pattern = parse_sub(&mut source, &mut state, false, 0)?;
    // fix_flags()
    if state.flags & FLAG_LOCALE != 0 {
        return Err(ReError {
            msg: "cannot use LOCALE flag with a str pattern".into(),
            pos: 0,
        });
    }
    if state.flags & FLAG_ASCII != 0 && state.flags & FLAG_UNICODE != 0 {
        return Err(ReError {
            msg: "ASCII and UNICODE flags are incompatible".into(),
            pos: 0,
        });
    }
    if source.next.is_some() {
        return Err(source.error("unbalanced parenthesis", 0));
    }
    let groups = state.groups();
    let mut references: Vec<(&usize, &usize)> = state.grouprefpos.iter().collect();
    references.sort();
    for (&group, &position) in references {
        if group >= groups {
            return Err(ReError {
                msg: format!("invalid group reference {group}"),
                pos: position,
            });
        }
    }
    Ok((pattern, state.flags))
}

// Counting bits

/// The characters that a part of a regex matches: ASCII code points (in their order) and
/// the number of non-ASCII characters.
type Characters = ([bool; 128], u64);

fn ascii_set(codes: impl IntoIterator<Item = u32>) -> [bool; 128] {
    let mut set = [false; 128];
    for code in codes {
        if code < 128 {
            set[code as usize] = true;
        }
    }
    set
}

fn category(category: Category) -> Characters {
    let codes = |text: &str| ascii_set(text.chars().map(|c| c as u32));
    let word = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_";
    let (codes, negated) = match category {
        Category::Digit => (codes(DIGITS), false),
        Category::NotDigit => (codes(DIGITS), true),
        Category::Space => (codes(WHITESPACE), false),
        Category::NotSpace => (codes(WHITESPACE), true),
        Category::Word => (codes(word), false),
        Category::NotWord => (codes(word), true),
    };
    if negated {
        (codes.map(|code| !code), NON_ASCII)
    } else {
        (codes, 0)
    }
}

/// The kind of a character and the chance that a character of the kind is it.
fn kind(code: u8) -> (usize, f64) {
    match code {
        b'a'..=b'z' => (1, LETTER),
        b'A'..=b'Z' => (2, LETTER),
        b'0'..=b'9' => (3, DIGIT),
        _ if SEPARATORS.as_bytes().contains(&code) => (0, SEPARATOR),
        _ => (0, SYMBOL),
    }
}

/// The bits of matching one of `characters`: the largest share of a kind.
fn characters_bits((codes, non_ascii): &Characters) -> f64 {
    // symbol, lowercase, uppercase, digit
    let mut shares = [*non_ascii as f64 * SYMBOL, 0.0, 0.0, 0.0];
    for (code, _) in codes.iter().enumerate().filter(|(_, &in_set)| in_set) {
        let (kind, chance) = kind(code as u8);
        shares[kind] += chance;
    }
    let largest = shares.iter().copied().fold(shares[0], f64::max);
    let share = if largest < 1.0 { largest } else { 1.0 };
    // A class that matches no character at all never matches, count it as 0
    if share > 0.0 {
        (1.0 / share).log2()
    } else {
        0.0
    }
}

fn with_other_case(mut codes: [bool; 128]) -> [bool; 128] {
    for code in 0..128u8 {
        if codes[code as usize] && code.is_ascii_alphabetic() {
            codes[(code ^ 0x20) as usize] = true;
        }
    }
    codes
}

fn literal(code: u32, ignore_case: bool) -> Characters {
    if code >= 128 {
        return ([false; 128], 1);
    }
    let codes = ascii_set([code]);
    (
        if ignore_case {
            with_other_case(codes)
        } else {
            codes
        },
        0,
    )
}

/// The characters that a character class such as `[^a-z\d]` matches.
fn class(items: &[SetItem], ignore_case: bool) -> Characters {
    let mut codes = [false; 128];
    let mut non_ascii: u64 = 0;
    let mut negate = false;
    for item in items {
        let (item_codes, item_non_ascii) = match item {
            SetItem::Negate => {
                negate = true;
                continue;
            }
            SetItem::Literal(code) => literal(*code, false),
            SetItem::Range(low, high) => {
                let codes = ascii_set(*low..=(*high).min(127));
                let non_ascii = (*high as i64 - (*low).max(128) as i64 + 1).max(0) as u64;
                (codes, non_ascii)
            }
            SetItem::Category(c) => category(*c),
        };
        for (code, in_set) in item_codes.iter().enumerate() {
            codes[code] |= in_set;
        }
        non_ascii += item_non_ascii;
    }
    if ignore_case {
        codes = with_other_case(codes);
    }
    let non_ascii = non_ascii.min(NON_ASCII);
    if negate {
        (codes.map(|code| !code), NON_ASCII - non_ascii)
    } else {
        (codes, non_ascii)
    }
}

/// `sum()` of floats, which Python (3.12 and later) adds up with Neumaier's compensated
/// summation.
fn python_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return 0.0;
    };
    let mut sum = 0.0 + first;
    let mut compensation = 0.0;
    for value in values {
        let total = sum + value;
        if sum.abs() >= value.abs() {
            compensation += (sum - total) + value;
        } else {
            compensation += (value - total) + sum;
        }
        sum = total;
    }
    if compensation != 0.0 && compensation.is_finite() {
        sum += compensation;
    }
    sum
}

/// The bits of matching any of alternatives with these bits: chances add up.
pub(crate) fn either(bits: impl IntoIterator<Item = f64>) -> f64 {
    let mut alternatives: Vec<f64> = bits.into_iter().collect();
    alternatives.sort_by(f64::total_cmp);
    let Some(&most_likely) = alternatives.first() else {
        return 0.0;
    };
    // log2(1 / the sum of the chances), relative to the most likely alternative so that the
    // chances of very rare alternatives do not round to 0
    let chance = python_sum(
        alternatives
            .iter()
            .map(|other| 2.0f64.powf(most_likely - other)),
    );
    let bits = most_likely - chance.log2();
    if bits > 0.0 {
        bits
    } else {
        0.0
    }
}

/// The bits of a parsed regex.
fn bits(tokens: &[Op], ignore_case: bool) -> f64 {
    let mut total = 0.0;
    for (index, op) in tokens.iter().enumerate() {
        match op {
            Op::Literal(code) => total += characters_bits(&literal(*code, ignore_case)),
            Op::In(items) => total += characters_bits(&class(items, ignore_case)),
            Op::Repeat { min, item } => total += *min as f64 * bits(item, ignore_case),
            Op::Subpattern {
                add_flags,
                del_flags,
                pattern,
                ..
            } => {
                // A group, maybe with flags: (?i:...)
                let item_ignore_case = (ignore_case || add_flags & FLAG_IGNORECASE != 0)
                    && del_flags & FLAG_IGNORECASE == 0;
                total += bits(pattern, item_ignore_case);
            }
            Op::Branch(items) => total += either(items.iter().map(|item| bits(item, ignore_case))),
            Op::GroupRefExists { yes, no } => {
                // (?(group)yes|no)
                total += either([
                    bits(yes, ignore_case),
                    bits(no.as_deref().unwrap_or(&[]), ignore_case),
                ])
            }
            Op::AtomicGroup(pattern) => total += bits(pattern, ignore_case),
            Op::Assert {
                lookahead: true,
                pattern,
            } => {
                // The lookahead and the rest of the regex match the same text
                let lookahead = bits(pattern, ignore_case);
                let rest = bits(&tokens[index + 1..], ignore_case);
                return total + if rest > lookahead { rest } else { lookahead };
            }
            // Anything else matches any character (., [^\n]) or does not match a character
            // (anchors, lookbehinds, negative lookarounds) or is a backreference: 0 bits
            _ => {}
        }
    }
    total
}

/// A regex, or a list of regexes of which any can match ("Regex" in regex.json).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Regexes<'a> {
    One(&'a str),
    Any(&'a [String]),
}

/// The number of bits of information that a regex requires of the text that it matches,
/// log2(1 / the chance that random text matches it). An error if the regex is not a
/// valid regex.
pub(crate) fn specificity(regex: &str) -> Result<f64, ReError> {
    let (pattern, flags) = parse_regex(regex)?;
    Ok(bits(&pattern, flags & FLAG_IGNORECASE != 0))
}

/// The specificity of a regex or of a list of regexes.
pub(crate) fn specificity_of(regexes: Regexes<'_>) -> Result<f64, ReError> {
    match regexes {
        Regexes::One(regex) => specificity(regex),
        Regexes::Any(regexes) => Ok(either(
            regexes
                .iter()
                .map(|regex| specificity(regex))
                .collect::<Result<Vec<_>, _>>()?,
        )),
    }
}

/// The rarity of a regex with this specificity in bits: bits / 20, at most 1, rounded half
/// up to one decimal place like the rarities in regex.json.
pub(crate) fn rarity(bits: f64) -> f64 {
    (bits * 10.0 / RARITY_1_BITS + 0.5).floor().min(10.0) / 10.0
}

/// The rarity that a regex should have.
#[cfg(test)]
fn estimate_rarity(regex: &str) -> Result<f64, ReError> {
    specificity(regex).map(rarity)
}

/// The rarity of a regex of the database, its estimate and its bits.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub(crate) name: String,
    /// The number as the file writes it, an int (1) or a float (0.5)
    pub(crate) rarity: serde_json::Number,
    pub(crate) estimate: f64,
    pub(crate) bits: f64,
}

impl Row {
    fn rarity(&self) -> f64 {
        self.rarity.as_f64().unwrap_or(0.0)
    }
}

/// regex.json, then the area files.
pub(crate) fn regex_files() -> Vec<std::path::PathBuf> {
    let regexes = data().join("regexes");
    std::iter::once(data().join("regex.json"))
        .chain(
            AREAS
                .iter()
                .map(|area| regexes.join(format!("{area}.json"))),
        )
        .collect()
}

/// `round(x, 6)`: Python rounds the exact value of the float, like Rust's formatting.
fn round6(x: f64) -> f64 {
    format!("{x:.6}").parse().unwrap_or(x)
}

/// The rarity and the estimated rarity of the regexes in regex.json and the area files, in
/// the order of the files, whose rarity differs from the estimate by at least
/// `min_difference`.
pub(crate) fn database_rows(min_difference: f64) -> Result<Vec<Row>, Failure> {
    let mut rows = Vec::new();
    for path in regex_files() {
        let text = std::fs::read_to_string(&path)?;
        let entries: Vec<serde_json::Value> = serde_json::from_str(&text)
            .map_err(|error| Failure::new(format!("{}: {error}", path.display())))?;
        for entry in entries {
            let name = entry["Name"].as_str().unwrap_or_default().to_string();
            let invalid = || Failure::new(format!("{}: invalid entry {name:?}", path.display()));
            let picked = match &entry["Rarity"] {
                serde_json::Value::Number(number) => number.clone(),
                _ => return Err(invalid()),
            };
            let regexes: Vec<String>;
            let regex = match &entry["Regex"] {
                serde_json::Value::String(regex) => Regexes::One(regex),
                serde_json::Value::Array(list) => {
                    regexes = list
                        .iter()
                        .map(|regex| regex.as_str().map(str::to_string).ok_or_else(invalid))
                        .collect::<Result<_, _>>()?;
                    Regexes::Any(&regexes)
                }
                _ => return Err(invalid()),
            };
            let bits = specificity_of(regex)
                .map_err(|error| Failure::new(format!("{name}: invalid regex: {error}")))?;
            let row = Row {
                name,
                rarity: picked,
                estimate: rarity(bits),
                bits,
            };
            // Rarities are multiples of 0.1, round away the float errors
            if round6((row.rarity() - row.estimate).abs()) >= min_difference {
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

/// A number as Python's `f"{number:g}"` writes it: 6 significant digits, without the
/// trailing zeros.
pub(crate) fn format_g(number: f64) -> String {
    if number == 0.0 {
        return if number.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let scientific = format!("{number:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let strip = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text.to_string()
        }
    };
    if !(-4..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", strip(mantissa), exponent.abs())
    } else {
        let decimals = (5 - exponent) as usize;
        strip(&format!("{number:.decimals$}"))
    }
}

/// A JSON number like Python's `f"{number:g}"` of the int or float that it reads.
fn format_number(number: &serde_json::Number) -> String {
    match number.as_i64() {
        Some(int) if !number.is_f64() => format!("{int}"),
        _ => format_g(number.as_f64().unwrap_or(0.0)),
    }
}

/// Columns of numbers, aligned to the right, then a column of text.
fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let lines: Vec<Vec<String>> = std::iter::once(header.iter().map(|h| h.to_string()).collect())
        .chain(rows.iter().cloned())
        .collect();
    let widths: Vec<usize> = (0..header.len() - 1)
        .map(|i| {
            lines
                .iter()
                .map(|line| line[i].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    lines
        .iter()
        .map(|line| {
            let mut cells: Vec<String> = widths
                .iter()
                .zip(line)
                .map(|(&width, cell)| format!("{cell:>width$}"))
                .collect();
            cells.push(line[line.len() - 1].clone());
            cells.join("  ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The options of the task.
#[derive(Debug, Default, PartialEq)]
struct Options {
    regexes: Vec<String>,
    database: bool,
    min_difference: f64,
}

/// The options as argparse reads them; `None` for --help.
fn parse_args(args: &[String]) -> Result<Option<Options>, Failure> {
    let usage = |message: String| Failure::usage(USAGE, PROG, message);
    let mut options = Options::default();
    let mut args = args.iter();
    let mut only_positional = false;
    while let Some(arg) = args.next() {
        if only_positional || !arg.starts_with('-') || arg == "-" {
            options.regexes.push(arg.clone());
            continue;
        }
        let min_difference = match arg.as_str() {
            "--" => {
                only_positional = true;
                continue;
            }
            "-h" | "--help" => return Ok(None),
            "--database" => {
                options.database = true;
                continue;
            }
            "--min-difference" => args
                .next()
                .ok_or_else(|| usage("argument --min-difference: expected one argument".into()))?,
            _ => match arg.strip_prefix("--min-difference=") {
                Some(value) => value,
                None => return Err(usage(format!("unrecognized arguments: {arg}"))),
            },
        };
        options.min_difference = min_difference.trim().parse().map_err(|_| {
            usage(format!(
                "argument --min-difference: invalid float value: '{min_difference}'"
            ))
        })?;
    }
    if options.regexes.is_empty() && !options.database {
        return Err(usage("give a regex or --database".into()));
    }
    Ok(Some(options))
}

/// What the task prints.
fn output(args: &[String]) -> Result<Option<String>, Failure> {
    let Some(options) = parse_args(args)? else {
        return Ok(None);
    };
    let mut tables = Vec::new();
    if !options.regexes.is_empty() {
        let mut estimates = Vec::new();
        for regex in &options.regexes {
            let bits = specificity(regex).map_err(|error| {
                let mut error_text = error.to_string();
                if regex.contains('\n') {
                    let before: String = regex.chars().take(error.pos).collect();
                    let line = before.matches('\n').count() + 1;
                    let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
                    error_text.push_str(&format!(" (line {line}, column {column})"));
                }
                Failure::usage(
                    USAGE,
                    PROG,
                    format!("invalid regex {}: {error_text}", pyjson::repr(regex)),
                )
            })?;
            estimates.push(vec![
                format_g(rarity(bits)),
                format!("{bits:.1}"),
                regex.clone(),
            ]);
        }
        tables.push(table(&["Estimate", "Bits", "Regex"], &estimates));
    }
    if options.database {
        let comparisons: Vec<Vec<String>> = database_rows(options.min_difference)?
            .into_iter()
            .map(|row| {
                vec![
                    format_number(&row.rarity),
                    format_g(row.estimate),
                    format!("{:.1}", row.bits),
                    row.name,
                ]
            })
            .collect();
        tables.push(table(&["Rarity", "Estimate", "Bits", "Name"], &comparisons));
    }
    Ok(Some(tables.join("\n\n")))
}

pub(crate) fn main(args: &[String]) -> Result<(), Failure> {
    match output(args)? {
        None => print!("{HELP}"),
        Some(output) => println!("{output}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter() -> f64 {
        26f64.log2()
    }
    fn digit() -> f64 {
        10f64.log2()
    }
    fn separator() -> f64 {
        (59.0f64 / 4.0).log2()
    }
    fn symbol() -> f64 {
        59f64.log2()
    }

    /// `pytest.approx()`
    fn assert_approx(actual: f64, expected: f64, what: &str) {
        let tolerance = (expected.abs() * 1e-6).max(1e-12);
        assert!(
            (actual - expected).abs() <= tolerance,
            "{what}: {actual} != {expected}"
        );
    }

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn test_specificity() {
        let (l, d, sep, sym) = (letter(), digit(), separator(), symbol());
        let cases: &[(&str, f64)] = &[
            // Fixed characters
            ("^(a)$", l),
            ("^(Z)$", l),
            ("(?i)^(a)$", l),
            ("^(7)$", d),
            ("^(-)$", sep),
            ("^( )$", sep),
            ("^(@)$", sym),
            ("^(\\{)$", sym),
            ("^(\u{b0})$", sym),
            ("^(ghp_)$", 3.0 * l + sep),
            // Character classes: the largest share of a kind of characters
            ("^([13])$", (10.0f64 / 2.0).log2()),
            ("^([a-f])$", (26.0f64 / 6.0).log2()),
            ("(?i)^([A-F])$", (26.0f64 / 6.0).log2()),
            ("^([aB])$", l),
            ("(?i)^([aB])$", (26.0f64 / 2.0).log2()),
            ("^((?i:[aB]))$", (26.0f64 / 2.0).log2()),
            ("(?i)^((?-i:[aB]))$", l),
            ("^([@#])$", (59.0f64 / 2.0).log2()),
            ("^([-.])$", (59.0f64 / 8.0).log2()),
            ("^([0-9a-f])$", 0.0),
            ("^([0-9a-fA-F])$", 0.0),
            ("^([A-Za-z0-9+/=])$", 0.0),
            ("^([a-z])$", 0.0),
            ("^(\\d)$", 0.0),
            ("^(\\w)$", 0.0),
            ("^(\\D)$", 0.0),
            ("^(\\S)$", 0.0),
            ("^(.)$", 0.0),
            ("^([^a])$", 0.0),
            ("^([^\\n])$", 0.0),
            ("^([^\\d])$", 0.0),
            ("^([^\\x00-\\x7f])$", 0.0),
            ("^([\u{400}-\u{4ff}])$", 0.0),
            // Repeats count their minimum
            ("^(a{3})$", 3.0 * l),
            ("^(a{2,5})$", 2.0 * l),
            ("^(a+)$", l),
            ("^(a+?)$", l),
            ("^(a?)$", 0.0),
            ("^(a*)$", 0.0),
            ("^(a{0,30})$", 0.0),
            ("^((?:ab){2})$", 4.0 * l),
            ("^([0-9a-f]{40})$", 0.0),
            // The chances of alternatives add up
            ("^(abc|xyz)$", 3.0 * l - 1.0),
            ("^(abc|xy)$", -(26f64.powi(-3) + 26f64.powi(-2)).log2()),
            ("^(abc|[0-9]+)$", 0.0),
            ("^(a|)$", 0.0),
            ("^((a)?(?(2)b|c))$", l - 1.0),
            ("^((a)?(?(2)b))$", 0.0),
            // Only the rarer of a lookahead and what follows it counts
            ("^((?=abc)[a-z]+)$", 3.0 * l),
            ("^((?=a)abc)$", 3.0 * l),
            ("^((?=[a-z])abc)$", 3.0 * l),
            ("^(x(?=abc)[a-z]+)$", 4.0 * l),
            // Lookbehinds, negative lookarounds, anchors and backreferences
            ("^((?<=x)abc)$", 3.0 * l),
            ("^((?<![a-z])abc(?![a-z]))$", 3.0 * l),
            ("^(\\babc\\b)$", 3.0 * l),
            ("^((a)\\2)$", l),
            ("abc", 3.0 * l),
        ];
        for &(regex, bits) in cases {
            assert_approx(specificity(regex).unwrap(), bits, regex);
        }
    }

    #[test]
    fn specificity_of_a_list_of_regexes_is_any_of_them() {
        let list = strings(&["^(abc)$", "^(xyz)$"]);
        assert_approx(
            specificity_of(Regexes::Any(&list)).unwrap(),
            specificity("^(abc|xyz)$").unwrap(),
            "list",
        );
        let one = strings(&["^(abc)$"]);
        assert_approx(
            specificity_of(Regexes::Any(&one)).unwrap(),
            3.0 * letter(),
            "one",
        );
        assert_eq!(specificity_of(Regexes::Any(&[])).unwrap(), 0.0);
    }

    #[test]
    fn specificity_of_atomic_groups_and_possessive_repeats() {
        for (regex, bits) in [
            ("^((?>abc))$", 3.0 * letter()),
            ("^(a++)$", letter()),
            ("^(a{2}+)$", 2.0 * letter()),
        ] {
            assert_approx(specificity(regex).unwrap(), bits, regex);
        }
    }

    #[test]
    fn specificity_of_very_rare_alternatives() {
        // The chances of 2 alternatives of 2000 bits are not rounded down to 0
        assert_approx(
            specificity("^(a{426}|b{426})$").unwrap(),
            426.0 * letter() - 1.0,
            "a{426}|b{426}",
        );
    }

    #[test]
    fn specificity_of_an_invalid_regex() {
        assert!(specificity("^(abc$").is_err());
    }

    #[test]
    fn invalid_regexes_like_python() {
        // The messages of Python's re
        for (regex, message) in [
            ("^(abc$", "missing ), unterminated subpattern at position 1"),
            ("a)", "unbalanced parenthesis at position 1"),
            ("[a", "unterminated character set at position 0"),
            ("*a", "nothing to repeat at position 0"),
            ("a**", "multiple repeat at position 2"),
            ("[z-a]", "bad character range z-a at position 1"),
            ("\\q", "bad escape \\q at position 0"),
            ("a{3,2}", "min repeat greater than max repeat at position 2"),
            (
                "(?P<1a>x)",
                "bad character in group name '1a' at position 4",
            ),
            ("(?P=n)", "unknown group name 'n' at position 4"),
            ("(a)\\2", "invalid group reference 2 at position 4"),
            ("(?z)", "unknown extension ?z at position 1"),
            (
                "a(?i)",
                "global flags not at the start of the expression at position 1",
            ),
            ("\\", "bad escape (end of pattern) at position 0"),
            ("(?<=a", "missing ), unterminated subpattern at position 0"),
        ] {
            assert_eq!(
                specificity(regex).unwrap_err().to_string(),
                message,
                "{regex}"
            );
        }
    }

    #[test]
    fn test_rarity() {
        for (bits, expected) in [
            (0.0, 0.0),
            (0.99, 0.0),
            (1.0, 0.1), // 0.05 is rounded up
            (6.0, 0.3),
            (9.9, 0.5),
            (10.0, 0.5),
            (14.0, 0.7),
            (18.99, 0.9),
            (19.0, 1.0),
            (20.0, 1.0),
            (315.0, 1.0),
        ] {
            assert_eq!(rarity(bits), expected, "{bits}");
        }
    }

    #[test]
    fn test_estimate_rarity() {
        for (regex, expected) in [
            // Contains a word that is unique to it
            (
                "^(-----BEGIN PGP PUBLIC KEY BLOCK-----[a-zA-Z0-9/+=\\n]+\
                 -----END PGP PUBLIC KEY BLOCK-----)$",
                1.0,
            ),
            (
                "(?i)^(xox[pboa]-[0-9]{12}-[0-9]{12}-[0-9]{12}-[a-z0-9]{32})$",
                1.0,
            ),
            ("^(ghp_[0-9a-zA-Z]{36})$", 0.9),
            // A few specific characters
            ("^(SK[0-9a-fA-F]{32})$", 0.5),
            ("(?i)^(0x[a-f0-9]{40})$", 0.4),
            // Almost no specific characters
            ("^([0-9a-f]{40})$", 0.0),
            ("^([0-9]{10})$", 0.0),
            ("^(.*)$", 0.0),
        ] {
            assert_eq!(estimate_rarity(regex).unwrap(), expected, "{regex}");
        }
    }

    fn database() -> Vec<serde_json::Value> {
        regex_files()
            .iter()
            .flat_map(|path| {
                let text = std::fs::read_to_string(path).unwrap();
                serde_json::from_str::<Vec<serde_json::Value>>(&text).unwrap()
            })
            .collect()
    }

    #[test]
    fn database_rows_are_the_regexes_of_regex_json() {
        // The same files as the crate loads (REGEX_AREA_FILES of src/data.rs)
        let source = std::fs::read_to_string(crate::root().join("src").join("data.rs")).unwrap();
        let start = source.find("REGEX_AREA_FILES").unwrap();
        let area = regex::Regex::new(r#"\(\s*"(\w+)",\s*include_str!\("\.\./pywhat/Data/regexes/"#)
            .unwrap();
        let areas: Vec<&str> = area
            .captures_iter(&source[start..])
            .map(|captures| captures.get(1).unwrap().as_str())
            .collect();
        assert_eq!(areas, AREAS);

        let database = database();
        let rows = database_rows(0.0).unwrap();
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        let expected: Vec<&str> = database
            .iter()
            .map(|entry| entry["Name"].as_str().unwrap())
            .collect();
        assert_eq!(names, expected);
        for (row, entry) in rows.iter().zip(&database) {
            assert_eq!(
                serde_json::Value::Number(row.rarity.clone()),
                entry["Rarity"]
            );
            assert!(row.bits >= 0.0, "{}", row.name);
            assert_eq!(row.estimate, rarity(row.bits), "{}", row.name);
        }
    }

    #[test]
    fn database_rows_with_a_min_difference() {
        let rows = database_rows(0.3).unwrap();
        assert!(!rows.is_empty() && rows.len() < database_rows(0.0).unwrap().len());
        for row in rows {
            assert!(
                round6((row.rarity() - row.estimate).abs()) >= 0.3,
                "{}",
                row.name
            );
        }
    }

    #[test]
    fn estimates_agree_with_the_rarities_in_regex_json() {
        // The estimates are close to the rarities that were picked by hand
        let rows = database_rows(0.0).unwrap();
        let close = rows
            .iter()
            .filter(|row| (row.rarity() - row.estimate).abs() <= 0.3 + 1e-9)
            .count();
        assert!(close as f64 >= rows.len() as f64 * 2.0 / 3.0);

        let mean =
            |rows: Vec<&Row>| rows.iter().map(|row| row.estimate).sum::<f64>() / rows.len() as f64;
        let rare = mean(rows.iter().filter(|row| row.rarity() == 1.0).collect());
        let common = mean(rows.iter().filter(|row| row.rarity() <= 0.2).collect());
        assert!(rare - common >= 0.5);
    }

    #[test]
    fn main_with_regexes() {
        let output = output(&strings(&["^(ghp_[0-9a-zA-Z]{36})$", "^([0-9]{10})$"]))
            .unwrap()
            .unwrap();
        assert_eq!(
            output.lines().collect::<Vec<_>>(),
            [
                "Estimate  Bits  Regex",
                "     0.9  18.0  ^(ghp_[0-9a-zA-Z]{36})$",
                "       0   0.0  ^([0-9]{10})$",
            ]
        );
    }

    #[test]
    fn main_with_database() {
        let output = output(&strings(&["--database"])).unwrap().unwrap();
        let lines: Vec<&str> = output.lines().collect();
        assert_eq!(
            lines[0].split_whitespace().collect::<Vec<_>>(),
            ["Rarity", "Estimate", "Bits", "Name"]
        );
        assert_eq!(lines.len(), database_rows(0.0).unwrap().len() + 1);
        assert!(lines.iter().any(|line| line.ends_with("  PGP Public Key")));
    }

    #[test]
    fn main_with_database_and_min_difference() {
        let output = output(&strings(&["--database", "--min-difference", "0.3"]))
            .unwrap()
            .unwrap();
        assert_eq!(
            output.lines().count(),
            database_rows(0.3).unwrap().len() + 1
        );
    }

    #[test]
    fn main_with_regex_and_database() {
        let output = output(&strings(&["^(abc)$", "--database"]))
            .unwrap()
            .unwrap();
        let tables: Vec<&str> = output.split("\n\n").collect();
        assert_eq!(tables[0].lines().next(), Some("Estimate  Bits  Regex"));
        assert!(tables[1].starts_with("Rarity  Estimate"));
    }

    #[test]
    fn main_errors() {
        for args in [&[][..], &["^(abc$"]] {
            let failure = output(&strings(args)).unwrap_err();
            assert_eq!(failure.code, 2);
            assert!(failure.message.starts_with(USAGE), "{}", failure.message);
        }
        assert_eq!(
            output(&strings(&["^(abc$"])).unwrap_err().message,
            format!(
                "{USAGE}{PROG}: error: invalid regex '^(abc$': missing ), unterminated \
                 subpattern at position 1"
            )
        );
        assert_eq!(
            output(&strings(&["a\n(b"])).unwrap_err().message,
            format!(
                "{USAGE}{PROG}: error: invalid regex 'a\\n(b': missing ), unterminated \
                 subpattern at position 2 (line 2, column 1)"
            )
        );
        assert_eq!(output(&strings(&["-h"])).unwrap(), None);
        assert_eq!(
            output(&strings(&["--min-difference", "x"]))
                .unwrap_err()
                .code,
            2
        );
    }

    #[test]
    fn numbers_like_python() {
        for (number, python) in [
            (0.0, "0"),
            (1.0, "1"),
            (0.5, "0.5"),
            (0.30000000000000004, "0.3"),
            (123456.0, "123456"),
            (1234567.0, "1.23457e+06"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
        ] {
            assert_eq!(format_g(number), python, "{number}");
        }
        assert_eq!(round6(0.30000000000000004), 0.3);
        assert_eq!(either([]), 0.0);
    }
}
