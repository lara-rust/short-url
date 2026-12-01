//! How closely the user agent parser matches the PHP package's (whichbrowser/parser 2.1.8) on a
//! sample of real-world user agents (`contract/user-agents.golden.json`). Prints the match rate per
//! field and every mismatch, and requires a minimum per field.

use serde_json::Value;
use short_url::user_agent;

const GOLDEN: &str = include_str!("../contract/user-agents.golden.json");

/// The minimum share of samples that must match PHP, per field. Lowering it is a decision, not a fix.
const MINIMUM_MATCH: f64 = 0.97;

#[test]
fn the_parser_matches_php_on_real_world_user_agents() {
    let samples: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    let fields = [
        "device_type",
        "operating_system",
        "operating_system_version",
        "browser",
        "browser_version",
    ];

    let mut matched = [0_usize; 5];
    let mut misses: Vec<String> = Vec::new();

    for sample in &samples {
        let agent = user_agent::parse(sample["user_agent"].as_str());
        let actual = [
            agent.device_type.map(str::to_owned),
            agent.operating_system,
            agent.operating_system_version,
            agent.browser,
            agent.browser_version,
        ];

        for (index, field) in fields.iter().enumerate() {
            let expected = sample["expected"][field].as_str().map(str::to_owned);
            if actual[index] == expected {
                matched[index] += 1;
            } else {
                misses.push(format!(
                    "{field}: Rust {:?}, PHP {:?} — {}",
                    actual[index],
                    expected,
                    sample["user_agent"].as_str().unwrap_or("(no user agent)")
                ));
            }
        }
    }

    println!("Match with PHP over {} user agents:", samples.len());
    let mut below = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        let ratio = matched[index] as f64 / samples.len() as f64;
        println!("  {field:<26} {:>6.2} %", ratio * 100.0);
        if ratio < MINIMUM_MATCH {
            below.push(*field);
        }
    }
    for miss in &misses {
        println!("  {miss}");
    }

    assert!(below.is_empty(), "below {} %: {below:?}", MINIMUM_MATCH * 100.0);
}
