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
//! * `ss58-polkadot`, `ss58-kusama`: an SS58 address of a 32 byte account on Polkadot
//!   (network 0) or Kusama (network 2): Base58 of the network byte, the account and the first 2
//!   bytes of the BLAKE2b-512 hash of `SS58PRE` and the first two. 1 in 2^16 random addresses of
//!   the network pass.
//! * `stellar-strkey`: a Stellar account ID (`G...`) or secret seed (`S...`) in SEP-23's strkey
//!   encoding: Base32 of a version byte (6 << 3 or 18 << 3), 32 bytes and their CRC16-XModem,
//!   little-endian. 1 in 2^16 random strings with the right version byte pass.
//! * `algorand-address`: Base32 of a 32 byte public key and the last 4 bytes of its
//!   SHA-512/256 hash. 1 in 2^32 random strings pass.
//! * `tezos-address`: Base58Check of a 3 byte prefix (tz1, tz2, tz3, tz4 or KT1) and a 20 byte
//!   hash. 1 in 2^32 random strings pass.
//! * `zcash-transparent-address`: Base58Check of the two bytes 0x1C 0xB8 (t1, P2PKH) or
//!   0x1C 0xBD (t3, P2SH) and a 20 byte hash. 1 in 2^32 random strings pass.
//! * `filecoin-address`: a Filecoin address of protocol 1, 2 or 3: Base32 of its payload and
//!   the 4 byte BLAKE2b hash of the protocol byte and the payload. 1 in 2^32 random strings pass.
//! * `avalanche-address`: an X-Chain or P-Chain address: a chain alias, `-`, and Bech32 as in
//!   `bech32`. 1 in 2^30 random strings pass.
//! * `nano-address`: a Nano (XNO) account (its regex is in `pywhat/Data/regex.json`), `nano_`
//!   or the legacy `xrb_`, then 60 characters of Nano's Base32 alphabet: 4 zero bits, a 32 byte
//!   public key and the 5 byte BLAKE2b hash of the key, bytes reversed. 1 in 2^40 random
//!   strings pass.
//! * `ipfs-cid`: an IPFS CID of a SHA-256 multihash: CIDv0 (Base58 of 0x12 0x20 and 32 bytes)
//!   or CIDv1 (`b`, then Base32 of 0x01, the dag-pb or raw codec, 0x12 0x20 and 32 bytes). There
//!   is no checksum; about 1 in 3 random CIDv0-shaped strings decode to the right bytes.

use crate::bitcoin::{base58_decode, base58check_decode};
use sha2::{Digest, Sha512_256};

/// The validators of this area, by the name that a regex gives in its `"Validator"`: add
/// `("name", function)`.
pub(super) const VALIDATORS: super::Table = &[
    ("bech32", bech32),
    ("bip32-extended-key", bip32_extended_key),
    ("bitcoin-wif", bitcoin_wif),
    ("ss58-polkadot", ss58_polkadot),
    ("ss58-kusama", ss58_kusama),
    ("stellar-strkey", stellar_strkey),
    ("algorand-address", algorand_address),
    ("tezos-address", tezos_address),
    ("zcash-transparent-address", zcash_transparent_address),
    ("filecoin-address", filecoin_address),
    ("avalanche-address", avalanche_address),
    ("nano-address", nano_address),
    ("ipfs-cid", ipfs_cid),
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

/// The prefixes of Tezos addresses: tz1, tz2, tz3, tz4 and KT1 (Octez, src/lib_crypto/base58.ml).
const TEZOS_PREFIXES: [[u8; 3]; 5] = [
    [0x06, 0xA1, 0x9F],
    [0x06, 0xA1, 0xA1],
    [0x06, 0xA1, 0xA4],
    [0x06, 0xA1, 0xA6],
    [0x02, 0x5A, 0x79],
];

const BLAKE2B_IV: [u64; 8] = [
    0x6A09_E667_F3BC_C908,
    0xBB67_AE85_84CA_A73B,
    0x3C6E_F372_FE94_F82B,
    0xA54F_F53A_5F1D_36F1,
    0x510E_527F_ADE6_82D1,
    0x9B05_688C_2B3E_6C1F,
    0x1F83_D9AB_FB41_BD6B,
    0x5BE0_CD19_137E_2179,
];

#[rustfmt::skip]
const BLAKE2B_SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

/// The BLAKE2b hash (RFC 7693, no key) of `data`, `length` bytes long (1 to 64).
fn blake2b(data: &[u8], length: usize) -> Vec<u8> {
    let mut h = BLAKE2B_IV;
    h[0] ^= 0x0101_0000 ^ length as u64;
    let blocks = data.len().div_ceil(128).max(1);
    for i in 0..blocks {
        let chunk = &data[i * 128..data.len().min((i + 1) * 128)];
        let mut block = [0u8; 128];
        block[..chunk.len()].copy_from_slice(chunk);
        let mut m = [0u64; 16];
        for (word, bytes) in m.iter_mut().zip(block.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*bytes);
        }
        let mut v = [0u64; 16];
        v[..8].copy_from_slice(&h);
        v[8..].copy_from_slice(&BLAKE2B_IV);
        v[12] ^= (i * 128 + chunk.len()) as u64;
        if i + 1 == blocks {
            v[14] = !v[14];
        }
        for round in 0..12 {
            let s = &BLAKE2B_SIGMA[round % 10];
            let columns = [
                (0, 4, 8, 12),
                (1, 5, 9, 13),
                (2, 6, 10, 14),
                (3, 7, 11, 15),
                (0, 5, 10, 15),
                (1, 6, 11, 12),
                (2, 7, 8, 13),
                (3, 4, 9, 14),
            ];
            for (j, (a, b, c, d)) in columns.into_iter().enumerate() {
                v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * j]]);
                v[d] = (v[d] ^ v[a]).rotate_right(32);
                v[c] = v[c].wrapping_add(v[d]);
                v[b] = (v[b] ^ v[c]).rotate_right(24);
                v[a] = v[a].wrapping_add(v[b]).wrapping_add(m[s[2 * j + 1]]);
                v[d] = (v[d] ^ v[a]).rotate_right(16);
                v[c] = v[c].wrapping_add(v[d]);
                v[b] = (v[b] ^ v[c]).rotate_right(63);
            }
        }
        for (j, word) in h.iter_mut().enumerate() {
            *word ^= v[j] ^ v[j + 8];
        }
    }
    h.iter()
        .flat_map(|word| word.to_le_bytes())
        .take(length)
        .collect()
}

/// Decodes RFC 4648 Base32 without padding, in either case, or `None` if it isn't canonical
/// (a length that no number of bytes has, or unused bits in the last character that aren't 0).
fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in text.bytes() {
        let value = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a',
            b'2'..=b'7' => b - b'2' + 26,
            _ => return None,
        };
        acc = (acc << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (bits < 5 && acc == 0).then_some(out)
}

/// Whether `text` is an SS58 address of a 32 byte account on network `network`.
fn ss58(text: &str, network: u8) -> bool {
    let Some(decoded) = base58_decode(text) else {
        return false;
    };
    if decoded.len() != 35 || decoded[0] != network {
        return false;
    }
    let mut preimage = b"SS58PRE".to_vec();
    preimage.extend_from_slice(&decoded[..33]);
    blake2b(&preimage, 64)[..2] == decoded[33..]
}

/// Whether `text` is a Polkadot address (SS58, network 0).
pub fn ss58_polkadot(text: &str) -> bool {
    ss58(text, 0)
}

/// Whether `text` is a Kusama address (SS58, network 2).
pub fn ss58_kusama(text: &str) -> bool {
    ss58(text, 2)
}

/// CRC16-XModem (polynomial 0x1021, initial value 0).
fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Whether `text` is a Stellar ED25519 account ID or secret seed in strkey encoding.
pub fn stellar_strkey(text: &str) -> bool {
    base32_decode(text).is_some_and(|decoded| {
        decoded.len() == 35
            && (decoded[0] == 6 << 3 || decoded[0] == 18 << 3)
            && crc16_xmodem(&decoded[..33]).to_le_bytes() == decoded[33..]
    })
}

/// Whether `text` is an Algorand address.
pub fn algorand_address(text: &str) -> bool {
    base32_decode(text).is_some_and(|decoded| {
        decoded.len() == 36 && Sha512_256::digest(&decoded[..32])[28..] == decoded[32..]
    })
}

/// Whether `text` is a Tezos address (tz1, tz2, tz3, tz4 or KT1).
pub fn tezos_address(text: &str) -> bool {
    base58check_decode(text).is_some_and(|payload| {
        payload.len() == 23 && TEZOS_PREFIXES.iter().any(|prefix| payload[..3] == *prefix)
    })
}

/// Whether `text` is a Zcash transparent address (t1 or t3).
pub fn zcash_transparent_address(text: &str) -> bool {
    base58check_decode(text).is_some_and(|payload| {
        payload.len() == 22 && payload[0] == 0x1C && (payload[1] == 0xB8 || payload[1] == 0xBD)
    })
}

/// Whether `text` is a Filecoin address of protocol 1 (secp256k1), 2 (actor) or 3 (BLS).
pub fn filecoin_address(text: &str) -> bool {
    let (protocol, length) = match text.get(1..2) {
        Some("1") => (1u8, 20),
        Some("2") => (2, 20),
        Some("3") => (3, 48),
        _ => return false,
    };
    let Some(decoded) = text.get(2..).and_then(base32_decode) else {
        return false;
    };
    if decoded.len() != length + 4 {
        return false;
    }
    let mut preimage = vec![protocol];
    preimage.extend_from_slice(&decoded[..length]);
    blake2b(&preimage, 4) == decoded[length..]
}

/// Whether `text` is an Avalanche X-Chain or P-Chain address: a chain alias, `-` and Bech32.
pub fn avalanche_address(text: &str) -> bool {
    text.split_once('-')
        .is_some_and(|(chain, address)| !chain.is_empty() && bech32(address))
}

/// Whether `text` is an IPFS CIDv0, or a CIDv1 in Base32 of the dag-pb or raw codec, of a
/// SHA-256 multihash.
pub fn ipfs_cid(text: &str) -> bool {
    if text.starts_with("Qm") {
        return base58_decode(text)
            .is_some_and(|decoded| decoded.len() == 34 && decoded[..2] == [0x12, 0x20]);
    }
    text.strip_prefix('b')
        .and_then(base32_decode)
        .is_some_and(|decoded| {
            decoded.len() == 36
                && decoded[0] == 0x01
                && (decoded[1] == 0x70 || decoded[1] == 0x55)
                && decoded[2..4] == [0x12, 0x20]
        })
}

/// Nano's Base32 alphabet: no `0`, `2`, `l` or `v`.
const NANO_ALPHABET: &[u8] = b"13456789abcdefghijkmnopqrstuwxyz";

/// Whether `text` is a Nano account (`nano_` or `xrb_`) whose last 8 characters are the
/// checksum of its public key.
pub fn nano_address(text: &str) -> bool {
    let Some(encoded) = text
        .strip_prefix("nano_")
        .or_else(|| text.strip_prefix("xrb_"))
    else {
        return false;
    };
    // 300 bits, of which the first 4 are padding: the first character is `1` or `3`
    if encoded.len() != 60 || !matches!(encoded.as_bytes()[0], b'1' | b'3') {
        return false;
    }
    let mut decoded = Vec::with_capacity(37);
    let mut acc: u32 = 0;
    let mut bits = -4;
    for b in encoded.bytes() {
        let Some(value) = NANO_ALPHABET.iter().position(|&c| c == b) else {
            return false;
        };
        acc = (acc << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            decoded.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    let mut checksum = blake2b(&decoded[..32], 5);
    checksum.reverse();
    checksum == decoded[32..]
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

    #[test]
    fn blake2b_hashes() {
        // RFC 7693, appendix A: BLAKE2b-512("abc")
        let abc: String = blake2b(b"abc", 64)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            abc,
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1\
             7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
        // Python's hashlib.blake2b: an empty input, exactly one block, two blocks
        assert_eq!(
            blake2b(b"", 64)[..8],
            [0x78, 0x6a, 0x02, 0xf7, 0x42, 0x01, 0x59, 0x03]
        );
        assert_eq!(blake2b(&[0u8; 128], 4), [0x36, 0x22, 0xea, 0x05]);
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(blake2b(&bytes, 4), [0x0f, 0x2e, 0x5c, 0x3b]);
    }

    #[test]
    fn base32() {
        assert_eq!(base32_decode("MZXW6YQ").unwrap(), b"foob");
        assert_eq!(base32_decode("mzxw6yq").unwrap(), b"foob");
        // unused bits that aren't 0, a length no number of bytes has, a character outside
        assert!(base32_decode("MZXW6YR").is_none());
        assert!(base32_decode("MZXW6Y").is_none());
        assert!(base32_decode("MZXW6Y1").is_none());
    }

    #[test]
    fn ss58_addresses() {
        // The public key of the //Alice development account
        assert!(ss58_polkadot(
            "15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5"
        ));
        assert!(ss58_kusama(
            "HNZata7iMYWmk5RvZRTiAsSDhV8366zq2YGb3tLH5Upf74F"
        ));
        // the same key on the other network, and in the generic Substrate format (42)
        assert!(!ss58_kusama(
            "15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5"
        ));
        assert!(!ss58_polkadot(
            "HNZata7iMYWmk5RvZRTiAsSDhV8366zq2YGb3tLH5Upf74F"
        ));
        assert!(!ss58_polkadot(
            "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY"
        ));
        assert!(!ss58_polkadot(
            "15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp6"
        ));
        assert!(ss58_polkadot(
            "1Yf7Gxuszgh669KdjbuTNqPWK31x8kxTJdMPq58rnNc9FfW"
        ));
        assert!(ss58_kusama(
            "EMzoMLnxoVUS2v13Jbvn9QzTGq136Zde21ojRcBPk9ov3sV"
        ));
        assert!(!ss58_kusama(
            "EMzoMLnxoVUS2v13Jbvn9QzTGq136Zde21ojRcBPk9ov3s2"
        ));
    }

    #[test]
    fn stellar_strkeys() {
        // SEP-23's valid account ID, and its invalid one with algorithm 7
        assert!(stellar_strkey(
            "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ"
        ));
        assert!(!stellar_strkey(
            "G47QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVP2I"
        ));
        assert!(!stellar_strkey(
            "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGA"
        ));
        // a made-up secret seed, in two parts for secret scanners
        assert!(stellar_strkey(concat!(
            "SCPRMXIZUXYBXKIUBDESCQNJSF",
            "D7ADC3KODC3J6DTKVKYLORP6JAKE5O"
        )));
        assert!(!stellar_strkey(concat!(
            "SCPRMXIZUXYBXKIUBDESCQNJSF",
            "D7ADC3KODC3J6DTKVKYLORP6JAKE52"
        )));
    }

    #[test]
    fn algorand_addresses() {
        // Algorand's zero address
        assert!(algorand_address(
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKQ"
        ));
        assert!(!algorand_address(
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAY5HFKA"
        ));
        assert!(algorand_address(
            "PVOLWAJPWFSTAYXKI6WFK4VRVRTDEN24LIIAE2RVSOHBR7L33PNHVRU7EU"
        ));
        assert!(!algorand_address(
            "PVOLWAJPWFSTAYXKI6WFK4VRVRTDEN24LIIAE2RVSOHBR7L33PNHVRU7EE"
        ));
    }

    #[test]
    fn tezos_and_zcash_addresses() {
        for address in [
            "tz1McAwoiX1BzLNGeP2D3bG6djsSfvepuJXY",
            "tz2UkPcJS3UNvrA569WdsQ58G2qAtr9iFWQQ",
            "tz3UX6wBFdj6459kBH1ei2GojmNJZG8CopED",
            "tz4ExvKpVeoDhDHo9VXrcgzSeki5SWNFJdKd",
            "KT1Jtj5jMmwvEstEtSdQ6HBccacRRyB4aRrf",
        ] {
            assert!(tezos_address(address), "{address}");
        }
        assert!(!tezos_address("tz1McAwoiX1BzLNGeP2D3bG6djsSfvepuJXZ"));
        // a Bitcoin address: Base58Check of 21 bytes
        assert!(!tezos_address("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"));
        assert!(zcash_transparent_address(
            "t1XjVqz7XR7k2JxYRGXh5VbtETUjztVFttb"
        ));
        assert!(zcash_transparent_address(
            "t3Ukox5Fg6tJRhSpJKpj55pqXxnAXJX61T8"
        ));
        assert!(!zcash_transparent_address(
            "t1XjVqz7XR7k2JxYRGXh5VbtETUjztVFtt2"
        ));
        assert!(!zcash_transparent_address(
            "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"
        ));
    }

    #[test]
    fn filecoin_addresses() {
        assert!(filecoin_address(
            "f1m6h7ipaul6sj273o323kpgdgbrn3rvyvzfxloma"
        ));
        assert!(filecoin_address(
            "f3xyn2b35mt2zebzumgoiigz426y4yb5ncfzbitzt5hc4mfddcprgsthaunwhum4ucgqiblf4utx3xff3pk63q"
        ));
        assert!(!filecoin_address(
            "f1m6h7ipaul6sj273o323kpgdgbrn3rvyvzfxlomq"
        ));
        // protocol 0 (an ID, no checksum) and 4
        assert!(!filecoin_address("f01234"));
        assert!(!filecoin_address(
            "f4m6h7ipaul6sj273o323kpgdgbrn3rvyvzfxloma"
        ));
    }

    #[test]
    fn avalanche_addresses() {
        assert!(avalanche_address(
            "X-avax1e5xvrgpt3fdme2fnnxgepu2ek50y3rfkxjh362"
        ));
        assert!(avalanche_address(
            "P-avax17fw6pvvtvh94f35gh7a72znwawtgllp2rc3muw"
        ));
        assert!(!avalanche_address(
            "X-avax1e5xvrgpt3fdme2fnnxgepu2ek50y3rfkxjh363"
        ));
        assert!(!avalanche_address(
            "-avax1e5xvrgpt3fdme2fnnxgepu2ek50y3rfkxjh362"
        ));
    }

    #[test]
    fn ipfs_cids() {
        // The CIDv0 of the IPFS documentation's example, and its CIDv1
        assert!(ipfs_cid("QmbWqxBEKC3P8tqsKc98xmWNzrzDtRLMiMPL8wBuTGsMnR"));
        assert!(ipfs_cid(
            "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi"
        ));
        assert!(ipfs_cid(
            "bafkreicceuz4iiaqzq3hryzirgy6fbesxuvyqj7vq2ujwb6vg6xu7k6jai"
        ));
        // unused bits that aren't 0; a multihash that isn't SHA-256's
        assert!(!ipfs_cid(
            "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdj"
        ));
        assert!(!ipfs_cid("QmbWqxBEKC3P8tqsKc98xmWNzrzDtRLMiMPL8wBuTGsMn"));
        assert!(!ipfs_cid("Qm"));
    }

    #[test]
    fn nano_addresses() {
        // The genesis account, the same as `xrb_`, the burn address, the regex's example
        assert!(nano_address(
            "nano_3t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm736xtoncuohr3"
        ));
        assert!(nano_address(
            "xrb_3t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm736xtoncuohr3"
        ));
        assert!(nano_address(
            "nano_1111111111111111111111111111111111111111111111111111hifc8npp"
        ));
        assert!(nano_address(
            "nano_1c46rz7xnk98ozhzdjq7thwty844sgnqxk9496yysit1bnio1rcdzshc5ymn"
        ));
        // a wrong checksum, a changed key, padding that isn't 0, too short, another prefix
        assert!(!nano_address(
            "nano_1c46rz7xnk98ozhzdjq7thwty844sgnqxk9496yysit1bnio1rcdzshc5ymm"
        ));
        assert!(!nano_address(
            "nano_3t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm737xtoncuohr3"
        ));
        assert!(!nano_address(
            "nano_4t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm736xtoncuohr3"
        ));
        assert!(!nano_address(
            "nano_3t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm736xtoncuohr"
        ));
        assert!(!nano_address(
            "xno_3t6k35gi95xu6tergt6p69ck76ogmitsa8mnijtpxm9fkcm736xtoncuohr3"
        ));
    }
}
