//! Validation of Bitcoin addresses by their checksums, a port of `pywhat/bitcoin.py`.
//!
//! * P2PKH (`1...`) and P2SH (`3...`) addresses are Base58Check: a version byte and a 20 byte
//!   hash, followed by the first 4 bytes of their double SHA-256.
//! * SegWit addresses (`bc1...`, or `tb1...` on testnet) are Bech32 (BIP 173) for witness
//!   version 0, and Bech32m (BIP 350) for the others.

use sha2::{Digest, Sha256};

const BASE58_ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
/// The version bytes of P2PKH (`1...`) and P2SH (`3...`) addresses.
const BASE58_VERSIONS: [u8; 2] = [0x00, 0x05];

const BECH32_CHARSET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32_CONST: u32 = 1;
const BECH32M_CONST: u32 = 0x2BC8_30A3;
const BECH32_GENERATOR: [u32; 5] = [
    0x3B6A_57B2,
    0x2650_8E6D,
    0x1EA1_19FA,
    0x3D42_33DD,
    0x2A14_62B3,
];
/// The human-readable parts of SegWit addresses on mainnet and testnet.
const SEGWIT_HRPS: [&str; 2] = ["bc", "tb"];

/// Decodes Base58 text, or `None` if it isn't Base58.
pub(crate) fn base58_decode(text: &str) -> Option<Vec<u8>> {
    // Big-endian base-256 digits of the number
    let mut number: Vec<u8> = Vec::new();
    for c in text.bytes() {
        let digit = BASE58_ALPHABET.iter().position(|&b| b == c)? as u32;
        let mut carry = digit;
        for byte in number.iter_mut().rev() {
            let value = u32::from(*byte) * 58 + carry;
            *byte = (value & 0xFF) as u8;
            carry = value >> 8;
        }
        while carry > 0 {
            number.insert(0, (carry & 0xFF) as u8);
            carry >>= 8;
        }
    }
    // Every leading "1" stands for a leading zero byte
    let zeros = text.bytes().take_while(|&b| b == b'1').count();
    let leading = number.iter().take_while(|&&b| b == 0).count();
    let mut decoded = vec![0u8; zeros];
    decoded.extend_from_slice(&number[leading..]);
    Some(decoded)
}

/// The payload of Base58Check text, or `None` if its checksum is wrong.
pub(crate) fn base58check_decode(text: &str) -> Option<Vec<u8>> {
    let decoded = base58_decode(text)?;
    if decoded.len() < 4 {
        return None;
    }
    let (payload, checksum) = decoded.split_at(decoded.len() - 4);
    let hash = Sha256::digest(Sha256::digest(payload));
    (&hash[..4] == checksum).then(|| payload.to_vec())
}

fn bech32_polymod(values: &[u8]) -> u32 {
    let mut checksum: u32 = 1;
    for &value in values {
        let top = checksum >> 25;
        checksum = ((checksum & 0x1FF_FFFF) << 5) ^ u32::from(value);
        for (i, generator) in BECH32_GENERATOR.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                checksum ^= generator;
            }
        }
    }
    checksum
}

fn bech32_hrp_expand(hrp: &str) -> Vec<u8> {
    let mut expanded: Vec<u8> = hrp.bytes().map(|b| b >> 5).collect();
    expanded.push(0);
    expanded.extend(hrp.bytes().map(|b| b & 31));
    expanded
}

/// Regroups `from_bits`-bit integers into `to_bits`-bit integers; `None` if what is left
/// over isn't a zero padding of less than `from_bits` bits (BIP 173).
fn convert_bits(data: &[u8], from_bits: u32, to_bits: u32) -> Option<Vec<u8>> {
    let mut accumulator: u32 = 0;
    let mut bits: u32 = 0;
    let mut result = Vec::new();
    let max_value = (1u32 << to_bits) - 1;
    let max_accumulator = (1u32 << (from_bits + to_bits - 1)) - 1;
    for &value in data {
        accumulator = ((accumulator << from_bits) | u32::from(value)) & max_accumulator;
        bits += from_bits;
        while bits >= to_bits {
            bits -= to_bits;
            result.push(((accumulator >> bits) & max_value) as u8);
        }
    }
    if bits >= from_bits || (accumulator << (to_bits - bits)) & max_value != 0 {
        return None;
    }
    Some(result)
}

/// The human-readable part, witness version and witness program of a SegWit address.
fn segwit_decode(address: &str) -> Option<(String, u8, Vec<u8>)> {
    if address.chars().count() > 90 || address.chars().any(|c| !(33..=126).contains(&(c as u32))) {
        return None;
    }
    let lower = address.to_lowercase();
    if lower != address && address.to_uppercase() != address {
        return None; // mixed case
    }
    let (hrp, data_part) = lower.rsplit_once('1')?;
    // At least a witness version and the 6 characters of the checksum
    if hrp.is_empty() || data_part.len() < 7 {
        return None;
    }
    let data: Vec<u8> = data_part
        .bytes()
        .map(|b| BECH32_CHARSET.iter().position(|&c| c == b).map(|i| i as u8))
        .collect::<Option<_>>()?;
    let version = data[0];
    if version > 16 {
        return None;
    }
    // Version 0 uses Bech32 and the others Bech32m (BIP 350)
    let constant = if version == 0 {
        BECH32_CONST
    } else {
        BECH32M_CONST
    };
    let mut values = bech32_hrp_expand(hrp);
    values.extend_from_slice(&data);
    if bech32_polymod(&values) != constant {
        return None;
    }
    let program = convert_bits(&data[1..data.len() - 6], 5, 8)?;
    if !(2..=40).contains(&program.len()) || (version == 0 && ![20, 32].contains(&program.len())) {
        return None;
    }
    Some((hrp.to_string(), version, program))
}

/// Whether `address` is a Bitcoin address with a valid checksum: P2PKH (`1...`), P2SH
/// (`3...`), or SegWit on mainnet (`bc1...`) or testnet (`tb1...`).
pub fn is_bitcoin_address(address: &str) -> bool {
    // The longest address is 90 characters (BIP 173); longer text isn't one, and decoding
    // it would take time quadratic in its length
    if address.len() > 90 {
        return false;
    }
    let start: String = address.chars().take(3).collect::<String>().to_lowercase();
    if start == "bc1" || start == "tb1" {
        return segwit_decode(address)
            .is_some_and(|(hrp, _, _)| SEGWIT_HRPS.contains(&hrp.as_str()));
    }
    base58check_decode(address)
        .is_some_and(|payload| payload.len() == 21 && BASE58_VERSIONS.contains(&payload[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        // From tests/test_bitcoin.py and BIP 173/350
        for valid in [
            "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
            "3FZbgi29cpjq2GjdwV8eyHuJJnkLtktZc5",
            "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
            "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
            "bc1p5d7rjq7g6rdk2yhzks9smlaqtedr4dekq08ge8ztwac72sfr9rusxg3297",
            "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx",
        ] {
            assert!(is_bitcoin_address(valid), "{valid}");
        }
        for invalid in [
            "3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F",
            "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYZ",
            "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdr",
            "bC1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
            "",
            "1",
        ] {
            assert!(!is_bitcoin_address(invalid), "{invalid}");
        }
    }

    #[test]
    fn base58_leading_zeros() {
        assert_eq!(base58_decode("111").unwrap(), vec![0, 0, 0]);
        assert_eq!(base58_decode("2").unwrap(), vec![1]);
        assert_eq!(base58_decode("1112").unwrap(), vec![0, 0, 0, 1]);
        assert!(base58_decode("0").is_none());
    }

    // The cases of tests/test_bitcoin.py: Bitcoin Core's Base58 vectors, BIP 173 and BIP 350

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn base58_decode_vectors() {
        for (data, text) in [
            ("", ""),
            ("61", "2g"),
            ("626262", "a3gV"),
            (
                "73696d706c792061206c6f6e6720737472696e67",
                "2cFupjhnEsSn59qHXstmK2ffpLv2",
            ),
            (
                "00eb15231dfceb60925886b67d065299925915aeb172c06647",
                "1NS17iag9jJgTHD1VXjvLCEnZuQ3rJDE9L",
            ),
            ("00000000000000000000", "1111111111"),
            ("271f359f", "zzzzz"),
            ("271f35a0", "211111"),
        ] {
            assert_eq!(base58_decode(text), Some(hex(data)), "{text}");
        }
    }

    #[test]
    fn base58_decode_rejects_other_characters() {
        for text in ["0", "O", "I", "l", "1KFHE7w8BhaENAswwryaoccDb6qcT6DbY+"] {
            assert_eq!(base58_decode(text), None, "{text}");
        }
    }

    #[test]
    fn base58check_decode_payloads() {
        assert_eq!(
            base58check_decode("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
            Some(hex("0062e907b15cbf27d5425399ebf6f0fb50ebb88f18"))
        );
        assert_eq!(
            base58check_decode("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"),
            Some(hex("05b472a266d0bd89c13706a4132ccfb16f7c3b9fcb"))
        );
    }

    #[test]
    fn base58check_decode_wrong_checksums() {
        for text in [
            "3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F3F",
            "",
            "1",
            "2g",
            "zzzzz",
            "0x52908400098527",
        ] {
            assert_eq!(base58check_decode(text), None, "{text}");
        }
    }

    #[test]
    fn segwit_decode_vectors() {
        for (address, hrp, version, program) in [
            (
                "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
                "bc",
                0,
                "751e76e8199196d454941c45d1b3a323f1433bd6",
            ),
            (
                "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
                "tb",
                0,
                "1863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262",
            ),
            (
                "bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7kt5nd6y",
                "bc",
                1,
                "751e76e8199196d454941c45d1b3a323f1433bd6751e76e8199196d454941c45d1b3a323f1433bd6",
            ),
            ("BC1SW50QGDZ25J", "bc", 16, "751e"),
            (
                "bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs",
                "bc",
                2,
                "751e76e8199196d454941c45d1b3a323",
            ),
            (
                "tb1qqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesrxh6hy",
                "tb",
                0,
                "000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
            ),
            (
                "tb1pqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesf3hn0c",
                "tb",
                1,
                "000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
            ),
            (
                "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
                "bc",
                1,
                "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
            ),
        ] {
            assert_eq!(
                segwit_decode(address),
                Some((hrp.to_string(), version, hex(program))),
                "{address}"
            );
            assert!(is_bitcoin_address(address), "{address}");
        }
    }

    #[test]
    fn segwit_decode_invalid() {
        let too_long = format!("bc1{}", "q".repeat(88));
        for address in [
            // Bech32 instead of Bech32m
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
            "tb1z0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqglt7rf",
            "BC1S0XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ54WELL",
            // Bech32m instead of Bech32
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kemeawh",
            "tb1q0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq24jc47",
            // Invalid character in checksum
            "bc1p38j9r5y49hruaue7wxjce0updqjuyyx0kh56v8s25huc6995vvpql3jow4",
            // Invalid witness version
            "BC130XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ7ZWS8R",
            // Invalid program lengths: 1 byte, 41 bytes, 16 bytes for version 0
            "bc1pw5dgrnzv",
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v8n0nx0muaewav253zgeav",
            "BC1QR508D6QEJXTDG4Y5R3ZARVARYV98GJ9P",
            // Mixed case
            "tb1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq47Zagq",
            // Zero padding of more than 4 bits, non-zero padding
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v07qwwzcrf",
            "tb1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vpggkg4j",
            // Empty data section
            "bc1gmk9yu",
            // No separator, empty human-readable part, too long
            "bcqw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            "1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            &too_long,
        ] {
            assert_eq!(segwit_decode(address), None, "{address}");
            assert!(!is_bitcoin_address(address), "{address}");
        }
    }

    #[test]
    fn other_base58check_addresses_decode() {
        // Other cryptocurrencies, and a 19 byte hash: valid Base58Check, not Bitcoin
        for address in [
            "LRX8rSPVjifTxoLeoJtLf2JYdJFTQFcE7m",
            "DANHz6EQVoWyZ9rER56DwTXHWUxfkv9k2o",
            "12D2adLM3UKy4Z4giRbReR6gjWx1w6Dz",
        ] {
            assert!(base58check_decode(address).is_some(), "{address}");
            assert!(!is_bitcoin_address(address), "{address}");
        }
    }

    #[test]
    fn segwit_address_of_another_network() {
        // A valid Bech32m checksum, but "tc" is not Bitcoin (BIP 350)
        let address = "tc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vq5zuyut";
        let (hrp, version, _) = segwit_decode(address).unwrap();
        assert_eq!((hrp.as_str(), version), ("tc", 1));
        assert!(!is_bitcoin_address(address));
    }

    #[test]
    fn convert_bits_like_bip_173() {
        let data: Vec<u8> = "w508d6qejxtdg4y5r3zarvary0c5xw7k"
            .bytes()
            .map(|c| BECH32_CHARSET.iter().position(|&b| b == c).unwrap() as u8)
            .collect();
        assert_eq!(
            convert_bits(&data, 5, 8),
            Some(hex("751e76e8199196d454941c45d1b3a323f1433bd6"))
        );
        assert_eq!(convert_bits(&[0, 0], 5, 8), Some(vec![0]));
        assert_eq!(convert_bits(&[], 5, 8), Some(vec![]));
        // A whole 5 bit group of padding, non-zero padding
        assert_eq!(convert_bits(&[31], 5, 8), None);
        assert_eq!(convert_bits(&[0, 1], 5, 8), None);
    }
}
