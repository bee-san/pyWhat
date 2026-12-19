//! Files, directories and several inputs: a port of `Identifier.iter_identify()`,
//! `Identifier._files()`, `Identifier._collect()` and `pywhat/magic_numbers.py`.

use crate::data::FILE_SIGNATURES_JSON;
use crate::identify::{check_with, to_identify_json, Identifier, Match};
use crate::ranking::{sort_matches, Key};
use crate::unicode;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::OnceLock;

/// The file signatures of `file_signatures.json`, in its order.
pub fn file_signatures() -> &'static [Map<String, Value>] {
    static SIGNATURES: OnceLock<Vec<Map<String, Value>>> = OnceLock::new();
    SIGNATURES.get_or_init(|| {
        serde_json::from_str(FILE_SIGNATURES_JSON).expect("file_signatures.json is valid")
    })
}

fn signature_hex(signature: &Map<String, Value>) -> &str {
    signature
        .get("Hexadecimal File Signature")
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// `check_magic_nums()`: the file signature that the hexadecimal text starts with. A file
/// can only be one type, so it's the longest such signature (the first of them if several
/// are as long).
pub fn check_magic_numbers(hex: &str) -> Option<&'static Map<String, Value>> {
    let hex = hex.to_lowercase();
    let mut best: Option<&'static Map<String, Value>> = None;
    for signature in file_signatures() {
        let signature_hex = signature_hex(signature);
        if hex.starts_with(&signature_hex.to_lowercase())
            && best.is_none_or(|best| signature_hex.chars().count() > signature_hex_len(best))
        {
            best = Some(signature);
        }
    }
    best
}

fn signature_hex_len(signature: &Map<String, Value>) -> usize {
    signature_hex(signature).chars().count()
}

/// How many bytes of a file to read for its signature: as many as the longest signature.
fn header_size() -> usize {
    file_signatures()
        .iter()
        .map(signature_hex_len)
        .max()
        .unwrap_or(0)
        / 2
}

/// `get_magic_nums()`: the file signature of the bytes at the start of a file.
pub fn magic_numbers(data: &[u8]) -> Option<&'static Map<String, Value>> {
    let header = &data[..data.len().min(header_size())];
    let hex: String = header.iter().map(|b| format!("{b:02x}")).collect();
    check_magic_numbers(&hex)
}

/// What there is to search: a file (its location and path) or text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    File { location: String, path: PathBuf },
    Text(String),
}

/// `os.path.abspath()`: an absolute path, `.` and `..` resolved without following links.
fn absolute(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut normal = PathBuf::new();
    for component in joined.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if normal.parent().is_some() {
                    normal.pop();
                }
            }
            other => normal.push(other.as_os_str()),
        }
    }
    normal
}

/// `os.path.basename()`.
fn basename(path: &str) -> String {
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    path.rsplit(separators).next().unwrap_or(path).to_string()
}

/// The files of a directory, like `glob.iglob(glob.escape(dir) + "/**", recursive=True)`
/// keeps of them: every file, recursively, following links, without the files and
/// directories whose names start with `.`. Sorted by name in every directory (glob uses the
/// order of the file system).
fn directory_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let walker = walkdir::WalkDir::new(directory)
        .follow_links(true)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0 || !entry.file_name().to_string_lossy().starts_with('.')
        });
    for entry in walker.flatten() {
        if entry.file_type().is_file() {
            files.push(entry.into_path());
        }
    }
    files
}

/// `Identifier._files()`: the files and texts to search in the inputs.
pub(crate) fn sources(inputs: &[String], only_text: bool) -> Vec<Source> {
    let several = inputs.len() != 1;
    let mut sources = Vec::new();
    for text in inputs {
        let path = Path::new(text);
        if !only_text && path.is_dir() {
            let directory = absolute(path);
            let directory_text = directory.to_string_lossy().into_owned();
            for file in directory_files(path) {
                let absolute_file = absolute(&file);
                let absolute_text = absolute_file.to_string_lossy().into_owned();
                // The path of the file in the directory, e.g. "/test/file"
                let mut location = absolute_text
                    .get(directory_text.len()..)
                    .unwrap_or("")
                    .to_string();
                if several {
                    // The directory joined with it, e.g. "fixtures/test/file"
                    let relative = location.trim_start_matches(MAIN_SEPARATOR);
                    location = join(text, relative);
                }
                sources.push(Source::File {
                    location,
                    path: absolute_file,
                });
            }
        } else if !only_text && path.is_file() {
            sources.push(Source::File {
                location: if several {
                    text.clone()
                } else {
                    basename(text)
                },
                path: path.to_path_buf(),
            });
        } else {
            sources.push(Source::Text(text.clone()));
        }
    }
    sources
}

/// `os.path.join(directory, relative)`.
fn join(directory: &str, relative: &str) -> String {
    if relative.is_empty() {
        return if directory.ends_with(MAIN_SEPARATOR) || directory.ends_with('/') {
            directory.to_string()
        } else {
            format!("{directory}{MAIN_SEPARATOR}")
        };
    }
    if directory.is_empty()
        || directory.ends_with(MAIN_SEPARATOR)
        || (cfg!(windows) && directory.ends_with('/'))
    {
        format!("{directory}{relative}")
    } else {
        format!("{directory}{MAIN_SEPARATOR}{relative}")
    }
}

/// Something that [`Identifier::iter_identify`] found.
#[derive(Debug, Clone)]
pub enum Found {
    /// The file signature of a file, found before the matches in the file.
    FileSignature {
        location: String,
        signature: &'static Map<String, Value>,
    },
    /// A match, in a file or in text (location "text").
    Match { location: String, found: Match },
}

/// Options for files and directories.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputOptions {
    /// Search every input as text, even if it is the path of a file or a directory.
    pub only_text: bool,
    /// Search the names of the files too.
    pub include_filenames: bool,
}

/// How far [`Identifier::iter_identify_with_progress`] is, like `Progress` in Python. The
/// files (a text is a file too) are searched one after another, and every regex is
/// searched for in every text of a file: its contents, the UTF-16 strings in it and, with
/// `include_filenames`, its name. The regexes of a large text are searched for in
/// parallel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress<'a> {
    /// The file that is searched, or "text", like the locations of the matches.
    pub location: &'a str,
    /// How many files have been searched, of how many.
    pub files_done: usize,
    pub files: usize,
    /// How many of the regex searches of the file are done, of how many (the number of
    /// regexes times the number of texts in the file).
    pub regexes_done: usize,
    pub regexes: usize,
    /// The name of a regex that is searched for now (the one searched for the longest),
    /// `None` once the file has been searched.
    pub regex: Option<&'static str>,
    /// The regex whose search starts, when that's what the call reports (it can also report
    /// that a search ended while others still run, or that the file has been searched).
    pub started: Option<&'static str>,
}

/// What [`Identifier::identify_inputs`] found, like the dict that Python returns.
#[derive(Debug, Clone, Default)]
pub struct Identified {
    /// The file signatures, by location.
    pub signatures: Vec<(String, &'static Map<String, Value>)>,
    /// The matches of each location, in the order of their first match.
    pub regexes: Vec<(String, Vec<Match>)>,
}

impl Identified {
    /// The JSON of `--json`, byte for byte what `json.dumps()` of Python's result is.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        crate::identify::write_identify_json(
            &mut out,
            &self.regexes,
            Some(&self.signature_values()),
        );
        out
    }

    pub fn to_json_value(&self) -> Value {
        to_identify_json(&self.regexes, Some(&self.signature_values()))
    }

    fn signature_values(&self) -> Vec<(String, Value)> {
        self.signatures
            .iter()
            .map(|(location, signature)| (location.clone(), Value::Object((*signature).clone())))
            .collect()
    }

    /// Every match, with its location, in the order they were found.
    pub fn located_matches(&self) -> Vec<(String, Match)> {
        self.regexes
            .iter()
            .flat_map(|(location, matches)| {
                matches.iter().map(move |m| (location.clone(), m.clone()))
            })
            .collect()
    }

    /// Sorts the matches of every location (`identify(key=..., reverse=...)`).
    pub fn sort(&mut self, key: Key, reverse: bool) {
        for (_, matches) in &mut self.regexes {
            sort_matches(matches, key, reverse);
        }
    }

    /// Only the `top` most likely matches, most likely first (`top_matches()`): the location
    /// of the most likely match with its matches, then the location of the next most likely,
    /// and so on. `key` sorts the matches of each location instead.
    pub fn top(&self, top: &crate::ranking::Top, key: Key, reverse: bool) -> Identified {
        let found = crate::ranking::select(&self.located_matches(), top, 0, |(_, m)| m);
        Identified {
            signatures: self.signatures.clone(),
            regexes: group_by_location(found, key, reverse),
        }
    }

    fn add(&mut self, found: Found) {
        match found {
            Found::FileSignature {
                location,
                signature,
            } => {
                if let Some(existing) = self.signatures.iter_mut().find(|(l, _)| *l == location) {
                    existing.1 = signature;
                } else {
                    self.signatures.push((location, signature));
                }
            }
            Found::Match { location, found } => {
                if let Some((_, matches)) = self.regexes.iter_mut().find(|(l, _)| *l == location) {
                    matches.push(found);
                } else {
                    self.regexes.push((location, vec![found]));
                }
            }
        }
    }
}

/// `group_by_location()`.
pub(crate) fn group_by_location(
    found: Vec<(String, Match)>,
    key: Key,
    reverse: bool,
) -> Vec<(String, Vec<Match>)> {
    let mut regexes: Vec<(String, Vec<Match>)> = Vec::new();
    for (location, m) in found {
        if let Some((_, matches)) = regexes.iter_mut().find(|(l, _)| *l == location) {
            matches.push(m);
        } else {
            regexes.push((location, vec![m]));
        }
    }
    for (_, matches) in &mut regexes {
        sort_matches(matches, key, reverse);
    }
    regexes
}

/// A file that couldn't be read, which [`SearchInputs`] skips.
#[derive(Debug)]
pub struct Unreadable {
    /// The location of the file, as matches in it would have.
    pub location: String,
    /// The path that couldn't be read.
    pub path: PathBuf,
    pub error: std::io::Error,
}

/// Called with the [`Progress`] of a search.
pub type ProgressFn<'a> = Box<dyn Fn(Progress<'_>) + Send + Sync + 'a>;

/// The file that [`SearchInputs`] is searching.
struct FileSearch {
    location: String,
    /// The texts of the file that are still to be searched.
    texts: std::collections::VecDeque<String>,
    /// How many regex searches the file needs: the regexes times the texts.
    regexes: usize,
    /// The regexes whose search has started and isn't done, oldest first, and how many
    /// searches are done.
    running: std::sync::Mutex<(Vec<&'static str>, usize)>,
}

/// Everything found in some inputs, as it is found ([`Identifier::search_inputs`]).
pub struct SearchInputs<'a> {
    identifier: Identifier,
    include_filenames: bool,
    sources: std::vec::IntoIter<Source>,
    /// How many sources there are, and the index of the next one.
    files: usize,
    index: usize,
    file: Option<FileSearch>,
    pending: std::collections::VecDeque<Result<Found, Unreadable>>,
    progress: Option<ProgressFn<'a>>,
    stop: Option<StopFn<'a>>,
}

/// Asked before every file and every regex search of a [`SearchInputs`]: once it returns
/// `true`, the rest is skipped.
pub type StopFn<'a> = Box<dyn Fn() -> bool + Send + Sync + 'a>;

impl std::fmt::Debug for SearchInputs<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchInputs")
            .field("files", &self.files)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl<'a> SearchInputs<'a> {
    /// Calls `progress` when a regex search starts in a file (and when one ends while others
    /// still run), and once the file has been searched, like the `progress` callback of
    /// Python's `iter_identify()`. For a large text the regexes are searched for in
    /// parallel, so `progress` is called from rayon's threads, one call at a time.
    pub fn with_progress<'b>(self, progress: ProgressFn<'b>) -> SearchInputs<'b>
    where
        'a: 'b,
    {
        SearchInputs {
            identifier: self.identifier,
            include_filenames: self.include_filenames,
            sources: self.sources,
            files: self.files,
            index: self.index,
            file: self.file,
            pending: self.pending,
            progress: Some(progress),
            stop: self.stop,
        }
    }

    /// Calls `stop` before every file and before every regex search, and skips them once it
    /// returns `true` (interactive mode's Ctrl-C cancels a load). What was found until then
    /// is still yielded.
    pub fn with_stop(mut self, stop: StopFn<'a>) -> SearchInputs<'a> {
        self.stop = Some(stop);
        self
    }

    fn stopped(&self) -> bool {
        self.stop.as_ref().is_some_and(|stop| stop())
    }

    /// Starts the next source: its texts, and its signature if it's a file. Returns `false`
    /// when there is none.
    fn next_source(&mut self) -> bool {
        if self.stopped() {
            return false;
        }
        let Some(source) = self.sources.next() else {
            return false;
        };
        self.index += 1;
        let (location, texts) = match source {
            Source::Text(text) => ("text".to_string(), vec![text]),
            Source::File { location, path } => match read_source(&path, self.include_filenames) {
                Ok((texts, signature)) => {
                    if let Some(signature) = signature {
                        self.pending.push_back(Ok(Found::FileSignature {
                            location: location.clone(),
                            signature,
                        }));
                    }
                    (location, texts)
                }
                Err(error) => {
                    self.pending.push_back(Err(Unreadable {
                        location,
                        path,
                        error,
                    }));
                    return true;
                }
            },
        };
        let regexes = self.identifier.search().regexes.len() * texts.len();
        self.file = Some(FileSearch {
            location,
            texts: texts.into(),
            regexes,
            running: std::sync::Mutex::new((Vec::new(), 0)),
        });
        true
    }

    /// Searches the next text of the file, or reports that the file is done.
    fn search_next_text(&mut self) {
        let Some(file) = &mut self.file else { return };
        let files_done = self.index - 1;
        let files = self.files;
        let Some(text) = file.texts.pop_front() else {
            if let Some(progress) = &self.progress {
                progress(Progress {
                    location: &file.location,
                    files_done: files_done + 1,
                    files,
                    regexes_done: file.regexes,
                    regexes: file.regexes,
                    regex: None,
                    started: None,
                });
            }
            self.file = None;
            return;
        };
        let progress = self.progress.as_deref();
        let stop = self.stop.as_deref();
        let (location, regexes, running) = (&file.location, file.regexes, &file.running);
        let on_regex = |entry: &'static crate::data::RegexEntry, done: bool| {
            if !done && stop.is_some_and(|stop| stop()) {
                return false;
            }
            let Some(progress) = progress else {
                return true;
            };
            let mut running = running
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (names, finished) = &mut *running;
            let started = (!done).then_some(entry.name.as_str());
            if done {
                if let Some(index) = names.iter().position(|name| *name == entry.name) {
                    names.remove(index);
                }
                *finished += 1;
                if names.is_empty() {
                    return true; // the next regex reports when it starts
                }
            } else {
                names.push(&entry.name);
            }
            progress(Progress {
                location,
                files_done,
                files,
                regexes_done: *finished,
                regexes,
                regex: names.first().copied(),
                started,
            });
            true
        };
        let on_regex: Option<crate::identify::OnRegex<'_>> =
            (progress.is_some() || stop.is_some()).then_some(&on_regex);
        let search = self.identifier.search();
        let matches = match check_with(&text, &search, on_regex) {
            Ok(matches) => matches,
            Err(_) => self.identifier.identify(&text),
        };
        for found in matches {
            self.pending.push_back(Ok(Found::Match {
                location: location.clone(),
                found,
            }));
        }
    }
}

impl Iterator for SearchInputs<'_> {
    type Item = Result<Found, Unreadable>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(item) = self.pending.pop_front() {
                return Some(item);
            }
            if self.file.is_some() {
                self.search_next_text();
            } else if !self.next_source() {
                return None;
            }
        }
    }
}

/// The texts to search in a file, and its file signature.
type Contents = (Vec<String>, Option<&'static Map<String, Value>>);

/// The texts to search in a file, and its signature.
fn read_source(path: &Path, include_filenames: bool) -> std::io::Result<Contents> {
    let data = std::fs::read(path)?;
    let signature = magic_numbers(&data);
    let mut texts = unicode::texts(&data);
    if include_filenames {
        texts.push(basename(&path.to_string_lossy()));
    }
    Ok((texts, signature))
}

impl Identifier {
    /// Everything found in the inputs, file by file, as it is found (`iter_identify()`):
    /// for a file, its signature and then its matches. Calls `found` for each, and stops
    /// when `found` returns `false`. A file that can't be read is reported to `error`.
    pub fn iter_identify(
        &self,
        inputs: &[String],
        options: InputOptions,
        found: &mut dyn FnMut(Found) -> bool,
        error: &mut dyn FnMut(&str, std::io::Error),
    ) {
        let error = &mut |location: &str, _: &Path, e| error(location, e);
        self.identify_sources(inputs, options, found, error, None, None);
    }

    /// [`Identifier::iter_identify`], calling `progress` when a regex search starts in a
    /// file (and when one ends while others still run), and once the file has been
    /// searched, like the `progress` callback of Python's `iter_identify()`. For a large
    /// text the regexes are searched for in parallel, so `progress` is called from rayon's
    /// threads.
    pub fn iter_identify_with_progress(
        &self,
        inputs: &[String],
        options: InputOptions,
        found: &mut dyn FnMut(Found) -> bool,
        error: &mut dyn FnMut(&str, std::io::Error),
        progress: &(dyn Fn(Progress<'_>) + Sync),
    ) {
        let error = &mut |location: &str, _: &Path, e| error(location, e);
        self.identify_sources(inputs, options, found, error, Some(progress), None);
    }

    /// [`Identifier::iter_identify_with_progress`] that `stop` can end early, for
    /// interactive mode, whose Ctrl-C cancels a load: `stop` is asked before every file and
    /// before every regex search, which are skipped once it returns `true`. `error` gets the
    /// path of a file that can't be read too.
    #[cfg(feature = "cli")]
    pub(crate) fn iter_identify_until(
        &self,
        inputs: &[String],
        options: InputOptions,
        found: &mut dyn FnMut(Found) -> bool,
        error: &mut dyn FnMut(&str, &Path, std::io::Error),
        progress: Option<&(dyn Fn(Progress<'_>) + Sync)>,
        stop: &(dyn Fn() -> bool + Sync),
    ) {
        self.identify_sources(inputs, options, found, error, progress, Some(stop));
    }

    fn identify_sources(
        &self,
        inputs: &[String],
        options: InputOptions,
        found: &mut dyn FnMut(Found) -> bool,
        error: &mut dyn FnMut(&str, &Path, std::io::Error),
        progress: Option<&(dyn Fn(Progress<'_>) + Sync)>,
        stop: Option<&(dyn Fn() -> bool + Sync)>,
    ) {
        let mut search = self.search_inputs(inputs.to_vec(), options);
        if let Some(progress) = progress {
            search =
                search.with_progress(Box::new(move |reported: Progress<'_>| progress(reported)));
        }
        if let Some(stop) = stop {
            search = search.with_stop(Box::new(stop));
        }
        for item in search {
            match item {
                Ok(item) => {
                    if !found(item) {
                        return;
                    }
                }
                Err(unreadable) => {
                    error(&unreadable.location, &unreadable.path, unreadable.error);
                }
            }
        }
    }

    /// Everything found in the inputs, as an iterator: what [`Identifier::iter_identify`]
    /// reports to its callbacks, a file that can't be read as an `Err`. A text is searched
    /// when the iterator gets to it, so a caller that stops early saves the rest of the
    /// search. The iterator owns what it needs (a clone of the identifier, which shares its
    /// processors), so it can outlive `self`.
    pub fn search_inputs(
        &self,
        inputs: Vec<String>,
        options: InputOptions,
    ) -> SearchInputs<'static> {
        let sources = sources(&inputs, options.only_text);
        SearchInputs {
            identifier: self.clone(),
            include_filenames: options.include_filenames,
            files: sources.len(),
            sources: sources.into_iter(),
            index: 0,
            file: None,
            pending: std::collections::VecDeque::new(),
            progress: None,
            stop: None,
        }
    }

    /// Everything found in the inputs (`identify_inputs()`): files, directories (searched
    /// recursively) or text, sorted by `key`.
    pub fn identify_inputs(
        &self,
        inputs: &[String],
        options: InputOptions,
        key: Key,
        reverse: bool,
    ) -> Identified {
        let mut identified = Identified::default();
        self.iter_identify(
            inputs,
            options,
            &mut |found| {
                identified.add(found);
                true
            },
            &mut |_, _| {},
        );
        identified.sort(key, reverse);
        identified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures() {
        let png = magic_numbers(b"\x89PNG\r\n\x1a\nrest").unwrap();
        assert_eq!(png["Filename Extension"], "png");
        // The longest signature: UTF-32LE's BOM starts with UTF-16LE's
        assert!(check_magic_numbers("fffe0000").unwrap()["Description"]
            .as_str()
            .unwrap()
            .contains("UTF-32"));
        assert!(check_magic_numbers("74686d7b").is_none());
        // Longer than 24 bytes (#296)
        assert_eq!(
            magic_numbers(b"SIMPLE  =                    T\n").unwrap()["Filename Extension"],
            "fits"
        );
    }

    /// A [`Progress`] that was reported.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Reported {
        location: String,
        files_done: usize,
        files: usize,
        regexes_done: usize,
        regexes: usize,
        regex: Option<&'static str>,
    }

    /// What `iter_identify_with_progress` found in `inputs`, and the progress it reported.
    fn with_progress(inputs: &[String]) -> (Vec<String>, Vec<Reported>) {
        let reported = std::sync::Mutex::new(Vec::new());
        let mut found = Vec::new();
        Identifier::default().iter_identify_with_progress(
            inputs,
            InputOptions::default(),
            &mut |item| {
                found.push(format!("{item:?}"));
                true
            },
            &mut |_, _| {},
            &|progress| {
                reported.lock().unwrap().push(Reported {
                    location: progress.location.to_string(),
                    files_done: progress.files_done,
                    files: progress.files,
                    regexes_done: progress.regexes_done,
                    regexes: progress.regexes,
                    regex: progress.regex,
                })
            },
        );
        (found, reported.into_inner().unwrap())
    }

    /// The names of the regexes that `Identifier::default()` searches for, in order.
    fn default_regexes() -> Vec<&'static str> {
        Identifier::default()
            .search()
            .regexes
            .iter()
            .map(|&entry| entry.name.as_str())
            .collect()
    }

    #[test]
    fn progress_of_a_search() {
        let inputs = vec!["THM{a}".to_string(), "bee@skerritt.blog".to_string()];
        let mut without = Vec::new();
        Identifier::default().iter_identify(
            &inputs,
            InputOptions::default(),
            &mut |item| {
                without.push(format!("{item:?}"));
                true
            },
            &mut |_, _| {},
        );
        let (found, reported) = with_progress(&inputs);
        // Progress doesn't change what is found
        assert_eq!(found, without);
        assert!(!found.is_empty());
        // Short texts: every regex in database order, then the text is done
        let names = default_regexes();
        let regexes = names.len();
        let mut expected = Vec::new();
        for file in 0..2 {
            for (regexes_done, &name) in names.iter().enumerate() {
                expected.push(Reported {
                    location: "text".to_string(),
                    files_done: file,
                    files: 2,
                    regexes_done,
                    regexes,
                    regex: Some(name),
                });
            }
            expected.push(Reported {
                location: "text".to_string(),
                files_done: file + 1,
                files: 2,
                regexes_done: regexes,
                regexes,
                regex: None,
            });
        }
        assert_eq!(reported, expected);
    }

    #[test]
    fn progress_of_a_large_text() {
        // Over 4 KB, the regexes are searched for in parallel: the progress comes from
        // several threads, one report at a time, and its counts only go up
        let text = "THM{a} bee@skerritt.blog\n".repeat(400);
        let (_, reported) = with_progress(&[text]);
        let regexes = default_regexes().len();
        let searching = reported.iter().filter(|r| r.regex.is_some()).count();
        assert!(
            searching >= regexes,
            "{searching} reports, {regexes} regexes"
        );
        assert!(reported
            .windows(2)
            .all(|pair| pair[0].regexes_done <= pair[1].regexes_done));
        assert_eq!(
            reported.last(),
            Some(&Reported {
                location: "text".to_string(),
                files_done: 1,
                files: 1,
                regexes_done: regexes,
                regexes,
                regex: None,
            })
        );
    }

    #[test]
    fn progress_counts_every_text_of_a_file() {
        // The contents, the UTF-16 strings in them and, with include_filenames, the name:
        // every regex is searched for in each (`len(dist.get_regexes()) * len(contents)`)
        let dir = std::env::temp_dir().join(format!("pywhat-progress-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("THM{name}.bin");
        let mut data = b"THM{a}\n\x00".to_vec();
        data.extend("THM{wide}".encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&file, &data).unwrap();
        let regexes = default_regexes().len();
        let identifier = Identifier::default();
        let reported = std::sync::Mutex::new(Vec::new());
        let options = InputOptions {
            only_text: false,
            include_filenames: true,
        };
        identifier.iter_identify_with_progress(
            &[file.to_string_lossy().into_owned()],
            options,
            &mut |_| true,
            &mut |_, _| {},
            &|progress| {
                reported.lock().unwrap().push((
                    progress.regexes_done,
                    progress.regexes,
                    progress.regex,
                ))
            },
        );
        std::fs::remove_dir_all(&dir).unwrap();
        let reported = reported.into_inner().unwrap();
        assert_eq!(reported.last(), Some(&(3 * regexes, 3 * regexes, None)));
        assert_eq!(
            reported.iter().filter(|r| r.2.is_some()).count(),
            3 * regexes
        );
    }

    #[test]
    fn join_like_os_path() {
        let sep = MAIN_SEPARATOR;
        assert_eq!(
            join("fixtures", "test/file"),
            format!("fixtures{sep}test/file")
        );
        assert_eq!(
            join(&format!("fixtures{sep}"), "file"),
            format!("fixtures{sep}file")
        );
    }
}
