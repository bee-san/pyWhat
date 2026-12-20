//! Validators (checksums) of the regexes in `pywhat/Data/regexes/crypto.json`: add a function,
//! document what it checks and how many random strings pass it, name it in [`VALIDATORS`],
//! and test it. Pure Rust only (the crate builds for wasm32).
//!
//! * `bech32`: a Bech32 string (BIP 173): a human-readable part, `1`, and data whose last 6
//!   characters are a BCH checksum of all of it, in one case. 1 in 2^30 random data parts pass.
//!   Unlike SegWit addresses, the length isn't limited to 90 (Lightning invoices, LNURL and
//!   Cardano addresses are longer) and the data isn't decoded.
//! * `bip32-extended-key`: Base58Check of the 78 bytes of a BIP 32 extended key (xpub, xprv,
//!   ...). 1 in 2^32 random strings pass.
//! * `bitcoin-wif`: Base58Check of a Bitcoin private key in Wallet Import Format: 0x80 and
//!   32 bytes, then 0x01 for a compressed key. 1 in 2^32 random strings pass.

use crate::bitcoin::base58check_decode;

/// The validators of this area, by the name that a regex gives in its `"Validator"`: add
/// `("name", function)`.
pub(super) const VALIDATORS: super::Table = &[
    ("bech32", bech32),
    ("bip32-extended-key", bip32_extended_key),
    ("bitcoin-wif", bitcoin_wif),
];

const BECH32_CHARSET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32_GENERATOR: [u32; 5] = [
    0x3B6A_57B2,
    0x2650_8E6D,
    0x1EA1_19FA,
    0x3D42_33DD,
    0x2A14_62B3,
];

/// Whether `text` is Bech32 (BIP 173) with a correct checksum.
pub fn bech32(text: &str) -> bool {
    if text.bytes().any(|b| !(33..=126).contains(&b)) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    if lower != text && text.to_ascii_uppercase() != text {
        return false; // mixed case
    }
    let Some((hrp, data)) = lower.rsplit_once('1') else {
        return false;
    };
    if hrp.is_empty() || data.len() < 6 {
        return false;
    }
    let mut checksum: u32 = 1;
    let mut feed = |value: u8| {
        let top = checksum >> 25;
        checksum = ((checksum & 0x1FF_FFFF) << 5) ^ u32::from(value);
        for (i, generator) in BECH32_GENERATOR.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                checksum ^= generator;
            }
        }
    };
    for b in hrp.bytes() {
        feed(b >> 5);
    }
    feed(0);
    for b in hrp.bytes() {
        feed(b & 31);
    }
    for b in data.bytes() {
        match BECH32_CHARSET.iter().position(|&c| c == b) {
            Some(i) => feed(i as u8),
            None => return false,
        }
    }
    checksum == 1
}

/// Whether `text` is Base58Check of a 78 byte BIP 32 extended key.
pub fn bip32_extended_key(text: &str) -> bool {
    base58check_decode(text).is_some_and(|payload| payload.len() == 78)
}

/// Whether `text` is a Bitcoin private key in Wallet Import Format.
pub fn bitcoin_wif(text: &str) -> bool {
    base58check_decode(text).is_some_and(|payload| {
        payload.first() == Some(&0x80)
            && (payload.len() == 33 || (payload.len() == 34 && payload[33] == 0x01))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bech32_checksums() {
        // BIP 173's valid test vectors
        assert!(bech32("A12UEL5L"));
        assert!(bech32("a12uel5l"));
        assert!(bech32("abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw"));
        assert!(bech32(
            "split1checkupstagehandshakeupstreamerranterredcaperred2y9e3w"
        ));
        assert!(bech32("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"));
        // a changed character, mixed case, no separator, a character outside the charset
        assert!(!bech32("a12uel5m"));
        assert!(!bech32("A12uEL5L"));
        assert!(!bech32("pzry9x0s0muk"));
        assert!(!bech32("a1bqqqqqq"));
        assert!(!bech32("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5"));
    }

    #[test]
    fn bip32_keys() {
        // BIP 32 test vector 1, chain m
        assert!(bip32_extended_key(
            "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8"
        ));
        assert!(bip32_extended_key(
            "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi"
        ));
        assert!(!bip32_extended_key(
            "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet9"
        ));
        // a Bitcoin address is Base58Check of 21 bytes
        assert!(!bip32_extended_key("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"));
    }

    #[test]
    fn wif_keys() {
        // The example key of the Bitcoin wiki's "Wallet import format" page
        assert!(bitcoin_wif(
            "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ"
        ));
        assert!(!bitcoin_wif(
            "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTK"
        ));
        assert!(!bitcoin_wif("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"));
    }
}
