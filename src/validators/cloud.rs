//! Validators (checksums) of the regexes in `pywhat/Data/regexes/cloud.json`: add a function,
//! document what it checks and how many random strings pass it, name it in [`VALIDATORS`],
//! and test it. Pure Rust only (the crate builds for wasm32).
//!
//! * `polar-crc32`: a Polar access token: 37 random characters, then the CRC-32 of them
//!   written in Base62 as 6 characters (`generate_token` in polarsource/polar
//!   `server/polar/kit/crypto.py`). 1 in 2^32 random tokens pass.

/// The validators of this area, by the name that a regex gives in its `"Validator"`: add
/// `("name", function)`.
pub(super) const VALIDATORS: super::Table = &[("polar-crc32", polar_crc32)];

const BASE62_ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// CRC-32 (IEEE 802.3, the one of zlib), bit by bit.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// `number` in Base62, padded with `0` to 6 characters (2^32 needs 6 at most).
fn base62_6(mut number: u32) -> [u8; 6] {
    let mut out = [b'0'; 6];
    for slot in out.iter_mut().rev() {
        *slot = BASE62_ALPHABET[(number % 62) as usize];
        number /= 62;
    }
    out
}

/// Whether the last 43 characters of `text` are 37 characters and their Base62 CRC-32.
pub fn polar_crc32(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 43 || !bytes.is_ascii() {
        return false;
    }
    let (random, checksum) = bytes[bytes.len() - 43..].split_at(37);
    base62_6(crc32(random)) == checksum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_check_value() {
        // The check value of CRC-32/ISO-HDLC
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn polar_tokens() {
        // Checksums from Python's zlib.crc32 and Polar's _crc32_to_base62
        assert!(polar_crc32(
            "polar_oat_pyWhatExampleToken00000000000000000002YDnOk"
        ));
        assert!(polar_crc32("abcdefghijklmnopqrstuvwxyzABCDEFGHIJK4WQsSZ"));
        assert!(!polar_crc32(
            "polar_oat_pyWhatExampleToken00000000000000000002YDnOl"
        ));
        assert!(!polar_crc32(
            "polar_oat_pyWhatExampleToken10000000000000000002YDnOk"
        ));
        assert!(!polar_crc32("2YDnOk"));
        assert_eq!(base62_6(u32::MAX), *b"4gfFC3");
        assert_eq!(base62_6(0), *b"000000");
    }
}
