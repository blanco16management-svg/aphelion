//! Filter lists → Apple's content rules, using Brave's parser. WebKit compiles the rules once and
//! matches them inside the network process, so blocking costs Aphelion nothing while browsing.
use adblock::content_blocking::CbType;
use adblock::lists::{FilterSet, ParseOptions};
use std::borrow::Cow;
use std::collections::HashSet;

/// name, bundled copy, where newer copies come from
pub const LISTS: &[(&str, &str, &str)] = &[
    ("ads", include_str!("../lists/easylist.txt"), "https://easylist.to/easylist/easylist.txt"),
    ("trackers", include_str!("../lists/easyprivacy.txt"), "https://easylist.to/easylist/easyprivacy.txt"),
    ("extra", include_str!("../lists/ublock-filters.txt"), "https://ublockorigin.github.io/uAssets/filters/filters.txt"),
    ("quick", include_str!("../lists/ublock-quick.txt"), "https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt"),
];
/// WebKit refuses a list with more than 150 000 rules.
#[cfg_attr(windows, allow(dead_code))]
const MAX: usize = 140_000;

fn file(name: &str) -> std::path::PathBuf {
    crate::store::data_dir().join("lists").join(format!("{name}.txt"))
}

pub fn text(name: &str) -> Cow<'static, str> {
    let bundled = LISTS.iter().find(|l| l.0 == name).map_or("", |l| l.1);
    std::fs::read_to_string(file(name)).ok().filter(|t| sane(t, bundled)).map_or(Cow::Borrowed(bundled), Cow::Owned)
}

/// A real filter list of about the usual size, not an error page or a cut-off download.
fn sane(new: &str, bundled: &str) -> bool {
    let head = new.get(..new.len().min(2000)).unwrap_or("");
    !head.contains("<html") && (new.starts_with('[') || new.starts_with('!')) && new.len() > bundled.len() / 3 && new.len() < 30_000_000
}

/// Used from the next launch.
pub fn keep(name: &str, data: &[u8]) -> bool {
    let bundled = LISTS.iter().find(|l| l.0 == name).map_or("", |l| l.1);
    let Ok(new) = std::str::from_utf8(data) else { return false };
    let path = file(name);
    let tmp = path.with_extension("new");
    sane(new, bundled) && std::fs::create_dir_all(path.parent().unwrap()).is_ok() && std::fs::write(&tmp, new).is_ok() && std::fs::rename(tmp, path).is_ok()
}

/// JSON for one list, or None when nothing in it can be converted. `hide`: the half that hides what is left of ads
/// on the page, instead of the half that stops requests. Two halves, because a site can need only one of them.
#[cfg_attr(windows, allow(dead_code))]
pub fn convert(text: &str, hide: bool) -> Option<String> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(text.to_string(), ParseOptions::default());
    let (mut rules, _) = set.into_content_blocking().ok()?;
    // Exceptions count for both.
    rules.retain(|r| match r.action.typ { CbType::CssDisplayNone => hide, CbType::IgnorePreviousRules => true, _ => !hide });
    rules.truncate(MAX);
    (!rules.is_empty()).then(|| serde_json::to_string(&rules).ok()).flatten()
}

/// Changes whenever the lists do, so WebKit's compiled copy is reused until then.
pub fn version(text: &str) -> String {
    let h = text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:x}")
}

/// Domains that are blocked outright, for counting. WebKit doesn't report what it blocked, so Aphelion
/// counts failed loads from these domains: a real number, but on the low side.
pub fn hosts() -> HashSet<String> {
    let texts: Vec<_> = LISTS.iter().map(|l| text(l.0)).collect();
    texts
        .iter()
        .flat_map(|t| t.lines())
        .filter_map(|l| l.strip_prefix("||"))
        .filter_map(|l| l.split_once('^'))
        .filter(|(h, rest)| !h.contains(['/', '*']) && (rest.is_empty() || rest == &"$third-party"))
        .map(|(h, _)| h.to_string())
        .collect()
}

pub fn is_blocked(hosts: &HashSet<String>, host: &str) -> bool {
    let mut h = host;
    loop {
        if hosts.contains(h) {
            return true;
        }
        match h.split_once('.') {
            Some((_, rest)) => h = rest,
            None => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_lists_convert() {
        for (name, text, _) in LISTS {
            for hide in [false, true] {
                let json = convert(text, hide).unwrap();
                let rules = serde_json::from_str::<Vec<serde_json::Value>>(&json).unwrap();
                println!("{name}: {} rules, {} KB", rules.len(), json.len() / 1024);
                assert!(rules.len() > 20 && rules.len() <= MAX, "{name} {}", rules.len());
                let hides = rules.iter().filter(|r| r["action"]["type"] == "css-display-none").count();
                assert_eq!(hides > 0, hide, "{name}");
                assert_eq!(rules.iter().any(|r| r["action"]["type"] == "block"), !hide, "{name}");
            }
        }
    }
    #[test]
    fn refuses_broken_updates() {
        let b = LISTS[0].1;
        assert!(sane(b, b));
        assert!(!sane(&b[..b.len() / 4], b));
        assert!(!sane("<!doctype html><html>", "!"));
    }
    #[test]
    fn knows_ad_hosts() {
        let h = hosts();
        assert!(is_blocked(&h, "securepubads.g.doubleclick.net"));
        assert!(!is_blocked(&h, "github.com"));
    }
}
