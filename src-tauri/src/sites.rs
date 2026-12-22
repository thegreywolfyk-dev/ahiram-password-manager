//! Decides which saved logins belong to the web page that is open.
use std::collections::HashSet;
use std::sync::OnceLock;

use url::{Host, Url};

static LIST: &str = include_str!("public_suffix_list.txt");

/// The part of an address one owner controls: `google.com` for `console.google.com`,
/// but all of `someone.github.io`, because strangers share `github.io`.
fn owner(host: &str) -> Option<String> {
    static RULES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let rules = RULES.get_or_init(|| LIST.lines().filter(|l| !l.starts_with("//")).collect());
    let labels: Vec<&str> = host.trim_end_matches('.').split('.').collect();
    let from = |i: usize| labels[i..].join(".");
    // Longest rule first. "!" marks an exception to a "*" rule. Unlisted endings count as one label.
    let ending = (0..labels.len())
        .find_map(|i| {
            let len = labels.len() - i;
            if rules.contains(format!("!{}", from(i)).as_str()) {
                Some(len - 1)
            } else if rules.contains(from(i).as_str()) || (len > 1 && rules.contains(format!("*.{}", from(i + 1)).as_str())) {
                Some(len)
            } else {
                None
            }
        })
        .unwrap_or(1);
    (labels.len() > ending).then(|| from(labels.len() - ending - 1))
}

/// (host, owner). Numbers, localhost and bare endings have no owner, so only the exact address counts.
fn site(url: &Url) -> Option<(String, String)> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host()?;
    let text = host.to_string().to_ascii_lowercase();
    let own = match host {
        Host::Domain(name) if name.contains('.') => owner(&text).unwrap_or_else(|| text.clone()),
        _ => format!("{text}:{}", url.port_or_known_default()?),
    };
    Some((text, own))
}

/// The page a request is about. Only encrypted pages, or a page on this PC.
fn page(url: &str) -> Option<(String, String)> {
    let url = Url::parse(url).ok()?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    (url.scheme() == "https" || local).then(|| site(&url)).flatten()
}

/// How well a saved address fits the page: 0 is the same host, 1 the same owner, None another site.
pub fn fit(saved: &str, page_url: &str) -> Option<u8> {
    let (host, own) = page(page_url)?;
    let saved = saved.trim();
    let saved = if saved.contains("://") { Url::parse(saved) } else { Url::parse(&format!("https://{saved}")) }.ok()?;
    let (saved_host, saved_own) = site(&saved)?;
    (saved_own == own).then_some(u8::from(saved_host != host))
}

/// A short name for a new login, such as `google.com`.
pub fn name(page_url: &str) -> Option<String> {
    page(page_url).map(|(_, own)| own)
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn a_login_shows_on_its_own_company_and_nowhere_else() {
        let same = [
            ("https://accounts.google.com/signin", "https://console.google.com"),
            ("google.com", "https://accounts.google.com"),
            ("http://www.shop.co.uk", "https://login.shop.co.uk"),
            ("https://supabase.com/dashboard", "https://app.supabase.com"),
            ("http://localhost:3000", "http://localhost:3000"),
        ];
        for (saved, page) in same {
            assert!(fit(saved, page).is_some(), "{saved} should show on {page}");
        }
        assert_eq!(fit("https://google.com", "https://google.com"), Some(0));
        assert_eq!(fit("https://google.com", "https://mail.google.com"), Some(1));

        let other = [
            ("https://google.com", "https://google.com.evil.net"),
            ("https://google.com", "https://notgoogle.com"),
            ("https://google.com", "https://google.co"),
            ("https://google.com", "http://google.com"), // not encrypted
            ("https://google.com", "https://xn--ggle-55da.com"), // look-alike letters
            ("https://google.com@evil.net", "https://google.com"),
            ("https://a.co.uk", "https://b.co.uk"),
            ("https://alice.github.io", "https://mallory.github.io"),
            ("https://one.vercel.app", "https://two.vercel.app"),
            ("https://github.io", "https://mallory.github.io"),
            ("http://localhost:3000", "http://localhost:4000"),
            ("https://192.168.1.1", "https://192.168.1.2"),
            ("android://abc@com.google.android/", "https://google.com"),
            ("", "https://google.com"),
            ("not a site", "https://google.com"),
            ("https://google.com", "file:///C:/google.com"),
        ];
        for (saved, page) in other {
            assert_eq!(fit(saved, page), None, "{saved} must not show on {page}");
        }
    }
}
