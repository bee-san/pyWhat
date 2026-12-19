//! The cells of a table in wikitext, as wikitextparser's `parse(text).tables[0].data()`
//! gives them, which scripts/get_file_sigs.py used.
//!
//! Like wikitextparser, the table is found and split into cells in a "shadow" of the text,
//! where the markup that can contain `|`, `!` or line breaks without them separating cells
//! is masked: comments, extension tags (`<ref>`, `<nowiki>`, ...), templates (`{{...}}`),
//! wikilinks (`[[...]]`) and HTML tags. The cells are then the spans of the text that the
//! cells of the shadow are, stripped, with rowspan and colspan applied. Each character of
//! the text is a byte of the shadow (`?` if it is not ASCII), so that the spans of the
//! shadow are spans of the text.

/// A cell: the span of its attributes (`rowspan="2"` in `| rowspan="2" |0`), if it has
/// any, and the span of its data.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cell {
    attrs: Option<(usize, usize)>,
    data: (usize, usize),
    end: usize,
    sep: u8,
}

const UNPARSABLE_TAGS: [&str; 20] = [
    "ce",
    "charinsert",
    "chem",
    "graph",
    "hiero",
    "languages",
    "mapframe",
    "maplink",
    "math",
    "nowiki",
    "pagelist",
    "pagequality",
    "pages",
    "pre",
    "score",
    "source",
    "syntaxhighlight",
    "templatedata",
    "templatestyles",
    "timeline",
];

const PARSABLE_TAGS: [&str; 12] = [
    "categorytree",
    "gallery",
    "imagemap",
    "includeonly",
    "indicator",
    "inputbox",
    "noinclude",
    "onlyinclude",
    "poem",
    "ref",
    "references",
    "section",
];

const HTML_TAGS: [&str; 58] = [
    "abbr",
    "b",
    "bdi",
    "bdo",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "data",
    "dd",
    "del",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "font",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "q",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "s",
    "samp",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "td",
    "th",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
];

/// The schemes of external links, which `[[` does not start a wikilink before.
const LINK_SCHEMES: [&str; 27] = [
    "bitcoin:",
    "ftp://",
    "ftps://",
    "geo:",
    "git://",
    "gopher://",
    "http://",
    "https://",
    "irc://",
    "ircs://",
    "magnet:",
    "mailto:",
    "mms://",
    "news:",
    "nntp://",
    "redis://",
    "sftp://",
    "sip:",
    "sips:",
    "sms:",
    "ssh://",
    "svn://",
    "tel:",
    "telnet://",
    "urn:",
    "worldwind://",
    "xmpp:",
];

/// `\s` of a bytes regex.
fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// The space characters of HTML attributes (and `\0`).
fn is_attr_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0c | b'\r' | 0)
}

fn at(shadow: &[u8], index: usize) -> Option<u8> {
    shadow.get(index).copied()
}

/// The length of the line break (`\R`) at `index`, 0 if there is none.
fn line_break(shadow: &[u8], index: usize) -> usize {
    match at(shadow, index) {
        Some(b'\r') if at(shadow, index + 1) == Some(b'\n') => 2,
        Some(b'\n' | 0x0b | 0x0c | b'\r') => 1,
        _ => 0,
    }
}

/// `MARKUP`: the characters of markup in a masked span.
fn translate_markup(shadow: &mut [u8]) {
    for byte in shadow {
        *byte = match *byte {
            b'=' => 1,
            b'[' => 2,
            b']' => 3,
            b'|' | b'\'' | b'{' | b'}' => b'_',
            other => other,
        };
    }
}

/// The name of a tag at `index` (after `<` or `</`): the letters and digits there, if the
/// name is one of `names` (lowercased if `ignore_case`).
fn tag_name(shadow: &[u8], index: usize, names: &[&str], ignore_case: bool) -> Option<usize> {
    let length = shadow[index.min(shadow.len())..]
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
        .count();
    let name = &shadow[index..index + length];
    let found = names.iter().any(|candidate| {
        if ignore_case {
            candidate.as_bytes().eq_ignore_ascii_case(name)
        } else {
            candidate.as_bytes() == name
        }
    });
    (length > 0 && found).then_some(length)
}

/// `extract_tag_extensions()`: masks the comments (with `\0`) and the extension tags in
/// `shadow[start..end]`.
fn extract_tag_extensions(shadow: &mut [u8], start: usize, end: usize) {
    let mut i = start;
    while i < end {
        if shadow[i] != b'<' {
            i += 1;
            continue;
        }
        if shadow[i + 1..end].starts_with(b"!--") {
            let close = find(&shadow[..end], b"-->", i + 4).map_or(end, |close| close + 3);
            shadow[i..close].fill(0);
            i = close;
            continue;
        }
        let name_start = i + 1;
        let letters = shadow[name_start..end]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
        let name = shadow[name_start..name_start + letters].to_ascii_lowercase();
        let parsable = PARSABLE_TAGS.iter().any(|tag| tag.as_bytes() == name);
        let unparsable = UNPARSABLE_TAGS.iter().any(|tag| tag.as_bytes() == name);
        let after_name = name_start + letters;
        let follows = at(&shadow[..end], after_name)
            .is_some_and(|byte| is_space(byte) || byte == b'>' || byte == b'/');
        if !(parsable || unparsable) || !follows {
            i += 1;
            continue;
        }
        let Some(close) = shadow[after_name..end].iter().position(|&b| b == b'>') else {
            i += 1;
            continue;
        };
        let close = after_name + close;
        let (content, tag_end) = if shadow[close - 1] == b'/' {
            (None, close + 1)
        } else {
            match end_tag(shadow, close + 1, end, &name) {
                Some((content_end, tag_end)) => (Some((close + 1, content_end)), tag_end),
                None => {
                    i += 1;
                    continue;
                }
            }
        };
        if unparsable {
            shadow[i..tag_end].fill(b'_');
        } else {
            if let Some((content_start, content_end)) = content {
                extract_tag_extensions(shadow, content_start, content_end);
            }
            parse_sub_spans(shadow, i, tag_end);
            translate_markup(&mut shadow[i..tag_end]);
        }
        i = tag_end;
    }
}

/// The first `</name\s*>` from `from`, case-insensitively: where it starts and ends.
fn end_tag(shadow: &[u8], from: usize, end: usize, name: &[u8]) -> Option<(usize, usize)> {
    let mut k = from;
    while k + 2 + name.len() <= end {
        if shadow[k] == b'<'
            && shadow[k + 1] == b'/'
            && shadow[k + 2..k + 2 + name.len()].eq_ignore_ascii_case(name)
        {
            let mut j = k + 2 + name.len();
            while j < end && is_space(shadow[j]) {
                j += 1;
            }
            if j < end && shadow[j] == b'>' {
                return Some((k, j + 1));
            }
        }
        k += 1;
    }
    None
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from > haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|position| from + position)
}

/// The spans of the HTML start and end tags (`<code>`, `</code>`, `<br />`) in
/// `shadow[start..end]`.
fn html_tags(shadow: &[u8], start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut tags = Vec::new();
    let mut i = start;
    while i < end {
        if shadow[i] != b'<' {
            i += 1;
            continue;
        }
        let closing = at(shadow, i + 1) == Some(b'/');
        let name_start = i + 1 + usize::from(closing);
        let Some(length) = tag_name(&shadow[..end], name_start, &HTML_TAGS, false) else {
            i += 1;
            continue;
        };
        let after = name_start + length;
        let tag_end = if closing {
            match at(&shadow[..end], after) {
                Some(b'>') => Some(after + 1),
                Some(byte) if is_attr_space(byte) => shadow[after..end]
                    .iter()
                    .position(|&b| b == b'>')
                    .map(|close| after + close + 1),
                _ => None,
            }
        } else {
            shadow[after..end]
                .iter()
                .position(|&b| b == b'>')
                .map(|close| after + close + 1)
        };
        match tag_end {
            Some(tag_end) => {
                tags.push((i, tag_end));
                i = tag_end;
            }
            None => i += 1,
        }
    }
    tags
}

/// `_parse_sub_spans()`: masks the wikilinks, parameters, templates and HTML tags in
/// `shadow[start..end]`.
fn parse_sub_spans(shadow: &mut [u8], start: usize, end: usize) {
    let tags = html_tags(shadow, start, end);
    for &(tag_start, tag_end) in &tags {
        for byte in &mut shadow[tag_start..tag_end] {
            if matches!(*byte, b'[' | b']') {
                *byte = b'_';
            }
        }
    }
    loop {
        while mask_wikilinks_and_parameters(shadow, start, end) {}
        if !mask_templates(shadow, start, end) {
            break;
        }
    }
    for &(tag_start, tag_end) in &tags {
        for byte in &mut shadow[tag_start..tag_end] {
            if matches!(*byte, b'|' | b'{' | b'}' | b'\r' | b'\n') {
                *byte = b'_';
            }
        }
    }
}

/// Skips `\0`s from `index`.
fn skip_nul(shadow: &[u8], mut index: usize, end: usize) -> usize {
    while index < end && shadow[index] == 0 {
        index += 1;
    }
    index
}

/// The end of the wikilink that starts at `start` (`[[`), if one does.
fn wikilink_end(shadow: &[u8], start: usize, end: usize) -> Option<usize> {
    // Not after an odd number of [
    let mut before = 0;
    let mut k = start;
    while k > 0 {
        k -= 1;
        match shadow[k] {
            b'[' => before += 1,
            0 => {}
            _ => break,
        }
    }
    if before % 2 == 1 {
        return None;
    }
    let mut i = skip_nul(shadow, start + 1, end);
    if at(&shadow[..end], i) != Some(b'[') {
        return None;
    }
    i += 1;
    // Not an external link: [[http://...
    let mut j = i;
    while j < end && matches!(shadow[j], b' ' | 0) {
        j += 1;
    }
    let url = |byte: u8| {
        !matches!(
            byte,
            b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'<' | b'>' | b'[' | b']'
        )
    };
    if LINK_SCHEMES.iter().any(|scheme| {
        shadow[j..end].starts_with(scheme.as_bytes())
            && at(&shadow[..end], j + scheme.len()).is_some_and(url)
    }) {
        return None;
    }
    let title = |byte: u8| !matches!(byte, b'|' | b'{' | b'}' | b'[' | 2 | b']' | 3 | b'<' | b'>');
    while i < end && title(shadow[i]) && !matches!(shadow[i], b'\r' | b'\n') {
        i += 1;
    }
    let text = |byte: u8| !matches!(byte, b'[' | b']' | b'|');
    while at(&shadow[..end], i) == Some(b'|') {
        i += 1;
        if at(&shadow[..end], i) == Some(b'[') && shadow[i - 1] != b'[' {
            i += 1;
        }
        if at(&shadow[..end], i) == Some(b']') && shadow[i - 1] != b']' {
            i += 1;
        }
        // A single pair of brackets: [[a|[b]]]
        let mut j = i;
        while j < end && text(shadow[j]) {
            j += 1;
        }
        if at(&shadow[..end], j) == Some(b'[') {
            let mut k = j + 1;
            while k < end && text(shadow[k]) {
                k += 1;
            }
            if at(&shadow[..end], k) == Some(b']') {
                let mut closing = 0;
                let mut m = k + 1;
                while closing < 3 {
                    m = skip_nul(shadow, m, end);
                    if at(&shadow[..end], m) != Some(b']') {
                        break;
                    }
                    closing += 1;
                    m += 1;
                }
                if closing < 3 {
                    i = k + 1;
                }
            }
        }
        while i < end && text(shadow[i]) {
            i += 1;
        }
    }
    if at(&shadow[..end], i) != Some(b']') {
        return None;
    }
    let i = skip_nul(shadow, i + 1, end);
    (at(&shadow[..end], i) == Some(b']')).then_some(i + 1)
}

/// The end of the parameter that starts at `start` (`{{{`), if one does.
fn parameter_end(shadow: &[u8], start: usize, end: usize) -> Option<usize> {
    if !shadow[start..end].starts_with(b"{{{") {
        return None;
    }
    let content = start + 3;
    let mut i = content;
    while i < end {
        let single = match shadow[i] {
            b'}' => shadow[i - 1] != b'}' && at(&shadow[..end], i + 1) != Some(b'}'),
            b'{' => shadow[i - 1] != b'{',
            _ => true,
        };
        if !single {
            break;
        }
        i += 1;
    }
    (i > content && shadow[i..end].starts_with(b"}}}")).then_some(i + 3)
}

/// Masks the innermost wikilinks and parameters, the way wikitextparser does in one pass.
/// Whether there were any.
fn mask_wikilinks_and_parameters(shadow: &mut [u8], start: usize, end: usize) -> bool {
    let mut found = Vec::new();
    let mut i = start;
    while i < end {
        if shadow[i] == b'[' {
            if let Some(link_end) = wikilink_end(shadow, i, end) {
                found.push((i, link_end, true));
                i = link_end;
                continue;
            }
        } else if shadow[i] == b'{' {
            if let Some(parameter_end) = parameter_end(shadow, i, end) {
                found.push((i, parameter_end, false));
                i = parameter_end;
                continue;
            }
        }
        i += 1;
    }
    for &(link_start, link_end, wikilink) in found.iter().rev() {
        parse_sub_spans(shadow, link_start + 2, link_end - 2);
        if wikilink {
            translate_markup(&mut shadow[link_start..link_end]);
        } else {
            shadow[link_start..link_end].fill(b'_');
        }
    }
    !found.is_empty()
}

/// `ARGS`: `|` and arguments without `{{` or `}}`, from `i`.
fn arguments_end(shadow: &[u8], mut i: usize, end: usize) -> usize {
    if at(&shadow[..end], i) != Some(b'|') {
        return i;
    }
    i += 1;
    while i < end {
        match shadow[i] {
            b'{' if at(&shadow[..end], i + 1) == Some(b'{') => break,
            b'}' if at(&shadow[..end], i + 1) == Some(b'}') => break,
            _ => i += 1,
        }
    }
    i
}

/// The template or parser function that starts at `start` (`{{`): its end, and whether
/// its name is invalid.
fn template_end(shadow: &[u8], start: usize, end: usize) -> Option<(usize, bool)> {
    if !shadow[start..end].starts_with(b"{{") {
        return None;
    }
    let closes = |i: usize| shadow[i.min(end)..end].starts_with(b"}}");
    let blank = |byte: u8| is_space(byte) || byte == 0;
    let mut i = start + 2;
    while i < end && blank(shadow[i]) {
        i += 1;
    }
    // A parser function: {{#if:...}}
    if at(&shadow[..end], i) == Some(b'#') {
        let mut j = i + 1;
        while j < end && !matches!(shadow[j], b'{' | b'}' | b':' | b'|') && !is_space(shadow[j]) {
            j += 1;
        }
        if j > i + 1 {
            if at(&shadow[..end], j) == Some(b':') {
                j += 1;
                while j < end
                    && !(shadow[j..end].starts_with(b"}}") || shadow[j..end].starts_with(b"{{"))
                {
                    j += 1;
                }
            }
            if closes(j) {
                return Some((j + 2, false));
            }
        }
    }
    // An invalid name: {{|...}}
    let mut j = start + 2;
    while j < end && (blank(shadow[j]) || shadow[j] == b'_') {
        j += 1;
    }
    let j = arguments_end(shadow, j, end);
    if closes(j) {
        return Some((j + 2, true));
    }
    // A template
    let title = |byte: u8| {
        !matches!(
            byte,
            b'|' | b'{' | b'}' | b'[' | 2 | b']' | 3 | b'<' | b'>' | b'\r' | b'\n'
        )
    };
    while i < end && title(shadow[i]) {
        i += 1;
    }
    while i < end && blank(shadow[i]) {
        i += 1;
    }
    let i = arguments_end(shadow, i, end);
    closes(i).then_some((i + 2, false))
}

/// Masks the innermost templates and parser functions with `X`. Whether there were any.
fn mask_templates(shadow: &mut [u8], start: usize, end: usize) -> bool {
    let mut found = false;
    let mut i = start;
    while i < end {
        if shadow[i] == b'{' {
            if let Some((template_end, invalid)) = template_end(shadow, i, end) {
                if invalid {
                    shadow[i..template_end].fill(b'_');
                    shadow[i + 1] = b'{';
                } else {
                    shadow[i..template_end].fill(b'X');
                }
                found = true;
                i = template_end;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// The shadow of a text.
fn shadow(text: &[char]) -> Vec<u8> {
    let mut shadow: Vec<u8> = text
        .iter()
        .map(|&c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect();
    let end = shadow.len();
    extract_tag_extensions(&mut shadow, 0, end);
    parse_sub_spans(&mut shadow, 0, end);
    shadow
}

/// The end of the table that starts at `start` (`{|`), if one does without another table
/// starting in it.
fn table_end(shadow: &[u8], start: usize) -> Option<usize> {
    // At the start of a line, after spaces, colons and \0
    let mut k = start;
    while k > 0 && matches!(shadow[k - 1], b' ' | b':' | 0) {
        k -= 1;
    }
    if k > 0 && !matches!(shadow[k - 1], b'\n' | b'\r' | 0x0b | 0x0c) {
        return None;
    }
    if !shadow[start..].starts_with(b"{|") {
        return None;
    }
    let mut i = start + 2;
    loop {
        let length = line_break(shadow, i);
        if length > 0 {
            // Another table starts
            let mut j = i + length;
            while at(shadow, j) == Some(b' ') {
                j += 1;
            }
            if shadow[j.min(shadow.len())..].starts_with(b"{|") {
                return None;
            }
            // The table ends
            let mut j = i + length;
            while j < shadow.len() && is_space(shadow[j]) {
                j += 1;
            }
            if j == shadow.len() {
                return Some(j);
            }
            if shadow[j..].starts_with(b"|}") {
                return Some(j + 2);
            }
        }
        if i >= shadow.len() {
            return None;
        }
        i += 1;
    }
}

/// The spans of the tables, innermost first, as `get_tables(recursive=True)` finds them.
fn tables(shadow: &[u8]) -> Vec<(usize, usize)> {
    let mut shadow = shadow.to_vec();
    let mut spans = Vec::new();
    loop {
        let mut found = false;
        let mut i = 0;
        while i < shadow.len() {
            if shadow[i] == b'{' {
                if let Some(end) = table_end(&shadow, i) {
                    spans.push((i, end));
                    shadow[i..end].fill(b'_');
                    found = true;
                    i = end;
                    continue;
                }
            }
            i += 1;
        }
        if !found {
            break;
        }
    }
    spans.sort();
    spans
}

/// `FIRST_NON_CAPTION_LINE`: the first line break from `pos` that a cell or row line
/// follows (`|`, not `|+`, or `!`), or the end.
fn first_non_caption_line(shadow: &[u8], pos: usize) -> usize {
    let mut i = pos;
    while i < shadow.len() {
        let length = line_break(shadow, i);
        if length > 0 {
            let mut j = i + length;
            while matches!(at(shadow, j), Some(b'\t' | b' ' | 0)) {
                j += 1;
            }
            match at(shadow, j) {
                Some(b'|') if at(shadow, j + 1) != Some(b'+') => return i,
                Some(b'!') => return i,
                _ => {}
            }
        }
        i += 1;
    }
    shadow.len()
}

fn first_line_break(shadow: &[u8], pos: usize) -> Option<usize> {
    (pos..shadow.len()).find(|&i| line_break(shadow, i) > 0)
}

fn lstrip_increase(shadow: &[u8], mut pos: usize) -> usize {
    while matches!(at(shadow, pos), Some(0 | 9 | 10 | 13 | 32)) {
        pos += 1;
    }
    pos
}

fn row_separator_increase(shadow: &[u8], mut pos: usize) -> usize {
    let ncl = first_non_caption_line(shadow, pos);
    let mut lsp = lstrip_increase(shadow, ncl);
    while shadow[lsp.min(shadow.len())..].starts_with(b"|-") {
        pos = first_line_break(shadow, lsp + 2).unwrap_or(shadow.len());
        pos = first_non_caption_line(shadow, pos);
        lsp = lstrip_increase(shadow, pos);
    }
    pos
}

/// The lookahead at the end of the data of a cell: the start of the next newline cell
/// (`\R\s*+[!|]`).
fn newline_cell_follows(shadow: &[u8], k: usize) -> bool {
    let length = line_break(shadow, k);
    if length == 0 {
        return false;
    }
    let mut j = k + length;
    while j < shadow.len() && is_space(shadow[j]) {
        j += 1;
    }
    matches!(at(shadow, j), Some(b'!' | b'|'))
}

/// `NEWLINE_CELL_MATCH`.
fn newline_cell(shadow: &[u8], pos: usize) -> Option<Cell> {
    let mut i = pos;
    while i < shadow.len() && is_space(shadow[i]) {
        i += 1;
    }
    let sep = match at(shadow, i)? {
        b'|' if !matches!(at(shadow, i + 1), Some(b'+' | b'}' | b'-')) => b'|',
        b'!' => b'!',
        _ => return None,
    };
    i += 1;
    let mut attrs = None;
    if at(shadow, i) == Some(b'|') && at(shadow, i + 1) != Some(b'|') {
        attrs = Some((i, i));
        i += 1;
    } else {
        let mut j = i;
        let mut stopped_by_lookahead = false;
        while j < shadow.len() && !matches!(shadow[j], b'|' | b'\r' | b'\n') {
            if at(shadow, j + 1) == Some(sep) && at(shadow, j + 2) == Some(sep) {
                stopped_by_lookahead = true;
                break;
            }
            j += 1;
        }
        let separator = !stopped_by_lookahead
            && at(shadow, j) == Some(b'|')
            && at(shadow, j + 1) != Some(b'|')
            && !(at(shadow, j + 1) == Some(b'!') && at(shadow, j + 2) == Some(b'!'));
        if separator {
            attrs = Some((i, j));
            i = j + 1;
        }
    }
    let mut k = i;
    loop {
        let rest = &shadow[k..];
        if rest.starts_with(b"||")
            || rest.starts_with(&[sep, sep])
            || rest.starts_with(b"|!!")
            || newline_cell_follows(shadow, k)
            || k == shadow.len()
        {
            break;
        }
        k += 1;
    }
    Some(Cell {
        attrs,
        data: (i, k),
        end: k,
        sep,
    })
}

/// `INLINE_NONHAEDER_CELL_MATCH`: `||` cells.
fn inline_cell(shadow: &[u8], pos: usize) -> Option<Cell> {
    if !shadow[pos.min(shadow.len())..].starts_with(b"||") {
        return None;
    }
    let mut i = pos + 2;
    let mut attrs = None;
    let mut j = i;
    while j < shadow.len() && !matches!(shadow[j], b'|' | b'\r' | b'\n') {
        j += 1;
    }
    if at(shadow, j) == Some(b'|') && at(shadow, j + 1) != Some(b'|') {
        attrs = Some((i, j));
        i = j + 1;
    }
    let mut k = i;
    loop {
        if shadow[k..].starts_with(b"||") || newline_cell_follows(shadow, k) || k == shadow.len() {
            break;
        }
        if shadow[k] == b'|' {
            return None;
        }
        k += 1;
    }
    Some(Cell {
        attrs,
        data: (i, k),
        end: k,
        sep: b'|',
    })
}

/// `INLINE_HAEDER_CELL_MATCH`: `!!` cells (and `||` cells) after header cells.
fn inline_header_cell(shadow: &[u8], pos: usize) -> Option<Cell> {
    let rest = &shadow[pos.min(shadow.len())..];
    let (i, attrs, sep) = if rest.starts_with(b"|!!") {
        (pos + 3, Some((pos + 2, pos + 2)), b'|')
    } else if rest.starts_with(b"!!") || rest.starts_with(b"||") {
        let mut i = pos + 2;
        let mut attrs = None;
        if at(shadow, i) == Some(b'|') && at(shadow, i + 1) != Some(b'|') {
            attrs = Some((i, i));
            i += 1;
        } else {
            let mut j = i;
            while j < shadow.len()
                && !shadow[j..].starts_with(b"!!")
                && !matches!(shadow[j], b'|' | b'\r' | b'\n')
            {
                j += 1;
            }
            if at(shadow, j) == Some(b'|') && at(shadow, j + 1) != Some(b'|') {
                attrs = Some((i, j));
                i = j + 1;
            }
        }
        (i, attrs, rest[0])
    } else {
        return None;
    };
    let mut k = i;
    loop {
        let rest = &shadow[k..];
        if newline_cell_follows(shadow, k)
            || rest.starts_with(b"||")
            || rest.starts_with(b"!!")
            || rest.starts_with(b"|!!")
            || k == shadow.len()
        {
            break;
        }
        k += 1;
    }
    Some(Cell {
        attrs,
        data: (i, k),
        end: k,
        sep,
    })
}

/// `Table._match_table`: the cells of the rows of a table.
fn match_table(shadow: &[u8]) -> Vec<Vec<Cell>> {
    let Some(mut pos) = first_line_break(shadow, 0) else {
        return vec![vec![]];
    };
    let mut lsp = lstrip_increase(shadow, pos);
    loop {
        match at(shadow, lsp) {
            None => return vec![vec![]],
            Some(b'!' | b'|') => break,
            Some(_) => {
                pos = first_line_break(shadow, lsp).unwrap_or(shadow.len());
                lsp = lstrip_increase(shadow, pos);
            }
        }
    }
    let mut table = Vec::new();
    pos = first_non_caption_line(shadow, pos);
    let mut rsp = row_separator_increase(shadow, pos);
    let mut previous = None;
    while previous != Some(rsp) {
        pos = rsp;
        previous = Some(rsp);
        let mut cell = newline_cell(shadow, pos);
        if cell.is_some() {
            let mut row = Vec::new();
            while let Some(found) = cell {
                row.push(found);
                pos = found.end;
                let inline = if found.sep == b'|' {
                    inline_cell
                } else {
                    inline_header_cell
                };
                while let Some(found) = inline(shadow, pos) {
                    row.push(found);
                    pos = found.end;
                }
                pos = first_non_caption_line(shadow, pos);
                cell = newline_cell(shadow, pos);
            }
            table.push(row);
        }
        rsp = row_separator_increase(shadow, pos);
    }
    table
}

/// The attributes of a cell, as `ATTRS_MATCH` reads them: names and values.
fn attributes(text: &[u8]) -> Vec<(&[u8], &[u8])> {
    let name_char = |byte: u8| {
        !is_attr_space(byte)
            && !matches!(byte, 0..=0x1f | 0x7f..=0x9f | b'"' | b'\'' | b'>' | b'/' | b'=')
    };
    // `/` that does not end the tag (`/>`)
    let slash_ends = |i: usize| {
        let mut j = i + 1;
        while j < text.len() && is_attr_space(text[j]) {
            j += 1;
        }
        at(text, j) == Some(b'>')
    };
    let mut attributes = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let mut j = i;
        while j < text.len() && is_attr_space(text[j]) {
            j += 1;
        }
        let name_start = j;
        while j < text.len() && name_char(text[j]) {
            j += 1;
        }
        if j == name_start {
            // [^>]++
            let mut k = i;
            while k < text.len() && text[k] != b'>' {
                k += 1;
            }
            if k == i {
                break;
            }
            i = k;
            continue;
        }
        let name = &text[name_start..j];
        let mut k = j;
        while k < text.len() && is_attr_space(text[k]) {
            k += 1;
        }
        let mut value: &[u8] = &[];
        if matches!(at(text, k), Some(b'=' | 1)) {
            k += 1;
            while k < text.len() && is_attr_space(text[k]) {
                k += 1;
            }
            match at(text, k) {
                Some(quote @ (b'"' | b'\'')) => {
                    let value_start = k + 1;
                    let mut m = value_start;
                    while m < text.len()
                        && text[m] != quote
                        && text[m] != b'>'
                        && !(text[m] == b'/' && slash_ends(m))
                    {
                        m += 1;
                    }
                    value = &text[value_start..m];
                    if at(text, m) == Some(quote) {
                        m += 1;
                    }
                    j = m;
                }
                _ => {
                    let value_start = k;
                    let mut m = k;
                    while m < text.len()
                        && !is_attr_space(text[m])
                        && text[m] != b'>'
                        && !(text[m] == b'/' && slash_ends(m))
                    {
                        m += 1;
                    }
                    if m > value_start {
                        value = &text[value_start..m];
                        j = m;
                    }
                }
            }
        }
        attributes.push((name, value));
        i = j;
    }
    attributes
}

/// `head_int()`: the number at the start of a rowspan or colspan, 1 if there is none.
fn head_int(value: Option<&[u8]>) -> usize {
    let Some(value) = value else { return 1 };
    let digits: String = value
        .iter()
        .skip_while(|byte| is_space(**byte))
        .take_while(|byte| byte.is_ascii_digit())
        .map(|&byte| byte as char)
        .collect();
    digits.parse().unwrap_or(1)
}

/// `_apply_attr_spans()`: the rows of the table with the cells that span rows or columns
/// in each of them.
fn apply_spans(
    table_attrs: &[Vec<(usize, usize)>],
    table_data: Vec<Vec<String>>,
) -> Vec<Vec<Option<String>>> {
    let mut table: Vec<Vec<Option<String>>> = Vec::new();
    let (mut ycurrent, mut yheight, mut xwidth) = (0, 0, 0);
    let mut downward: Vec<(Option<String>, usize, usize)> = Vec::new();
    for (attrs_row, row) in table_attrs.iter().zip(table_data) {
        if yheight == ycurrent {
            yheight += 1;
            table.push(vec![None; xwidth]);
        }
        let mut xcurrent = 0;
        for (cell, cellx, width) in &downward {
            for slot in &mut table[ycurrent][*cellx..cellx + width] {
                *slot = cell.clone();
            }
        }
        for (&(colspan, rowspan), cell) in attrs_row.iter().zip(row) {
            while xcurrent < xwidth && table[ycurrent][xcurrent].is_some() {
                xcurrent += 1;
            }
            if xcurrent == xwidth {
                xwidth += 1;
                for r in &mut table {
                    if xwidth > r.len() {
                        r.resize(xwidth, None);
                    }
                }
            }
            let colspan = if colspan == 0 { 1 } else { colspan };
            let grows_downward = rowspan == 0;
            let rowspan = if rowspan == 0 { 1 } else { rowspan };
            if xwidth < xcurrent + colspan {
                xwidth = xcurrent + colspan;
                for r in &mut table {
                    if xwidth > r.len() {
                        r.resize(xwidth, None);
                    }
                }
            }
            if yheight < ycurrent + rowspan {
                yheight = ycurrent + rowspan;
                while table.len() < yheight {
                    table.push(vec![None; xwidth]);
                }
            }
            for r in &mut table[ycurrent..ycurrent + rowspan] {
                for slot in &mut r[xcurrent..xcurrent + colspan] {
                    *slot = Some(cell.clone());
                }
            }
            if grows_downward {
                downward.push((Some(cell.clone()), xcurrent, colspan));
            }
            xcurrent += colspan;
        }
        ycurrent += 1;
    }
    while ycurrent < yheight {
        for (cell, cellx, width) in &downward {
            for slot in &mut table[ycurrent][*cellx..cellx + width] {
                *slot = cell.clone();
            }
        }
        ycurrent += 1;
    }
    table
}

/// `str.rstrip("\r\n\t ")` after `str.lstrip(" ")`.
fn strip(text: &[char]) -> String {
    let start = text.iter().take_while(|&&c| c == ' ').count();
    let rest = &text[start..];
    let end = rest.len()
        - rest
            .iter()
            .rev()
            .take_while(|&&c| matches!(c, '\r' | '\n' | '\t' | ' '))
            .count();
    rest[..end].iter().collect()
}

/// The rows of the first table of a wikitext, with rowspan and colspan applied (`None`
/// where a row has no cell), like `wikitextparser.parse(text).tables[0].data()`. `None`
/// if the text has no table.
pub(crate) fn first_table_data(text: &str) -> Option<Vec<Vec<Option<String>>>> {
    let chars: Vec<char> = text.chars().collect();
    let shadow = shadow(&chars);
    let spans = tables(&shadow);
    let &(start, end) = spans.first()?;
    let mut table_shadow = shadow[start..end].to_vec();
    for &(nested_start, nested_end) in &spans[1..] {
        if nested_start >= start && nested_end <= end {
            table_shadow[nested_start - start..nested_end - start].fill(b'#');
        }
    }
    let table_text = &chars[start..end];
    let encoded: Vec<u8> = table_text
        .iter()
        .map(|&c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect();
    let cells = match_table(&table_shadow);
    let data: Vec<Vec<String>> = cells
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| strip(&table_text[cell.data.0..cell.data.1]))
                .collect()
        })
        .collect();
    if data.is_empty() {
        return Some(Vec::new());
    }
    let spans: Vec<Vec<(usize, usize)>> = cells
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    let attributes = cell
                        .attrs
                        .map(|(s, e)| attributes(&encoded[s..e]))
                        .unwrap_or_default();
                    let get = |name: &[u8]| {
                        attributes
                            .iter()
                            .rev()
                            .find(|(attribute, _)| *attribute == name)
                            .map(|(_, value)| *value)
                    };
                    (head_int(get(b"colspan")), head_int(get(b"rowspan")))
                })
                .collect()
        })
        .collect();
    Some(apply_spans(&spans, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(text: &str) -> Vec<Vec<Option<String>>> {
        first_table_data(text).unwrap()
    }

    fn row(cells: &[&str]) -> Vec<Option<String>> {
        cells.iter().map(|cell| Some(cell.to_string())).collect()
    }

    #[test]
    fn cells_of_rows() {
        let text = "Intro\n{| class=\"wikitable\"\n|-\n! A !! B\n|-\n| 1 || 2\n|-\n|3\n| 4 \n|}\n";
        assert_eq!(
            data(text),
            [row(&["A", "B"]), row(&["1", "2"]), row(&["3", "4"])]
        );
    }

    #[test]
    fn markup_does_not_split_cells() {
        let text = "{|\n|-\n|[[Shebang (Unix)|shebang]]<ref>{{cite web |url=x|title=y}}</ref>\n\
                    |<!-- a | b -->c\n| style=\"x\" |d\n|}";
        assert_eq!(
            data(text),
            [row(&[
                "[[Shebang (Unix)|shebang]]<ref>{{cite web |url=x|title=y}}</ref>",
                "<!-- a | b -->c",
                "d",
            ])]
        );
    }

    #[test]
    fn multiline_cells_and_non_ascii() {
        let text = "{|\n|-\n|<code>a</code>\n<code>b</code>\n|␀ é\n|}";
        assert_eq!(
            data(text),
            [row(&["<code>a</code>\n<code>b</code>", "␀ é"])]
        );
    }

    #[test]
    fn rowspans_and_colspans() {
        let text = "{|\n|-\n| rowspan=\"2\" |a\n|b\n|-\n|c\n|-\n| colspan=2 |d\n|-\n|e\n|}";
        assert_eq!(
            data(text),
            [
                row(&["a", "b"]),
                row(&["a", "c"]),
                row(&["d", "d"]),
                vec![Some("e".to_string()), None],
            ]
        );
    }

    #[test]
    fn the_first_table() {
        let text = "{|\n|-\n|outer\n{|\n|-\n|inner\n|}\n|}\n{|\n|-\n|second\n|}";
        assert_eq!(
            data(text)[0][0].as_deref(),
            Some("outer\n{|\n|-\n|inner\n|}")
        );
        assert_eq!(first_table_data("no table"), None);
    }

    #[test]
    fn attributes_like_html() {
        assert_eq!(
            attributes(b" rowspan=\"2\" style='a' colspan=3 hidden "),
            [
                (&b"rowspan"[..], &b"2"[..]),
                (b"style", b"a"),
                (b"colspan", b"3"),
                (b"hidden", b""),
            ]
        );
        assert_eq!(head_int(Some(b" 12px")), 12);
        assert_eq!(head_int(Some(b"x")), 1);
        assert_eq!(head_int(None), 1);
    }
}
