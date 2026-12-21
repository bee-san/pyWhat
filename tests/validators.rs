//! The checksums of the regexes with a `Validator` in the regex files, like
//! tests/test_validators.py.

use pywhat::processors::Validator;
use pywhat::validators::{
    base58check, cashaddr, facebook_access_token, luhn, ripple_base58check, tc_kimlik, validator,
};
use pywhat::{regexes, Filter, Identifier, Processor};

/// Every regex, whatever its rarity.
fn all() -> Identifier {
    Identifier::default().with_filter(Filter::default().with_min_rarity(0.0))
}

fn names(text: &str, identifier: &Identifier) -> Vec<String> {
    identifier
        .identify(text)
        .into_iter()
        .map(|found| found.regex.name.clone())
        .collect()
}

#[test]
fn validators() {
    type Check = fn(&str) -> bool;
    let cases: [(&str, Check, &[&str], &[&str]); 6] = [
        (
            "luhn",
            luhn,
            &[
                "4111111111111111",
                "4111 1111 1111 1111",
                "6011-0000-0000-0004",
            ],
            &[
                "4111111111111112",
                "",
                "  ",
                "4111x111111111111",
                "\u{664}\u{661}\u{661}\u{661}",
            ],
        ),
        (
            "tc-kimlik",
            tc_kimlik,
            &["10000000146", "12345678950"],
            &[
                "12345678902",
                "02345678902",
                "1000000014",
                "\u{661}\u{660}\u{660}\u{660}\u{660}\u{660}\u{660}\u{660}\u{661}\u{664}\u{666}",
            ],
        ),
        (
            "base58check",
            base58check,
            &[
                "DANHz6EQVoWyZ9rER56DwTXHWUxfkv9k2o",
                "LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7m",
            ],
            &["LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7n", "0OIl", ""],
        ),
        (
            "ripple-base58check",
            ripple_base58check,
            &["rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk"],
            &[
                "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkl",
                "r0PAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk",
            ],
        ),
        (
            "cashaddr",
            cashaddr,
            &[
                "bitcoincash:qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq",
                "qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq",
                "BITCOINCASH:QPM2QSZNHKS23Z7629MMS6S4CWEF74VCWVY22GDX6A",
                // Kaspa addresses use the same checksum (rusty-kaspa's test vectors)
                "kaspatest:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqhqrxplya",
                "kaspatest:qyqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqhe837j2d",
            ],
            &[
                "qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lr",
                "bitcoincash:Qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq",
                "bchtest:qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq",
                "kaspatest:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqhqrxplyq",
                "q",
            ],
        ),
        (
            "facebook-access-token",
            facebook_access_token,
            // The first two characters are skipped, whatever their length in bytes
            &["EAARE0ZATe", "\u{20ac}AAb1C", "\u{e9}\u{e9}Ab1"],
            &[
                "EAHCHERBOTIC",
                "EA0123ABCDEF",
                "EAabcdef0123",
                "EA",
                "Ab1",
                "\u{20ac}",
            ],
        ),
    ];
    for (name, check, valid, invalid) in cases {
        // VALIDATORS[name], by its name in the regex files, is the same function
        let by_name = validator(name).unwrap();
        for &text in valid {
            assert!(check(text) && by_name(text), "{name}: {text}");
        }
        for &text in invalid {
            assert!(!check(text) && !by_name(text), "{name}: {text}");
        }
    }
}

#[test]
fn every_validator_in_the_regex_files_exists() {
    for entry in regexes() {
        if let Some(name) = &entry.validator {
            assert!(validator(name).is_some(), "{}", entry.name);
        }
    }
}

#[test]
fn validator_processor_processes_the_regexes_with_a_validator() {
    let processor = Validator::new();
    assert!(processor.names().contains(&"Visa Card Number"));
    assert!(processor.names().contains(&"Turkish Identification Number"));
    assert!(!processor.names().contains(&"Email Address"));
}

#[test]
fn checksums_keep_valid_matches() {
    for (text, name) in [
        ("4111111111111111", "Visa Card Number"),
        ("10000000146", "Turkish Identification Number"),
        (
            "LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7m",
            "Litecoin (LTC) Wallet Address",
        ),
        (
            "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkk",
            "Ripple (XRP) Wallet Address",
        ),
        (
            "qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lq",
            "Bitcoin Cash (BCH) Wallet Address",
        ),
        ("1G4AH59H45G118341", "Vehicle Identification Number (VIN)"),
        ("RR473124829GB", "UPU S10 Postal Item Identifier"),
        ("12.ABC.345/01DE-35", "Brazilian CNPJ Number"),
        (
            "polar_oat_pyWhatExampleToken00000000000000000002YDnOk",
            "Polar Organization Access Token",
        ),
    ] {
        assert!(names(text, &all()).iter().any(|n| n == name), "{text}");
    }
}

#[test]
fn checksums_filter_out_wrong_matches() {
    // Ciphey issue #1104: Vigenère output, all upper case
    let vigenere = format!("EA{}", "HCHERBOTICFUVQZJYIGBWNXKALMOPDES".repeat(6));
    for (text, name) in [
        ("4111111111111112", "Visa Card Number"),
        ("12345678902", "Turkish Identification Number"),
        (
            "LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7n",
            "Litecoin (LTC) Wallet Address",
        ),
        (
            "rBPAQmwMrt7FDDPNyjwFgwSqbWZPf6SLkl",
            "Ripple (XRP) Wallet Address",
        ),
        (
            "qzlg6uvceehgzgtz6phmvy8gtdqyt6vf359at4n3lr",
            "Bitcoin Cash (BCH) Wallet Address",
        ),
        (&vigenere, "Facebook Access Token"),
        ("1G4AH59H55G118341", "Vehicle Identification Number (VIN)"),
        ("RR473124828GB", "UPU S10 Postal Item Identifier"),
        ("12.ABC.345/01DE-36", "Brazilian CNPJ Number"),
        (
            "polar_oat_pyWhatExampleToken00000000000000000002YDnOl",
            "Polar Organization Access Token",
        ),
    ] {
        assert!(!names(text, &all()).iter().any(|n| n == name), "{text}");
        // Without processing, the regexes still match them
        let unprocessed = all().with_processors(vec![]);
        assert!(
            names(text, &unprocessed).iter().any(|n| n == name),
            "{text}"
        );
    }
}

#[test]
fn every_validator_has_a_name() {
    // pywhat.validators.VALIDATORS in Python: every validator that a regex names, once
    let names: Vec<&str> = pywhat::validators::validators()
        .map(|(name, _)| name)
        .collect();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len());
    for entry in regexes() {
        if let Some(name) = &entry.validator {
            assert!(names.contains(&name.as_str()), "{name}");
        }
    }
    for (name, function) in pywhat::validators::validators() {
        assert_eq!(validator(name).map(|v| v as usize), Some(function as usize));
    }
}
