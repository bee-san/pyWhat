//! The validation of Bitcoin addresses (issue #239), like tests/test_bitcoin.py: the Bitcoin
//! regex only checks the characters and the length of an address, and the `BitcoinAddress`
//! processor filters out the matches whose checksum is wrong. The decoders' test vectors
//! (Bitcoin Core's Base58 ones, BIP 173 and BIP 350) are unit tests in src/bitcoin.rs.

use pywhat::processors::BitcoinAddress;
use pywhat::{is_bitcoin_address, regexes, Filter, Identifier, Processor};
use std::time::{Duration, Instant};

const BITCOIN: &str = "Bitcoin (\u{20bf}) Wallet Address";
/// The false positive of issue #239.
const ISSUE: &str = "3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F";

const VALID_ADDRESSES: &[&str] = &[
    // P2PKH, including the address of the genesis block and the shortest one
    "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
    "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
    "1111111111111111111114oLvT2",
    // P2SH
    "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
    "3EmUH8Uh9EXE7axgyAeBsCc2vdUdKkDqWK",
    // P2WPKH and P2WSH (SegWit version 0, Bech32)
    "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
    "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3",
    "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
    // P2TR (Taproot, SegWit version 1, Bech32m)
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
    "tb1pqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesf3hn0c",
];

/// Matched by the regex, but not Bitcoin addresses.
const WRONG_CHECKSUMS: &[&str] = &[
    ISSUE,
    "1111111111111111111111111111111111",
    "1AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    // One character changed
    "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYZ",
    "3EmUH8Uh9EXE7axgyAeBsCc2vdUdKkDqWk",
    "bc1qj89046x7zv6pm4n00qgqp505nvljnfp6xfznyq",
    // Bech32m instead of Bech32, and the other way around (BIP 350)
    "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kemeawh",
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
    "tb1q0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq24jc47",
    // A valid Base58Check checksum, but version 6, or a 21 byte hash
    "3R2e7gNMbRpjEZu5DCiLWBH8siHBC8immQ",
    "1QXEx2ZQ9mEdvMSaVKHznFv6iZq2LQbDz8",
];

/// An identifier of the Bitcoin regex only, in boundaryless mode.
fn bitcoin_only() -> Identifier {
    let dist = Filter::new(Some(&["Bitcoin Wallet"]), &[], 0.1, 1.0).unwrap();
    Identifier::default()
        .with_filter(dist)
        .with_boundaryless_filter(Filter::default())
}

/// The Bitcoin addresses that `identifier` finds in `text`.
fn bitcoin_matches(identifier: &Identifier, text: &str) -> Vec<String> {
    identifier
        .identify(text)
        .into_iter()
        .filter(|found| found.regex.name == BITCOIN)
        .map(|found| found.matched)
        .collect()
}

#[test]
fn valid_addresses() {
    for &address in VALID_ADDRESSES {
        assert!(is_bitcoin_address(address), "{address}");
        assert_eq!(bitcoin_matches(&bitcoin_only(), address), [address]);
    }
}

#[test]
fn wrong_checksums_are_filtered_out() {
    let unprocessed = bitcoin_only().with_processors(vec![]);
    for &text in WRONG_CHECKSUMS {
        assert!(!is_bitcoin_address(text), "{text}");
        assert!(bitcoin_matches(&bitcoin_only(), text).is_empty(), "{text}");
        // Without processing, they are matched by the regex
        assert_eq!(bitcoin_matches(&unprocessed, text), [text]);
    }
}

#[test]
fn other_base58check_addresses() {
    for address in [
        // Other cryptocurrencies use Base58Check with other versions
        "LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7m",
        "DANHz6EQVoWyZ9rER56DwTXHWUxfkv9k2o",
        // A 19 byte hash
        "12D2adLM3UKy4Z4giRbReR6gjWx1w6Dz",
    ] {
        // Their checksums are valid (src/bitcoin.rs checks that they decode)
        assert!(!is_bitcoin_address(address), "{address}");
    }
}

#[test]
fn bitcoin_address_processor() {
    let unprocessed = bitcoin_only().with_processors(vec![]);
    let found = |text: &str| {
        unprocessed
            .identify(text)
            .into_iter()
            .find(|found| found.regex.name == BITCOIN)
            .unwrap()
    };
    let valid = found("1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY");
    let processed = BitcoinAddress.process(valid.clone()).unwrap();
    assert_eq!(processed.matched, valid.matched);
    assert_eq!(processed.description, valid.description);
    assert!(BitcoinAddress.process(found(ISSUE)).is_none());
    assert_eq!(BitcoinAddress.names(), [BITCOIN]);
    assert!(regexes().iter().any(|entry| entry.name == BITCOIN));
}

#[test]
fn addresses_in_text() {
    let text = format!(
        "Send it to bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 or \
         3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy, not {ISSUE}."
    );
    // A SegWit address used not to match if the rest of the line contained a "1", "b", "i"
    // or "o"
    assert_eq!(
        bitcoin_matches(&bitcoin_only(), &text),
        [
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"
        ]
    );
}

#[cfg(feature = "files")]
#[test]
fn addresses_in_a_file() {
    use pywhat::{InputOptions, Key};
    let matches = |identifier: &Identifier| -> Vec<String> {
        let files = InputOptions {
            only_text: false,
            include_filenames: false,
        };
        identifier
            .identify_inputs(&["fixtures/file".to_string()], files, Key::None, false)
            .located_matches()
            .into_iter()
            .filter(|(_, found)| found.regex.name == BITCOIN)
            .map(|(_, found)| found.matched)
            .collect()
    };
    let found = matches(&bitcoin_only());
    let unprocessed = matches(&bitcoin_only().with_processors(vec![]));
    for address in [
        "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
        "16ftSEQ4ctQFDtVZiUBusQUjRrGhM3JYwe",
    ] {
        assert!(found.iter().any(|found| found == address), "{address}");
    }
    // Parts of the Monero address, the SSH and PGP keys, the Nano address and the Mailchimp
    // API key in the file used to be found as Bitcoin addresses
    for text in [
        "1hhi2jZcbfcwoPbkhMrrED6zqJRfeYpXFf",
        "3NzaC1tc2EAAAADAQABAAACAQDrnjkGtf3",
        "3AwtLQvjxwLDuzk4dUtUwvUYibL2sAHwj2",
        "1c46rz7xnk98ozhzdjq7thwty844sgnqxk",
        "122b2565c3e26a61cbf58d1d1aad7",
    ] {
        assert!(unprocessed.iter().any(|found| found == text), "{text}");
        assert!(!found.iter().any(|found| found == text), "{text}");
    }
    assert!(found.iter().all(|address| is_bitcoin_address(address)));
}

#[test]
fn no_catastrophic_backtracking() {
    let identifier = bitcoin_only();
    for (name, text) in [
        ("separators", "bc1".repeat(20000)),
        ("ones", "1".repeat(50000)),
        ("issue", "3F".repeat(25000)),
        ("long segwit", format!("bc1q{}", "q".repeat(50000))),
    ] {
        let start = Instant::now();
        bitcoin_matches(&identifier, &text);
        // Python allows 5 s; a debug build gets more
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{name}: {:?}",
            start.elapsed()
        );
    }
}
