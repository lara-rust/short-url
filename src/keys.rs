//! New keys: 10 random characters from a 62-letter alphabet (~8·10^17 keys), retrying while the
//! key is taken. Unlike the PHP package's default hashids generator, the keys can't be enumerated
//! and two concurrent requests can't compute the same one.

use crate::models::ShortUrl;

/// The default alphabet of `config/short-url.php`.
pub const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";

/// The key length.
pub const KEY_LENGTH: usize = 10;

/// A random key no short URL uses yet.
pub async fn unique_key() -> laravel::Result<String> {
    loop {
        let key = random_key(KEY_LENGTH)?;

        if !ShortUrl::query().filter(ShortUrl::url_key.eq(&key)).exists().await? {
            return Ok(key);
        }
    }
}

/// A random key from the alphabet. Bytes that would bias the distribution are discarded.
pub fn random_key(length: usize) -> laravel::Result<String> {
    let limit = u8::MAX - (u8::MAX % ALPHABET.len() as u8);
    let mut key = String::with_capacity(length);
    let mut buffer = [0_u8; 32];

    while key.len() < length {
        getrandom::fill(&mut buffer).map_err(|error| laravel::abort_with(500, error.to_string()))?;

        for byte in buffer.iter().copied().filter(|byte| *byte < limit) {
            if key.len() == length {
                break;
            }
            key.push(ALPHABET[usize::from(byte) % ALPHABET.len()] as char);
        }
    }

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_expected_length_and_alphabet() {
        let key = random_key(KEY_LENGTH).unwrap();

        assert_eq!(key.len(), KEY_LENGTH);
        assert!(key.bytes().all(|byte| ALPHABET.contains(&byte)));
    }
}
