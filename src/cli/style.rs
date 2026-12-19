//! Styled text and how it is written: plain text when the output isn't a terminal, and
//! the escape sequences of rich's colour systems on a terminal. Like rich, everything that
//! is printed loses its backspaces, vertical tabs, form feeds and carriage returns, and
//! its tabs become spaces (tab stops every 8 characters).

use std::fmt::Write;

/// A style: bold, dim, a colour and a link.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub(crate) bold: bool,
    pub(crate) dim: bool,
    pub(crate) color: Option<(u8, u8, u8)>,
    /// One of the 8 standard colours, by number (rich's `red` is 1), which every colour
    /// system writes as it is. `color` comes first if both are set.
    pub(crate) standard: Option<u8>,
    pub(crate) link: Option<String>,
}

/// `bold #D7Afff`, the style of pyWhat's labels ("Matched on: ").
pub(crate) const LABEL: Style = Style {
    bold: true,
    dim: false,
    color: Some((0xD7, 0xAF, 0xFF)),
    standard: None,
    link: None,
};

/// `bold`.
pub(crate) const BOLD: Style = Style {
    bold: true,
    dim: false,
    color: None,
    standard: None,
    link: None,
};

/// `bold #49C3CE`, the style of the version number.
pub(crate) const VERSION: Style = Style {
    bold: true,
    dim: false,
    color: Some((0x49, 0xC3, 0xCE)),
    standard: None,
    link: None,
};

/// `bold red`, the style of the errors of interactive mode.
pub(crate) const ERROR: Style = Style {
    bold: true,
    dim: false,
    color: None,
    standard: Some(1),
    link: None,
};

/// `dim`.
pub(crate) const DIM: Style = Style {
    bold: false,
    dim: true,
    color: None,
    standard: None,
    link: None,
};

/// The colours that a terminal shows, as rich detects them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColorSystem {
    /// Not a terminal: no escape sequences at all.
    None,
    Standard,
    EightBit,
    TrueColor,
}

/// How to write styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Colors {
    pub(crate) system: ColorSystem,
    /// `NO_COLOR`: bold and links, but no colours.
    pub(crate) no_color: bool,
}

impl Colors {
    pub(crate) const PLAIN: Colors = Colors {
        system: ColorSystem::None,
        no_color: false,
    };

    /// rich's `Console._detect_color_system()` for a stream that is a terminal (or not).
    pub(crate) fn detect(is_terminal: bool, env: &dyn Fn(&str) -> Option<String>) -> Colors {
        if !is_terminal || is_dumb(env("TERM").as_deref()) {
            return Colors::PLAIN;
        }
        let term = env("TERM").unwrap_or_default().trim().to_lowercase();
        let system = if cfg!(windows) {
            // Windows 10 and later understand the escape sequences of 24-bit colours once
            // they are enabled; older consoles get none
            #[cfg(windows)]
            let enabled = anstyle_query::windows::enable_ansi_colors().unwrap_or(false);
            #[cfg(not(windows))]
            let enabled = true;
            if enabled {
                ColorSystem::TrueColor
            } else {
                ColorSystem::None
            }
        } else {
            let color_term = env("COLORTERM").unwrap_or_default().trim().to_lowercase();
            if color_term == "truecolor" || color_term == "24bit" {
                ColorSystem::TrueColor
            } else {
                // term.rpartition("-")[2]: after the last "-", or all of it
                match term.rsplit('-').next().unwrap_or("") {
                    "256color" => ColorSystem::EightBit,
                    _ => ColorSystem::Standard,
                }
            }
        };
        Colors {
            system,
            no_color: env("NO_COLOR").is_some(),
        }
    }

    pub(crate) fn is_plain(self) -> bool {
        self.system == ColorSystem::None
    }
}

/// rich's `is_dumb_terminal` for a terminal: `TERM` is "dumb" or "unknown", in any case,
/// without stripping it.
pub(crate) fn is_dumb(term: Option<&str>) -> bool {
    let term = term.unwrap_or("").to_lowercase();
    term == "dumb" || term == "unknown"
}

/// rich's `rgb_to_hls()` saturation and lightness (`colorsys`).
fn lightness_saturation(r: f64, g: f64, b: f64) -> (f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    if max == min {
        return (lightness, 0.0);
    }
    let saturation = if lightness <= 0.5 {
        (max - min) / (max + min)
    } else {
        (max - min) / (2.0 - max - min)
    };
    (lightness, saturation)
}

/// rich's `Color.downgrade(EIGHT_BIT)` of a 24-bit colour.
fn eight_bit((r, g, b): (u8, u8, u8)) -> u8 {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let (lightness, saturation) = lightness_saturation(r, g, b);
    if saturation < 0.1 {
        let gray = (lightness * 25.0).round_ties_even() as u8;
        return match gray {
            0 => 16,
            25 => 231,
            gray => 231 + gray,
        };
    }
    let level = |value: f64| (value * 5.0).round_ties_even() as u8;
    16 + 36 * level(r) + 6 * level(g) + level(b)
}

/// rich's `STANDARD_PALETTE.match()`: the closest of the 16 standard colours.
fn standard((r, g, b): (u8, u8, u8)) -> u8 {
    const PALETTE: [(i64, i64, i64); 16] = [
        (0, 0, 0),
        (170, 0, 0),
        (0, 170, 0),
        (170, 85, 0),
        (0, 0, 170),
        (170, 0, 170),
        (0, 170, 170),
        (170, 170, 170),
        (85, 85, 85),
        (255, 85, 85),
        (85, 255, 85),
        (255, 255, 85),
        (85, 85, 255),
        (255, 85, 255),
        (85, 255, 255),
        (255, 255, 255),
    ];
    let (r, g, b) = (i64::from(r), i64::from(g), i64::from(b));
    let distance = |&(r2, g2, b2): &(i64, i64, i64)| {
        let red_mean = (r + r2) / 2;
        let (red, green, blue) = (r - r2, g - g2, b - b2);
        let squared = (((512 + red_mean) * red * red) >> 8)
            + 4 * green * green
            + (((767 - red_mean) * blue * blue) >> 8);
        (squared as f64).sqrt()
    };
    let mut best = 0;
    for (index, color) in PALETTE.iter().enumerate() {
        if distance(color) < distance(&PALETTE[best]) {
            best = index;
        }
    }
    best as u8
}

/// Writes `text` in `style`, like rich's `Style.render()`.
pub(crate) fn write_styled(out: &mut String, text: &str, style: &Style, colors: Colors) {
    if text.is_empty() || colors.is_plain() || *style == Style::default() {
        out.push_str(text);
        return;
    }
    let mut codes: Vec<String> = Vec::new();
    if style.bold {
        codes.push("1".to_string());
    }
    if style.dim {
        codes.push("2".to_string());
    }
    if !colors.no_color {
        let standard_code = |number: u8| {
            if number < 8 {
                format!("{}", 30 + number)
            } else {
                format!("{}", 82 + number)
            }
        };
        match (style.color, style.standard) {
            (Some(rgb), _) => codes.push(match colors.system {
                ColorSystem::TrueColor => format!("38;2;{};{};{}", rgb.0, rgb.1, rgb.2),
                ColorSystem::EightBit => format!("38;5;{}", eight_bit(rgb)),
                ColorSystem::Standard | ColorSystem::None => standard_code(standard(rgb)),
            }),
            (None, Some(number)) => codes.push(standard_code(number)),
            (None, None) => {}
        }
    }
    let codes = codes.join(";");
    let styled = if codes.is_empty() {
        text.to_string()
    } else {
        format!("\x1b[{codes}m{text}\x1b[0m")
    };
    match &style.link {
        Some(link) => {
            let _ = write!(out, "\x1b]8;;{link}\x1b\\{styled}\x1b]8;;\x1b\\");
        }
        None => out.push_str(&styled),
    }
}

/// A piece of text to print: text as it is, or markup of the data files.
#[derive(Debug, Clone)]
enum Piece {
    Plain(String, Style),
    Markup(String),
}

/// Text to print, built from pieces. Like the strings that the Python CLI gives rich,
/// except that only the data is markup.
#[derive(Debug, Clone, Default)]
pub(crate) struct Text {
    pieces: Vec<Piece>,
}

impl Text {
    pub(crate) fn new() -> Text {
        Text::default()
    }

    /// Text as it is.
    pub(crate) fn plain(&mut self, text: &str) -> &mut Self {
        self.styled(text, Style::default())
    }

    /// Text in a style.
    pub(crate) fn styled(&mut self, text: &str, style: Style) -> &mut Self {
        if !text.is_empty() {
            self.pieces.push(Piece::Plain(text.to_string(), style));
        }
        self
    }

    /// A label, such as "Matched on: ".
    pub(crate) fn label(&mut self, text: &str) -> &mut Self {
        self.styled(text, LABEL)
    }

    /// A string of the data files, which may contain rich markup.
    pub(crate) fn markup(&mut self, markup: &str) -> &mut Self {
        if !markup.is_empty() {
            self.pieces.push(Piece::Markup(markup.to_string()));
        }
        self
    }

    pub(crate) fn append(&mut self, other: Text) -> &mut Self {
        self.pieces.extend(other.pieces);
        self
    }

    /// The text as the Python CLI writes it before rich renders it, with markup.
    pub(crate) fn source(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Plain(text, _) | Piece::Markup(text) => text.as_str(),
            })
            .collect()
    }

    /// `str.rstrip()` of the text before rendering (Python strips the markup).
    pub(crate) fn rstrip(&mut self) -> &mut Self {
        while let Some(last) = self.pieces.last_mut() {
            let text = match last {
                Piece::Plain(text, _) | Piece::Markup(text) => text,
            };
            let kept = super::python::rstrip(text).len();
            text.truncate(kept);
            if !text.is_empty() {
                break;
            }
            self.pieces.pop();
        }
        self
    }

    /// `str.lstrip()` of the text before rendering.
    pub(crate) fn lstrip(&mut self) -> &mut Self {
        while let Some(first) = self.pieces.first_mut() {
            let text = match first {
                Piece::Plain(text, _) | Piece::Markup(text) => text,
            };
            let removed = text.len() - super::python::lstrip(text).len();
            text.drain(..removed);
            if !text.is_empty() {
                break;
            }
            self.pieces.remove(0);
        }
        self
    }

    /// `str.strip()` of the text before rendering.
    pub(crate) fn strip(&mut self) -> &mut Self {
        self.lstrip().rstrip()
    }

    /// The text with its styles, with the markup rendered.
    fn spans(&self) -> Vec<(String, Style)> {
        let mut spans = Vec::new();
        for piece in &self.pieces {
            match piece {
                Piece::Plain(text, style) => spans.push((text.clone(), style.clone())),
                Piece::Markup(markup) => spans.extend(super::markup::render(markup)),
            }
        }
        spans
    }

    /// The plain text, as rich prints it to a file or a pipe.
    pub(crate) fn to_plain(&self) -> String {
        self.render(Colors::PLAIN)
    }

    /// The text as rich prints it: control codes removed, tabs expanded, and styles
    /// written for `colors`.
    pub(crate) fn render(&self, colors: Colors) -> String {
        let mut out = String::new();
        let mut column = 0;
        for (text, style) in self.spans() {
            let text = sanitize(&text, &mut column);
            // A style per line, the line breaks outside of it
            for (index, line) in text.split('\n').enumerate() {
                if index > 0 {
                    out.push('\n');
                }
                write_styled(&mut out, line, &style, colors);
            }
        }
        out
    }
}

impl Text {
    /// The text as `console.print(text)` lays it out on a console `width` columns wide when
    /// it isn't `soft_wrap`: rich's `Text.wrap()` with its defaults, which breaks the lines
    /// between words and folds the words that are longer than a line. The lines are joined
    /// with `\n`, in the styles of their characters.
    pub(crate) fn wrapped(&self, width: usize) -> Text {
        let mut styles: Vec<Style> = Vec::new();
        let mut chars: Vec<(char, usize)> = Vec::new();
        let mut column = 0;
        for (text, style) in self.spans() {
            let index = styles.len();
            styles.push(style);
            chars.extend(sanitize(&text, &mut column).chars().map(|c| (c, index)));
        }
        let mut lines: Vec<Vec<(char, usize)>> = Vec::new();
        for line in chars.split(|&(c, _)| c == '\n') {
            let plain: Vec<char> = line.iter().map(|&(c, _)| c).collect();
            let mut start = 0;
            for end in divide_line(&plain, width).into_iter().chain([plain.len()]) {
                let mut part = line[start..end].to_vec();
                start = end;
                // rstrip_end(): the spaces at the end of a line that is too long
                if part.len() > width {
                    let excess = part.len() - width;
                    let spaces = part
                        .iter()
                        .rev()
                        .take_while(|(c, _)| super::python::is_space(*c))
                        .count();
                    part.truncate(part.len() - spaces.min(excess));
                }
                // truncate(): what is still too long is cut off at the width
                if part.iter().map(|&(c, _)| cell_width(c)).sum::<usize>() > width {
                    let mut cells = 0;
                    let mut kept = Vec::new();
                    for (c, style) in part {
                        let size = cell_width(c);
                        if cells + size > width {
                            if cells < width {
                                kept.push((' ', style)); // half of a wide character
                            }
                            break;
                        }
                        cells += size;
                        kept.push((c, style));
                    }
                    part = kept;
                }
                lines.push(part);
            }
        }
        let mut wrapped = Text::new();
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                wrapped.plain("\n");
            }
            let mut piece = String::new();
            let mut piece_style = None;
            for &(c, style) in line {
                if piece_style.is_some_and(|current| current != style) {
                    wrapped.styled(&piece, styles[piece_style.unwrap_or(style)].clone());
                    piece.clear();
                }
                piece_style = Some(style);
                piece.push(c);
            }
            if let Some(style) = piece_style {
                wrapped.styled(&piece, styles[style].clone());
            }
        }
        wrapped
    }
}

/// The number of columns that `c` takes on a terminal (rich's `get_character_cell_size()`):
/// 2 for wide characters, 0 for control and combining characters.
pub(crate) fn cell_width(c: char) -> usize {
    unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
}

/// The words of a line, as `(start, end)` offsets in characters (rich's `words()`): spaces,
/// what isn't spaces, then the spaces after it.
fn words(text: &[char]) -> Vec<(usize, usize)> {
    let space = |index: usize| super::python::is_space(text[index]);
    let mut words = Vec::new();
    let mut position = 0;
    loop {
        let mut end = position;
        while end < text.len() && space(end) {
            end += 1;
        }
        if end == text.len() {
            return words;
        }
        while end < text.len() && !space(end) {
            end += 1;
        }
        while end < text.len() && space(end) {
            end += 1;
        }
        words.push((position, end));
        position = end;
    }
}

/// Where a line of `text` is broken to fit `width` columns (rich's `divide_line()` with
/// `fold=True`), in characters.
fn divide_line(text: &[char], width: usize) -> Vec<usize> {
    let cells = |chars: &[char]| chars.iter().map(|&c| cell_width(c)).sum::<usize>();
    let mut divides = Vec::new();
    let mut line_position = 0;
    for (start, end) in words(text) {
        let word = &text[start..end];
        let trimmed = word.len()
            - word
                .iter()
                .rev()
                .take_while(|&&c| super::python::is_space(c))
                .count();
        let word_length = cells(&word[..trimmed]);
        if line_position + word_length > width {
            if word_length > width {
                // Folded: as much of the word as fits on each line
                let chunks = chop_cells(word, width, line_position);
                let mut start = start;
                for (index, &(chars, chunk_cells)) in chunks.iter().enumerate() {
                    if index + 1 == chunks.len() {
                        line_position = chunk_cells;
                    } else {
                        start += chars;
                        divides.push(start);
                    }
                }
            } else if line_position > 0 && start > 0 {
                divides.push(start);
                line_position = cells(word);
            }
        } else {
            line_position += cells(word);
        }
    }
    divides
}

/// The lengths, in characters and in columns, of the parts of `word` that fit on lines of
/// `width` columns, the first one after `position` columns (rich's `chop_cells()`). Like
/// rich 12.2.0, which goes through the characters from the end of the word.
fn chop_cells(word: &[char], width: usize, position: usize) -> Vec<(usize, usize)> {
    let mut chunks = vec![(0, 0)];
    let mut total = position;
    for &c in word.iter().rev() {
        let size = cell_width(c);
        if total + size > width {
            chunks.push((1, size));
            total = size;
        } else {
            total += size;
            let last = chunks.last_mut().expect("a chunk");
            last.0 += 1;
            last.1 += size;
        }
    }
    chunks
}

/// What rich does to text it prints: backspaces, vertical tabs, form feeds and carriage
/// returns removed (`strip_control_codes`), tabs expanded to the next multiple of 8
/// characters on the line (`Text.expand_tabs`). `column` is the number of characters on
/// the line so far.
pub(crate) fn sanitize(text: &str, column: &mut usize) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\x08' | '\x0b' | '\x0c' | '\r' => {}
            '\n' => {
                out.push(c);
                *column = 0;
            }
            '\t' => {
                let spaces = 8 - *column % 8;
                out.extend(std::iter::repeat_n(' ', spaces));
                *column += spaces;
            }
            _ => {
                out.push(c);
                *column += 1;
            }
        }
    }
    out
}

/// `sanitize()` for a text on its own.
pub(crate) fn sanitized(text: &str) -> String {
    sanitize(text, &mut 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_downgrades() {
        // Color.parse("#D7AFFF").downgrade(...) in rich 12.2.0
        assert_eq!(eight_bit((0xD7, 0xAF, 0xFF)), 183);
        assert_eq!(eight_bit((0x49, 0xC3, 0xCE)), 80);
        assert_eq!(standard((0xD7, 0xAF, 0xFF)), 7);
        assert_eq!(standard((0x49, 0xC3, 0xCE)), 6);
        assert_eq!(eight_bit((0x80, 0x80, 0x80)), 244);
    }

    /// The lines of `text` on a console `width` columns wide.
    fn wrap(text: &str, width: usize) -> String {
        let mut plain = Text::new();
        plain.plain(text);
        plain.wrapped(width).to_plain()
    }

    #[test]
    fn wrap_like_rich() {
        // rich 12.2.0's Console(width=width).print(text)
        let intro = "pyWhat interactive mode. Type 'help' for the commands, 'help search' for \
                     the search syntax and 'quit' to leave.";
        assert_eq!(
            wrap(intro, 100),
            "pyWhat interactive mode. Type 'help' for the commands, 'help search' for the \
             search syntax and \n'quit' to leave."
        );
        assert_eq!(wrap(intro, 200), intro);
        assert_eq!(wrap("abc def", 3), "abc\ndef");
        assert_eq!(
            wrap("12345 abcdefghijklmnopqrstuvwyxz 12345", 10),
            "12345 abcd\nefghijklmn\nopqrstuvwy\nxz 12345"
        );
        assert_eq!(wrap("ab cdefghij", 5), "ab cd\nefghi\nj");
        assert_eq!(wrap("\nThere are 96", 6), "\nThere \nare 96");
        assert_eq!(wrap("a      b", 4), "a   \nb");
        assert_eq!(wrap("  lead", 4), "  le\nad");
        assert_eq!(wrap("", 4), "");
        assert_eq!(wrap("日本語の", 5), "日本\n語の");
        // Every line in the styles of its characters
        let mut text = Text::new();
        text.styled("bold words", BOLD).plain(" plain");
        let colors = Colors {
            system: ColorSystem::Standard,
            no_color: false,
        };
        assert_eq!(
            text.wrapped(6).render(colors),
            "\x1b[1mbold \x1b[0m\n\x1b[1mwords\x1b[0m \nplain"
        );
    }

    #[test]
    fn styles() {
        let true_color = Colors {
            system: ColorSystem::TrueColor,
            no_color: false,
        };
        let mut out = String::new();
        write_styled(&mut out, "x", &LABEL, true_color);
        assert_eq!(out, "\x1b[1;38;2;215;175;255mx\x1b[0m");
        let mut out = String::new();
        write_styled(
            &mut out,
            "x",
            &LABEL,
            Colors {
                no_color: true,
                ..true_color
            },
        );
        assert_eq!(out, "\x1b[1mx\x1b[0m");
        let mut text = Text::new();
        text.label("Name: ").plain("a\tb\r\n\tc");
        assert_eq!(text.to_plain(), "Name: a b\n        c");
        assert_eq!(
            text.render(true_color),
            "\x1b[1;38;2;215;175;255mName: \x1b[0ma b\n        c"
        );
    }

    #[test]
    fn colour_systems_like_rich() {
        // Console._detect_color_system() of rich 12.2.0, on a terminal
        let detect = |vars: &[(&str, &str)], terminal: bool| {
            let vars: Vec<(String, String)> = vars
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect();
            Colors::detect(terminal, &|name| {
                vars.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
            })
        };
        let system = |vars: &[(&str, &str)]| detect(vars, true).system;
        if cfg!(windows) {
            return; // Windows terminals get 24-bit colours once they are enabled
        }
        assert_eq!(system(&[("TERM", "xterm-256color")]), ColorSystem::EightBit);
        assert_eq!(
            system(&[("TERM", "xterm-256color"), ("COLORTERM", "truecolor")]),
            ColorSystem::TrueColor
        );
        assert_eq!(
            system(&[("TERM", "xterm"), ("COLORTERM", "24bit")]),
            ColorSystem::TrueColor
        );
        assert_eq!(system(&[("TERM", "xterm")]), ColorSystem::Standard);
        assert_eq!(system(&[("TERM", "xterm-16color")]), ColorSystem::Standard);
        assert_eq!(system(&[]), ColorSystem::Standard);
        for dumb in ["dumb", "unknown", "DUMB"] {
            assert_eq!(system(&[("TERM", dumb)]), ColorSystem::None, "{dumb}");
        }
        // rich checks for a dumb terminal before it strips TERM, and takes what follows
        // the last "-", or all of TERM
        assert_eq!(system(&[("TERM", " dumb")]), ColorSystem::Standard);
        assert_eq!(system(&[("TERM", "256color")]), ColorSystem::EightBit);
        assert_eq!(system(&[("TERM", "a-b-256color")]), ColorSystem::EightBit);
        assert_eq!(
            system(&[("TERM", "xterm-truecolor")]),
            ColorSystem::Standard
        );
        // Not a terminal: no escape sequences
        assert_eq!(detect(&[("TERM", "xterm-256color")], false), Colors::PLAIN);
        // NO_COLOR, even empty, keeps bold and links
        let no_color = detect(&[("TERM", "xterm-256color"), ("NO_COLOR", "")], true);
        assert!(no_color.no_color);
        assert_eq!(no_color.system, ColorSystem::EightBit);
    }

    #[test]
    fn control_codes_like_rich() {
        // strip_control_codes() removes backspace, vertical tab, form feed and carriage
        // return; other control characters stay
        assert_eq!(
            sanitized("a\x08b\x0bc\x0cd\re\x07f\x1bg"),
            "abcde\x07f\x1bg"
        );
        // Tabs expand to the next multiple of 8 on the line
        assert_eq!(
            sanitized("\tx\n1234567\tx\n12345678\tx"),
            "        x\n1234567 x\n12345678        x"
        );
    }

    #[test]
    fn rstrip_strips_the_source() {
        let mut text = Text::new();
        text.plain("a").markup("b [https://x y]").plain("\n\n");
        text.rstrip();
        // rich gets "ab [https://x y]" and prints "ab "
        assert_eq!(text.to_plain(), "ab ");
        let mut text = Text::new();
        text.plain("a ").markup("  ").plain(" \n");
        text.rstrip();
        assert_eq!(text.to_plain(), "a");
    }
}
