//! Tests of the command line's internals for the cases of the Python test files that
//! need them: `--verify` with a fake Google (tests/test_google_api_key.py), and stdin on a
//! terminal (tests/test_click.py). The other command line cases run the `what` binary, in
//! tests/cli.rs.

use super::*;

/// The exit code, stdout and stderr of `what args`, with `stdin` and `env`.
fn run_in(
    args: &[&str],
    stdin: &[u8],
    env: &Environment,
    verifier: &GoogleVerifier,
) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut stdin, mut stdout, mut stderr) = (stdin, Vec::new(), Vec::new());
    let mut streams = Streams {
        stdin: &mut stdin,
        stdout: &mut stdout,
        stderr: &mut stderr,
    };
    let code = run("what", &args, env, &mut streams, verifier);
    (
        code,
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

fn run_with(args: &[&str], stdin: &[u8], verifier: &GoogleVerifier) -> (i32, String, String) {
    run_in(args, stdin, &Environment::default(), verifier)
}

#[test]
fn no_input_on_a_terminal() {
    // tests/test_click.py::test_no_input_on_a_terminal: stdin is not read on a terminal
    let env = Environment {
        stdin: StreamInfo {
            terminal: true,
            regular_file: false,
            columns: Some(80),
        },
        ..Environment::default()
    };
    let (code, stdout, stderr) = run_in(&[], b"THM{hello}", &env, &GoogleVerifier::default());
    assert_eq!(code, 1);
    assert!(
        format!("{stdout}{stderr}").contains("Text input expected"),
        "{stdout}{stderr}"
    );
}

#[test]
fn no_progress_bars_in_a_pipe_with_force_color() {
    // tests/test_progress.py: FORCE_COLOR and TTY_COMPATIBLE make rich take a pipe for a
    // terminal, but the bars would break the output (what --json ... | jq, issue #264).
    // Where the bars go only depends on what stdout and stderr really are
    let stream = |terminal: bool, regular_file: bool| StreamInfo {
        terminal,
        regular_file,
        columns: terminal.then_some(80),
    };
    let mut vars = HashMap::new();
    vars.insert("FORCE_COLOR", "1".to_string());
    vars.insert("TTY_COMPATIBLE", "1".to_string());
    let target = |stdout: StreamInfo, stderr: StreamInfo| {
        let env = Environment {
            vars: vars.clone(),
            stdout,
            stderr,
            ..Environment::default()
        };
        bars_target(&env, true).map(|(target, _)| target)
    };
    // A pipe, with stderr a terminal
    assert_eq!(target(stream(false, false), stream(true, false)), None);
    // A file: on stderr if it is a terminal (test_progress_bars_on_stderr_with_force_color)
    assert_eq!(
        target(stream(false, true), stream(true, false)),
        Some(progress::Target::Stderr)
    );
    assert_eq!(target(stream(false, true), stream(false, false)), None);
}

// tests/test_google_api_key.py: the command line's --verify, with a fake Google

/// Fake keys, in parts so that secret scanners don't take them for leaked ones.
fn google_keys() -> (String, String) {
    (
        format!("AIza{}{}", "SyA", "0".repeat(32)),
        format!("AIza{}{}", "SyB", "1".repeat(32)),
    )
}

const GOOGLE_VALID: &str = "Verification: valid, Google accepted the key";
const GOOGLE_INVALID: &str = "Verification: invalid, Google rejected the key (API_KEY_INVALID)";

/// A fake Google for the command line, which answers `answer` to every request, and the
/// keys that were sent to it.
fn fake_google(
    answer: verify::Answer,
) -> (
    GoogleVerifier,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) {
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = requests.clone();
    let verifier = GoogleVerifier {
        keys: Some(Box::new(|| {
            verify::KeyVerifier::with_send(Box::new(|_| Ok((200, Vec::new()))))
        })),
        make: Some(Box::new(move || {
            let (seen, answer) = (seen.clone(), answer.clone());
            verify::GoogleApiKeyVerifier::with_http(Box::new(move |url| {
                let key = url.strip_prefix(verify::GoogleApiKeyVerifier::URL).unwrap();
                seen.lock().unwrap().push(key.to_string());
                answer.clone()
            }))
        })),
    };
    (verifier, requests)
}

fn valid_google() -> (
    GoogleVerifier,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) {
    fake_google(Ok((
        200,
        br#"{"kind": "youtube#i18nLanguageListResponse"}"#.to_vec(),
    )))
}

fn invalid_google() -> (
    GoogleVerifier,
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) {
    fake_google(Ok((
        400,
        br#"{"error": {"code": 400, "details": [{"@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "API_KEY_INVALID"}]}}"#.to_vec(),
    )))
}

/// The words of the output of `what args`, which must succeed (rich wraps long lines).
fn run_cli(args: &[&str], verifier: &GoogleVerifier) -> String {
    let (code, stdout, stderr) = run_with(args, b"", verifier);
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn cli_verify() {
    let (key, _) = google_keys();
    let (google, requests) = invalid_google();
    let output = run_cli(&["--verify", &key], &google);
    assert!(output.contains(&format!(
        "Name: Google API Key Description: {GOOGLE_INVALID}"
    )));
    assert_eq!(*requests.lock().unwrap(), [key]);
}

#[test]
fn cli_verify_with_disable_processing() {
    let (key, _) = google_keys();
    for flag in ["-dp", "--disable-processing"] {
        let (google, _) = invalid_google();
        let text = format!("{key}\n1637093119");
        let output = run_cli(&[flag, "--verify", "--rarity", "0:", &text], &google);
        assert!(output.contains(GOOGLE_INVALID));
        assert!(output.contains("Name: Unix Timestamp"));
        // The default processors are still disabled
        assert!(!output.contains("Date:"));
    }
}

#[test]
fn cli_verify_keeps_the_default_processors() {
    let (key, _) = google_keys();
    let (google, _) = invalid_google();
    let text = format!("{key}\n1637093119");
    let output = run_cli(&["--verify", "--rarity", "0:", &text], &google);
    assert!(output.contains(GOOGLE_INVALID));
    assert!(output.contains("Date: November 16, 2021 8:05:19 PM UTC"));
}

#[test]
fn cli_verify_json() {
    let (key, _) = google_keys();
    let (google, _) = valid_google();
    let output = run_cli(&["--verify", "--json", &key], &google);
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    let found: Vec<&serde_json::Value> = json["Regexes"]["text"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["Regex Pattern"]["Name"] == "Google API Key")
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["Regex Pattern"]["Description"], GOOGLE_VALID);
}

/// A file with `contents`, removed at the end of the test.
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str, contents: &str) -> TempFile {
        let dir = std::env::temp_dir().join(format!("pywhat-verify-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.js");
        std::fs::write(&path, contents).unwrap();
        TempFile(path)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[test]
fn cli_verify_file() {
    let (key, _) = google_keys();
    let file = TempFile::new("file", &format!("apiKey: '{key}',\nother: '{key}'\n"));
    let (google, requests) = valid_google();
    let output = run_cli(&["--verify", "--include", "Google", &file.path()], &google);
    assert!(output.contains(GOOGLE_VALID));
    assert_eq!(*requests.lock().unwrap(), [key]);
}

#[test]
fn cli_verify_multiple_inputs() {
    let (key, other) = google_keys();
    let file = TempFile::new("inputs", &format!("apiKey: '{key}'\n"));
    let (google, requests) = valid_google();
    let output = run_cli(
        &[
            "--verify",
            "--include",
            "Google",
            &file.path(),
            &key,
            &other,
        ],
        &google,
    );
    assert_eq!(output.matches(GOOGLE_VALID).count(), 3);
    // The key is sent once
    assert_eq!(*requests.lock().unwrap(), [key, other]);
}

#[test]
fn cli_does_not_verify_by_default() {
    let (key, _) = google_keys();
    let (google, requests) = valid_google();
    let output = run_cli(&[&key], &google);
    assert!(output.contains("Name: Google API Key"));
    assert!(!output.contains("Verification:"));
    assert!(requests.lock().unwrap().is_empty());
}

#[test]
fn cli_map_with_verify() {
    // tests/test_maps.py: --map and --verify together
    let (key, _) = google_keys();
    let (google, requests) = valid_google();
    let output = run_cli(
        &[
            "--verify",
            "--map",
            "osm",
            "-db",
            "52.6169586, -1.9779857",
            &key,
        ],
        &google,
    );
    assert!(
        output.contains("Link: https://www.openstreetmap.org/search?query=52.6169586,-1.9779857")
    );
    assert!(output.contains(GOOGLE_VALID));
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[test]
fn cli_verify_interactive() {
    // tests/test_google_api_key.py::test_cli_verify_interactive
    let (key, _) = google_keys();
    let (google, requests) = invalid_google();
    let (code, stdout, stderr) = run_with(
        &["--interactive", "--verify", &key],
        b"include:\"Google\"\n",
        &google,
    );
    assert_eq!(code, 0, "{stdout}{stderr}");
    let output = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(output.contains(GOOGLE_INVALID), "{output}");
    assert_eq!(*requests.lock().unwrap(), [key]);
}
