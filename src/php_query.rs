//! Query forwarding exactly as the PHP package does it on top of Laravel.
//!
//! Three PHP steps run before the destination sees the query:
//! 1. `parse_str` reads the query, turns `.` and spaces in names into `_`, and builds arrays from `[]`.
//! 2. Laravel's global middleware: `TrimStrings` trims every value and `ConvertEmptyStringsToNull`
//!    turns empty strings into `null`.
//! 3. `http_build_query` drops the `null` values, encodes like `urlencode`, and numbers the lists.
//!
//! That's why `?a=` ends up as `destination?` and `?a.b=1` as `destination?a_b=1`: it's what PHP
//! does today, checked against the real controller in `contract/golden.json`.

use percent_encoding::percent_decode_str;

/// A query value after `parse_str`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Null,
    Text(String),
    Array(Query),
}

/// The keys in the order they arrived, like a PHP array.
pub type Query = Vec<(String, Value)>;

/// The fields `TrimStrings` leaves alone.
const NOT_TRIMMED: [&str; 3] = ["current_password", "password", "password_confirmation"];

/// The destination with the visitor's query forwarded, like `ShortURLController::forwardQueryParams`.
pub fn forward(destination: &str, raw_query: Option<&str>) -> String {
    let query = clean(parse(raw_query.unwrap_or_default()));

    if query.is_empty() {
        return destination.to_owned();
    }

    let separator = if has_query(destination) { '&' } else { '?' };

    format!("{destination}{separator}{}", build(&query))
}

/// `parse_url($destination, PHP_URL_QUERY)` read as a PHP boolean: `""` and `"0"` are false.
fn has_query(destination: &str) -> bool {
    let before_fragment = destination.split('#').next().unwrap_or_default();
    let Some((_, query)) = before_fragment.split_once('?') else {
        return false;
    };

    !query.is_empty() && query != "0"
}

/// Reads a query like PHP's `parse_str`.
pub fn parse(raw: &str) -> Query {
    let mut query = Query::new();

    for pair in raw.split('&').filter(|pair| !pair.is_empty()) {
        let (raw_name, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        register(&mut query, &url_decode(raw_name), url_decode(raw_value));
    }

    query
}

/// PHP's `urldecode`: `+` is a space and `%XX` is a byte; an invalid sequence stays as it is.
fn url_decode(raw: &str) -> String {
    percent_decode_str(&raw.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

/// `php_register_variable_ex`: splits the base name from the `[..]` indexes and stores the value.
fn register(query: &mut Query, name: &str, value: String) {
    let name = name.trim_start_matches(' ');
    let (base, mut rest) = match name.find('[') {
        Some(position) => (&name[..position], Some(&name[position..])),
        None => (name, None),
    };

    let mut base: String = base
        .chars()
        .map(|c| if c == ' ' || c == '.' { '_' } else { c })
        .collect();
    let mut indexes: Vec<Option<String>> = Vec::new();

    while let Some(current) = rest {
        let Some(close) = current[1..].find(']') else {
            // An unclosed `[` in the base name is not an index: PHP turns it into `_`.
            if indexes.is_empty() {
                base.push('_');
                base.push_str(&current[1..]);
            }
            break;
        };

        let index = &current[1..=close];
        indexes.push((!index.is_empty()).then(|| index.to_owned()));

        let after = &current[close + 2..];
        rest = after.starts_with('[').then_some(after);
    }

    if base.is_empty() {
        return;
    }

    assign(query, base, &indexes, value);
}

fn assign(target: &mut Query, key: String, indexes: &[Option<String>], value: String) {
    let Some((first, remaining)) = indexes.split_first() else {
        set(target, key, Value::Text(value));
        return;
    };

    let position = match target.iter().position(|(existing, _)| *existing == key) {
        Some(position) => {
            if !matches!(target[position].1, Value::Array(_)) {
                target[position].1 = Value::Array(Query::new());
            }
            position
        }
        None => {
            target.push((key, Value::Array(Query::new())));
            target.len() - 1
        }
    };

    let Value::Array(children) = &mut target[position].1 else {
        unreachable!("the entry was just made an array");
    };

    let child_key = first.clone().unwrap_or_else(|| next_index(children).to_string());
    assign(children, child_key, remaining, value);
}

/// Replaces the value in place, like a PHP array, or appends it.
fn set(target: &mut Query, key: String, value: Value) {
    match target.iter_mut().find(|(existing, _)| *existing == key) {
        Some(entry) => entry.1 = value,
        None => target.push((key, value)),
    }
}

/// The next index of `$array[] = ...`: the largest integer key plus one, or zero.
fn next_index(items: &Query) -> i64 {
    items
        .iter()
        .filter_map(|(key, _)| canonical_integer(key))
        .max()
        .map_or(0, |max| max + 1)
}

/// A key PHP stores as an integer: a decimal without leading zeros.
fn canonical_integer(key: &str) -> Option<i64> {
    let parsed: i64 = key.parse().ok()?;
    (parsed.to_string() == key).then_some(parsed)
}

/// `TrimStrings` and `ConvertEmptyStringsToNull` over the whole query.
pub fn clean(query: Query) -> Query {
    query
        .into_iter()
        .map(|(key, value)| {
            let trims = !NOT_TRIMMED.contains(&key.as_str());
            let value = clean_value(value, trims);
            (key, value)
        })
        .collect()
}

fn clean_value(value: Value, trims: bool) -> Value {
    match value {
        Value::Null => Value::Null,
        Value::Text(text) => {
            let text = if trims { trim(&text).to_owned() } else { text };
            if text.is_empty() {
                Value::Null
            } else {
                Value::Text(text)
            }
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|(key, value)| (key, clean_value(value, true)))
                .collect(),
        ),
    }
}

/// Laravel's `Str::trim`: Unicode whitespace plus the BOM, zero-width space and left-to-right mark.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{FEFF}' | '\u{200B}' | '\u{200E}'))
}

/// PHP's `http_build_query` with `PHP_QUERY_RFC1738`.
pub fn build(query: &Query) -> String {
    let mut parts = Vec::new();

    for (key, value) in query {
        build_value(&url_encode(key), value, &mut parts);
    }

    parts.join("&")
}

fn build_value(prefix: &str, value: &Value, parts: &mut Vec<String>) {
    match value {
        Value::Null => {}
        Value::Text(text) => parts.push(format!("{prefix}={}", url_encode(text))),
        Value::Array(items) => {
            for (key, child) in items {
                build_value(&format!("{prefix}%5B{}%5D", url_encode(key)), child, parts);
            }
        }
    }
}

/// PHP's `urlencode`: letters, digits and `-_.` stay; a space is `+`; everything else is `%XX`.
pub fn url_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());

    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(byte as char),
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_query_is_appended() {
        assert_eq!(forward("https://x.test/p", Some("a=1&b=2")), "https://x.test/p?a=1&b=2");
    }

    #[test]
    fn a_destination_with_a_query_gets_an_ampersand() {
        assert_eq!(
            forward("https://x.test/p?ref=1", Some("b=2")),
            "https://x.test/p?ref=1&b=2"
        );
    }

    #[test]
    fn a_question_mark_in_the_fragment_is_not_a_query() {
        assert_eq!(forward("https://x.test/p#a?b", Some("x=1")), "https://x.test/p#a?b?x=1");
        assert_eq!(forward("https://x.test/p?", Some("x=1")), "https://x.test/p??x=1");
    }

    #[test]
    fn no_query_leaves_the_destination_alone() {
        assert_eq!(forward("https://x.test/p", None), "https://x.test/p");
        assert_eq!(forward("https://x.test/p", Some("")), "https://x.test/p");
    }

    #[test]
    fn empty_values_are_dropped_but_still_add_the_separator() {
        assert_eq!(forward("https://x.test/p", Some("a=")), "https://x.test/p?");
        assert_eq!(forward("https://x.test/p?ref=1", Some("a=")), "https://x.test/p?ref=1&");
    }

    #[test]
    fn names_with_dots_and_spaces_become_underscores() {
        assert_eq!(
            forward("https://x.test/p", Some("a.b=1&c%20d=2")),
            "https://x.test/p?a_b=1&c_d=2"
        );
    }

    #[test]
    fn lists_and_maps_are_numbered_and_encoded() {
        assert_eq!(
            forward("https://x.test/p", Some("ids[]=1&ids[]=2&f[x][y]=z")),
            "https://x.test/p?ids%5B0%5D=1&ids%5B1%5D=2&f%5Bx%5D%5By%5D=z"
        );
    }

    #[test]
    fn an_unclosed_bracket_becomes_part_of_the_name() {
        assert_eq!(build(&parse("a[b.c=1")), "a_b.c=1");
    }

    #[test]
    fn the_last_duplicate_wins_in_the_first_position() {
        assert_eq!(build(&parse("a=1&b=2&a=3")), "a=3&b=2");
    }

    #[test]
    fn passwords_are_not_trimmed() {
        assert_eq!(build(&clean(parse("password=%20x%20&a=%20y%20"))), "password=+x+&a=y");
    }

    #[test]
    fn encoding_matches_urlencode() {
        assert_eq!(
            url_encode("hola mundo a@b.co ~*/ñ"),
            "hola+mundo+a%40b.co+%7E%2A%2F%C3%B1"
        );
    }
}
