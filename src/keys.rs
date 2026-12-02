//! Keys for new short URLs.
//!
//! The default generator draws `key_length` random characters from the configured alphabet. Unlike
//! the PHP package's default (hashids of the next ID), the keys can't be enumerated and two
//! concurrent requests can't compute the same one. The builder retries while a key is taken.

use crate::config::ShortUrlConfig;

/// Makes keys for new short URLs. Implement it to use your own scheme.
pub trait KeyGenerator: Send + Sync {
    /// A candidate key. The builder checks that no short URL uses it yet and asks again if one does.
    fn generate(&self, config: &ShortUrlConfig) -> laravel::Result<String>;
}

/// The default: `key_length` random characters from `alphabet`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RandomKeyGenerator;

impl KeyGenerator for RandomKeyGenerator {
    fn generate(&self, config: &ShortUrlConfig) -> laravel::Result<String> {
        random_key(&config.alphabet, config.key_length)
    }
}

/// `length` random characters from `alphabet`, without bias: bytes that would favor some characters
/// are drawn again.
pub fn random_key(alphabet: &str, length: usize) -> laravel::Result<String> {
    let characters: Vec<char> = alphabet.chars().collect();
    if characters.len() < 2 || characters.len() > 256 {
        return Err(laravel::abort_with(
            500,
            "The alphabet must have between 2 and 256 characters.",
        ));
    }

    let size = characters.len();
    let limit = 256 - (256 % size);
    let mut key = String::with_capacity(length);
    let mut buffer = [0_u8; 32];

    while key.chars().count() < length {
        getrandom::fill(&mut buffer).map_err(|error| laravel::abort_with(500, error.to_string()))?;

        for byte in buffer
            .iter()
            .map(|byte| usize::from(*byte))
            .filter(|byte| *byte < limit)
        {
            if key.chars().count() == length {
                break;
            }
            key.push(characters[byte % size]);
        }
    }

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_ALPHABET;

    #[test]
    fn keys_have_the_requested_length_and_alphabet() {
        for length in [3, 5, 10, 32] {
            let key = random_key(DEFAULT_ALPHABET, length).unwrap();

            assert_eq!(key.chars().count(), length);
            assert!(key.chars().all(|character| DEFAULT_ALPHABET.contains(character)));
        }
    }

    #[test]
    fn a_small_alphabet_only_uses_its_characters() {
        let key = random_key("ab", 64).unwrap();

        assert!(key.chars().all(|character| character == 'a' || character == 'b'));
        assert!(key.contains('a') && key.contains('b'));
    }

    #[test]
    fn keys_are_not_repeated() {
        let keys: std::collections::BTreeSet<String> =
            (0..1000).map(|_| random_key(DEFAULT_ALPHABET, 10).unwrap()).collect();

        assert_eq!(keys.len(), 1000);
    }
}
