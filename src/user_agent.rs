//! What a visit stores from the user agent.
//!
//! The PHP package uses `whichbrowser/parser` 2.1.8, which has no Rust version. This parser doesn't
//! port it: it speaks the same vocabulary (`OS X`, `Samsung Internet`, `Chrome Dev`, `robot`…) with
//! explicit rules drawn from real-world traffic. How closely it matches is measured in
//! `tests/user_agents.rs` against what PHP stored for each sample (`contract/user-agents.golden.json`).

/// The visit fields that come from the user agent, with the values PHP stores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agent {
    pub operating_system: Option<String>,
    pub operating_system_version: Option<String>,
    pub browser: Option<String>,
    pub browser_version: Option<String>,
    pub device_type: Option<&'static str>,
}

/// Robots WhichBrowser knows by name: (marker in the user agent, stored name). The order matters
/// where one marker contains another.
const KNOWN_ROBOTS: [(&str, &str); 17] = [
    ("facebookexternalhit/", "Facebook"),
    ("Googlebot/", "Googlebot"),
    ("bingbot/", "Bing"),
    ("YandexBot/", "Yandex Bot"),
    ("DuckDuckBot/", "DuckDuckGo Bot"),
    ("Baiduspider/", "Baiduspider"),
    ("CCBot/", "Common Crawl Bot"),
    ("SemrushBot/", "Semrush"),
    ("LinkedInBot/", "Linkedin Bot"),
    ("TelegramBot", "TelegramBot"),
    ("Twitterbot/", "Twitterbot"),
    ("Slackbot-LinkExpanding ", "Slackbot Link Checker"),
    ("BuiltWith/", "BuiltWith"),
    ("curl/", "Curl"),
    ("python-requests/", "Python"),
    ("okhttp/", "OkHttp"),
    ("Go-http-client/", "Go Http Client"),
];

/// Words that give away a generic robot. WhichBrowser stores it as a robot with no browser name.
const ROBOT_WORDS: [&str; 4] = ["bot", "crawler", "spider", "scanner"];

/// Reads a user agent like `ParserPhpDriver` plus `Resolver::guessDeviceType` do.
pub fn parse(user_agent: Option<&str>) -> Agent {
    let Some(ua) = user_agent.map(str::trim).filter(|ua| !ua.is_empty()) else {
        return Agent::default();
    };

    if let Some(agent) = robot(ua) {
        return agent;
    }

    // WhatsApp's link preview: WhichBrowser names the app but finds no device or system.
    if let Some(version) = ua
        .strip_prefix("WhatsApp/")
        .and_then(|_| version_after(ua, "WhatsApp/"))
    {
        return Agent {
            browser: Some("WhatsApp".to_owned()),
            browser_version: Some(version.to_owned()),
            ..Agent::default()
        };
    }

    let Some((operating_system, operating_system_version, device_type)) = platform(ua) else {
        return Agent::default();
    };

    let (browser, browser_version) = browser(ua, operating_system == "Android").unzip();

    Agent {
        operating_system: Some(operating_system.to_owned()),
        operating_system_version,
        browser,
        browser_version: browser_version.flatten(),
        device_type: Some(device_type),
    }
}

/// A robot stores no operating system: `ParserPhpDriver` returns `null` for robots.
fn robot(ua: &str) -> Option<Agent> {
    let named = |name: &str, version: Option<String>| Agent {
        browser: Some(name.to_owned()),
        browser_version: version,
        device_type: Some("robot"),
        ..Agent::default()
    };

    for (marker, name) in KNOWN_ROBOTS {
        if ua.contains(marker) {
            return Some(named(name, version_after(ua, marker).map(str::to_owned)));
        }
    }

    if ua.contains("AppEngine-Google") {
        return Some(named("Google App Engine", None));
    }

    // A phone's own user agent may contain one of the words, such as a Cubot handset or a model
    // named "Robot". Robots that imitate a phone say `compatible` or link to a page about them.
    let device = ua.contains("Android") || ua.contains("iPhone") || ua.contains("iPad");
    if device && !ua.contains("compatible") && !ua.contains("+http") {
        return None;
    }

    let lower = ua.to_ascii_lowercase();

    ROBOT_WORDS.iter().any(|word| lower.contains(word)).then(|| Agent {
        device_type: Some("robot"),
        ..Agent::default()
    })
}

/// Operating system, its version and the device type.
fn platform(ua: &str) -> Option<(&'static str, Option<String>, &'static str)> {
    if ua.contains("iPad") {
        return Some(("iOS", ios_version(ua), "tablet"));
    }

    if ua.contains("iPhone") || ua.contains("iPod") {
        return Some(("iOS", ios_version(ua), "mobile"));
    }

    if ua.contains("Android") {
        let version = version_after(ua, "Android ").map(str::to_owned);
        let device = if ua.contains("Mobile") { "mobile" } else { "tablet" };
        return Some(("Android", version, device));
    }

    if let Some(version) = version_after(ua, "Windows NT ") {
        return Some(("Windows", windows_name(version).map(str::to_owned), "desktop"));
    }

    if ua.contains("Mac OS X") {
        return Some(("OS X", mac_version(ua), "desktop"));
    }

    if ua.contains("X11; Darwin") {
        return Some(("Darwin", None, "desktop"));
    }

    if ua.contains("CrOS") {
        return Some(("Chrome OS", None, "desktop"));
    }

    if ua.contains("Linux") {
        return Some(("Linux", None, "desktop"));
    }

    None
}

/// `iPhone OS 18_7` or `CPU OS 27_2_1` are stored with dots: `18.7`, `27.2.1`.
fn ios_version(ua: &str) -> Option<String> {
    let start = ua.find(" OS ").map(|position| position + 4)?;
    let version: String = ua[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '_')
        .collect();

    (!version.is_empty()).then(|| version.replace('_', "."))
}

fn windows_name(version: &str) -> Option<&'static str> {
    match version {
        "10.0" => Some("10"),
        "6.3" => Some("8.1"),
        "6.2" => Some("8"),
        "6.1" => Some("7"),
        "6.0" => Some("Vista"),
        "5.1" | "5.2" => Some("XP"),
        "5.0" => Some("2000"),
        _ => None,
    }
}

/// The 10.x versions with their name, such as `Yosemite 10.10`. 10.15 is not stored: browsers have
/// sent it frozen since macOS 11, so it doesn't tell the real version.
fn mac_version(ua: &str) -> Option<String> {
    let raw = version_after_any(ua, "Mac OS X ")?;
    let mut parts = raw.split(['_', '.']);
    let major = parts.next()?;
    let minor = parts.next()?;

    if major != "10" || minor == "15" {
        return None;
    }

    let name = match minor {
        "0" => "Cheetah",
        "1" => "Puma",
        "2" => "Jaguar",
        "3" => "Panther",
        "4" => "Tiger",
        "5" => "Leopard",
        "6" => "Snow Leopard",
        "7" => "Lion",
        "8" => "Mountain Lion",
        "9" => "Mavericks",
        "10" => "Yosemite",
        "11" => "El Capitan",
        "12" => "Sierra",
        "13" => "High Sierra",
        "14" => "Mojave",
        _ => return None,
    };

    Some(format!("{name} 10.{minor}"))
}

/// Browser and version. Apps and browsers built on Chrome or Safari go first, because their user
/// agent also says `Chrome/` or `Safari/`.
fn browser(ua: &str, android: bool) -> Option<(String, Option<String>)> {
    let named = |name: &str, version: Option<&str>| Some((name.to_owned(), version.map(str::to_owned)));

    if ua.contains("[FB_IAB/") || ua.contains("FBAN/") || ua.contains("FBAV/") {
        return named("Facebook", None);
    }

    if let Some(version) = version_after(ua, "Instagram ") {
        let version: Vec<&str> = version.split('.').take(4).collect();
        return Some(("Instagram".to_owned(), Some(version.join("."))));
    }

    if let Some(version) = version_after(ua, "SamsungBrowser/") {
        return named("Samsung Internet", Some(version));
    }

    for marker in ["EdgA/", "EdgiOS/", "Edg/", "Edge/"] {
        if let Some(version) = version_after(ua, marker) {
            return named("Edge", Some(major(version)));
        }
    }

    if let Some(version) = version_after(ua, "OPR/") {
        let name = if android { "Opera Mobile" } else { "Opera" };
        return named(name, Some(&major_minor(version)));
    }

    if let Some(version) = version_after(ua, "HuaweiBrowser/") {
        return named("Huawei Browser", Some(&major_minor(version)));
    }

    if let Some(version) = version_after(ua, "HeyTapBrowser/") {
        return named("HeyTap Browser", Some(version));
    }

    if let Some(version) = version_after(ua, "MiuiBrowser/") {
        let suffixed = ua.contains(&format!("MiuiBrowser/{version}-"));
        let name = if suffixed { "MIUI Browser Dev" } else { "MIUI Browser" };
        return named(name, Some(version));
    }

    if let Some(version) = version_after(ua, "GSA/") {
        return named("Google Search", Some(version));
    }

    if let Some(version) = version_after(ua, "FxiOS/") {
        return named("Firefox", Some(version));
    }

    if let Some(version) = version_after(ua, "CriOS/") {
        return Some(chrome(version));
    }

    if let Some(version) = version_after(ua, "Firebird/") {
        return named("Firebird", Some(version));
    }

    if let Some(version) = version_after(ua, "Firefox/") {
        let name = if android { "Firefox Mobile" } else { "Firefox" };
        return named(name, Some(version));
    }

    // Android's WebView (`; wv)`) is not stored as a browser.
    if ua.contains("; wv)") {
        return None;
    }

    if let Some(version) = version_after(ua, "HeadlessChrome/").or_else(|| version_after(ua, "Chrome/")) {
        return Some(chrome(version));
    }

    if ua.contains("Safari")
        && let Some(version) = version_after(ua, "Version/")
    {
        return named("Safari", Some(version));
    }

    None
}

/// WhichBrowser stores stable Chrome with its major version (`158`). A version with a build number
/// missing from its data (87 onwards) or an incomplete one (`124.0`) is stored as `Chrome Dev`, with
/// the full version.
fn chrome(version: &str) -> (String, Option<String>) {
    let parts: Vec<&str> = version.split('.').collect();
    let major_number: u32 = parts[0].parse().unwrap_or(0);
    let reduced = parts.len() == 4 && parts[1..].iter().all(|part| *part == "0");
    let known_build = parts.len() == 4 && major_number <= 86;

    if reduced || known_build {
        return ("Chrome".to_owned(), Some(parts[0].to_owned()));
    }

    ("Chrome Dev".to_owned(), Some(version.to_owned()))
}

fn major(version: &str) -> &str {
    version.split('.').next().unwrap_or(version)
}

fn major_minor(version: &str) -> String {
    version.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// The version after `marker`: digits and dots, without a trailing dot.
fn version_after<'a>(ua: &'a str, marker: &str) -> Option<&'a str> {
    let start = ua.find(marker)? + marker.len();
    let rest = &ua[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let version = rest[..end].trim_end_matches('.');

    (!version.is_empty()).then_some(version)
}

/// Like [`version_after`], also accepting `_` as a separator (`10_15_7`).
fn version_after_any<'a>(ua: &'a str, marker: &str) -> Option<&'a str> {
    let start = ua.find(marker)? + marker.len();
    let rest = &ua[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '_'))
        .unwrap_or(rest.len());

    (end > 0).then(|| &rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(
        device_type: &'static str,
        operating_system: Option<&str>,
        operating_system_version: Option<&str>,
        browser: &str,
        browser_version: &str,
    ) -> Agent {
        Agent {
            operating_system: operating_system.map(str::to_owned),
            operating_system_version: operating_system_version.map(str::to_owned),
            browser: Some(browser.to_owned()),
            browser_version: Some(browser_version.to_owned()),
            device_type: Some(device_type),
        }
    }

    #[test]
    fn android_chrome_keeps_the_major_version() {
        assert_eq!(
            parse(Some(
                "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Mobile Safari/537.36"
            )),
            agent("mobile", Some("Android"), Some("10"), "Chrome", "158")
        );
    }

    #[test]
    fn iphone_safari_uses_the_version_token() {
        assert_eq!(
            parse(Some(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1"
            )),
            agent("mobile", Some("iOS"), Some("18.7"), "Safari", "27.2")
        );
    }

    #[test]
    fn robots_have_no_operating_system() {
        assert_eq!(
            parse(Some(
                "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)"
            )),
            agent("robot", None, None, "Facebook", "1.1")
        );
    }

    #[test]
    fn a_missing_user_agent_stores_nothing() {
        assert_eq!(parse(None), Agent::default());
        assert_eq!(parse(Some("Mozilla/5.0")), Agent::default());
    }
}
