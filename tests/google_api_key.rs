//! Google API keys, and asking Google whether they are valid (issue #245), like
//! tests/test_google_api_key.py. Nothing is sent to Google: the verifiers get a fake Google
//! (`GoogleApiKeyVerifier::with_http`) that answers like Google does. The command line's
//! `--verify` with a fake Google is tested in src/cli/verify.rs.

use pywhat::{default_processors, Filter, Identifier};

const NAME: &str = "Google API Key";
// Fake keys, in parts so that secret scanners don't take them for leaked ones
const KEY: &str = concat!("AI", "zaSyD7CQl6fRhagGok6CzFGOOPne2X1u1spoA");
const OTHER_KEY: &str = concat!("AI", "zaSyA-1b2C3d4E5f6G7h8I9j0K_LmNoPqRsTu");

fn google() -> Filter {
    Filter::new(Some(&["Google"]), &[], 0.1, 1.0).unwrap()
}

#[test]
fn google_api_key_in_text() {
    let identifier = Identifier::default()
        .with_filter(google())
        .with_boundaryless_filter(Filter::default());
    for (text, key) in [
        (format!("const key = '{KEY}';"), KEY),
        (
            format!("https://maps.googleapis.com/maps/api/js?key={KEY}&callback=init"),
            KEY,
        ),
        (format!("\"api_key\": \"{OTHER_KEY}\""), OTHER_KEY),
    ] {
        let found = identifier.identify(&text);
        assert!(
            found
                .iter()
                .any(|m| m.regex.name == NAME && m.matched == key),
            "{text}"
        );
    }
}

#[test]
fn exploit_commands_contain_the_key() {
    let found = Identifier::default().identify(KEY);
    let found: Vec<_> = found.iter().filter(|m| m.regex.name == NAME).collect();
    assert_eq!(found.len(), 1);
    let exploit = found[0].exploit.as_deref().unwrap();
    assert!(exploit.contains(&format!("i18nLanguages?part=snippet&key={KEY}")));
    assert!(exploit.contains(&format!("geocode/json?latlng=40,30&key={KEY}")));
    assert!(!exploit.contains("_HERE"));
    assert!(exploit.contains("--verify"));
}

#[test]
fn verifiers_are_not_default_processors() {
    assert!(default_processors()
        .iter()
        .all(|processor| !processor.names().contains(&NAME)));
    let found = Identifier::default().with_filter(google()).identify(KEY);
    let found: Vec<_> = found.iter().filter(|m| m.regex.name == NAME).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].description, None);
}

#[cfg(feature = "cli")]
mod verifier {
    use super::*;
    use pywhat::cli::verify::{Answer, GoogleApiKeyVerifier};
    use pywhat::{regexes, Processor};
    use std::sync::{Arc, Mutex};

    const VALID: &str = "Verification: valid, Google accepted the key";
    const INVALID: &str = "Verification: invalid, Google rejected the key (API_KEY_INVALID)";

    /// An error like the ones that Google APIs answer.
    fn google_error(code: u16, reason: &str) -> Vec<u8> {
        serde_json::json!({
            "error": {
                "code": code,
                "message": "API key not valid. Please pass a valid API key.",
                "status": "INVALID_ARGUMENT",
                "details": [
                    {
                        "@type": "type.googleapis.com/google.rpc.ErrorInfo",
                        "reason": reason,
                        "domain": "googleapis.com",
                        "metadata": {"service": "youtube.googleapis.com"},
                    },
                    {
                        "@type": "type.googleapis.com/google.rpc.LocalizedMessage",
                        "locale": "en-US",
                        "message": "API key not valid. Please pass a valid API key.",
                    },
                ],
            }
        })
        .to_string()
        .into_bytes()
    }

    /// A fake Google that gives `answer`, and the URLs that it was asked for.
    fn fake_google(answer: Answer) -> (GoogleApiKeyVerifier, Arc<Mutex<Vec<String>>>) {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let verifier = GoogleApiKeyVerifier::with_http(Box::new(move |url| {
            seen.lock().unwrap().push(url.to_string());
            answer.clone()
        }));
        (verifier, requests)
    }

    fn valid_google() -> (GoogleApiKeyVerifier, Arc<Mutex<Vec<String>>>) {
        fake_google(Ok((
            200,
            br#"{"kind": "youtube#i18nLanguageListResponse"}"#.to_vec(),
        )))
    }

    fn invalid_google() -> (GoogleApiKeyVerifier, Arc<Mutex<Vec<String>>>) {
        fake_google(Ok((400, google_error(400, "API_KEY_INVALID"))))
    }

    /// The keys that were sent to Google.
    fn keys(requests: &Mutex<Vec<String>>) -> Vec<String> {
        requests
            .lock()
            .unwrap()
            .iter()
            .map(|url| url[GoogleApiKeyVerifier::URL.len()..].to_string())
            .collect()
    }

    /// The Google API keys in `text`, verified by `verifier`, as (key, description).
    fn verify(text: &str, verifier: GoogleApiKeyVerifier) -> Vec<(String, String)> {
        Identifier::default()
            .with_filter(google())
            .with_processors(vec![Box::new(verifier)])
            .identify(text)
            .into_iter()
            .filter(|m| m.regex.name == NAME)
            .map(|m| (m.matched, m.description.unwrap_or_default()))
            .collect()
    }

    fn description(verifier: GoogleApiKeyVerifier) -> String {
        let found = verify(KEY, verifier);
        assert_eq!(found.len(), 1);
        found[0].1.clone()
    }

    #[test]
    fn exploit_command_is_the_verifier_request() {
        let entry = regexes().iter().find(|e| e.name == NAME).unwrap();
        let exploit = entry.exploit.as_deref().unwrap();
        assert!(exploit.contains(&format!("{}API_KEY_HERE", GoogleApiKeyVerifier::URL)));
    }

    #[test]
    fn valid_key() {
        let (verifier, requests) = valid_google();
        assert_eq!(description(verifier), VALID);
        assert_eq!(
            *requests.lock().unwrap(),
            [format!(
                "https://www.googleapis.com/youtube/v3/i18nLanguages?part=snippet&key={KEY}"
            )]
        );
    }

    #[test]
    fn invalid_key() {
        assert_eq!(description(invalid_google().0), INVALID);
    }

    #[test]
    fn valid_key_that_cannot_be_used_for_the_request() {
        for reason in [
            "SERVICE_DISABLED",
            "API_KEY_SERVICE_BLOCKED",
            "API_KEY_HTTP_REFERRER_BLOCKED",
            "API_KEY_IP_ADDRESS_BLOCKED",
            "API_KEY_ANDROID_APP_BLOCKED",
            "API_KEY_IOS_APP_BLOCKED",
            "BILLING_DISABLED",
            "RATE_LIMIT_EXCEEDED",
            "RESOURCE_QUOTA_EXCEEDED",
        ] {
            let (verifier, _) = fake_google(Ok((403, google_error(403, reason))));
            assert_eq!(
                description(verifier),
                format!("Verification: valid, but Google refused the request ({reason})")
            );
        }
    }

    #[test]
    fn unknown_answer() {
        for (code, body, result) in [
            (
                403,
                google_error(403, "CONSUMER_SUSPENDED"),
                "unknown, Google answered HTTP 403 (CONSUMER_SUSPENDED)",
            ),
            (
                500,
                b"<html>Server Error</html>".to_vec(),
                "unknown, Google answered HTTP 500",
            ),
            (503, Vec::new(), "unknown, Google answered HTTP 503"),
        ] {
            let (verifier, _) = fake_google(Ok((code, body)));
            assert_eq!(description(verifier), format!("Verification: {result}"));
        }
    }

    #[test]
    fn google_cannot_be_reached() {
        // How urllib describes the errors (src/cli/verify.rs makes ureq's errors look so)
        for error in [
            "<urlopen error [Errno -2] Name or service not known>",
            "timed out",
            "Connection reset by peer",
        ] {
            let (verifier, _) = fake_google(Err(error.to_string()));
            assert_eq!(
                description(verifier),
                format!("Verification: unknown, could not ask Google ({error})")
            );
        }
    }

    #[test]
    fn every_key_is_sent_once() {
        let (verifier, requests) = valid_google();
        let verifier = Arc::new(verifier);
        /// The same verifier in two identifiers.
        struct Shared(Arc<GoogleApiKeyVerifier>);
        impl Processor for Shared {
            fn names(&self) -> &[&str] {
                self.0.names()
            }
            fn process(&self, found: pywhat::Match) -> Option<pywhat::Match> {
                self.0.process(found)
            }
        }
        let identifier = Identifier::default()
            .with_filter(google())
            .with_processors(vec![Box::new(Shared(verifier.clone()))]);
        let found = identifier.identify(&format!("{KEY}\n{OTHER_KEY}\n{KEY}"));
        let found: Vec<_> = found.iter().filter(|m| m.regex.name == NAME).collect();
        assert_eq!(
            found.iter().map(|m| m.matched.as_str()).collect::<Vec<_>>(),
            [KEY, OTHER_KEY, KEY]
        );
        assert!(found
            .iter()
            .all(|m| m.description.as_deref() == Some(VALID)));
        identifier.identify(KEY);
        assert_eq!(keys(&requests), [KEY, OTHER_KEY]);
    }

    #[test]
    fn verification_is_added_to_the_description() {
        let (verifier, _) = valid_google();
        let mut found = Identifier::default()
            .with_filter(google())
            .with_processors(vec![])
            .identify(KEY)
            .into_iter()
            .find(|m| m.regex.name == NAME)
            .unwrap();
        found.description = Some("Maps".into());
        let processed = verifier.process(found).unwrap();
        assert_eq!(processed.description.unwrap(), format!("Maps. {VALID}"));
    }

    #[test]
    fn verification_does_not_change_the_database() {
        description(valid_google().0);
        let entry = regexes().iter().find(|e| e.name == NAME).unwrap();
        assert_eq!(entry.description, None);
    }

    #[test]
    fn verifier_names_are_regexes() {
        let (verifier, _) = valid_google();
        assert_eq!(verifier.names(), [NAME]);
        assert!(regexes().iter().any(|e| e.name == NAME));
    }

    #[test]
    fn identifier_with_verifiers() {
        let (verifier, _) = invalid_google();
        let mut processors = default_processors();
        processors.push(Box::new(verifier));
        let found = Identifier::default()
            .with_filter(google())
            .with_boundaryless_filter(Filter::default())
            .with_processors(processors)
            .identify(&format!("key={KEY}"));
        let found: Vec<_> = found.iter().filter(|m| m.regex.name == NAME).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].description.as_deref(), Some(INVALID));
    }
}
