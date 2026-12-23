//! lists <out folder> <name>=<list.txt> ...
//! Writes <name>.json with WebKit's content rules, and hosts.txt with the domains that are blocked outright.
use adblock::lists::{FilterSet, ParseOptions};
use std::collections::BTreeSet;

/// Options that still mean "blocked on every site".
const LOADS: [&str; 11] = ["third-party", "script", "image", "xmlhttprequest", "subdocument", "ping", "stylesheet", "font", "media", "websocket", "other"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, mut hosts) = (std::path::Path::new(&args[0]), BTreeSet::new());
    for (name, path) in args[1..].iter().filter_map(|a| a.split_once('=')) {
        let text = std::fs::read_to_string(path).unwrap();
        let mut set = FilterSet::new(true);
        set.add_filter_list(text.clone(), ParseOptions::default());
        let (rules, _) = set.into_content_blocking().unwrap();
        // WebKit refuses a list with more than 150 000 rules.
        assert!(rules.len() < 150_000, "{name} has {} rules", rules.len());
        let json = serde_json::to_string(&rules).unwrap();
        println!("{name}: {} rules, {} KB", rules.len(), json.len() / 1024);
        std::fs::write(out.join(format!("{name}.json")), json).unwrap();
        hosts.extend(text.lines().filter_map(|l| l.strip_prefix("||")).filter_map(|l| l.split_once('^'))
            .filter(|(h, rest)| !h.contains(['/', '*']) && (rest.is_empty() || rest.starts_with('$') && rest[1..].split(',').all(|o| LOADS.contains(&o)))).map(|(h, _)| h.to_string()));
    }
    println!("{} domains", hosts.len());
    std::fs::write(out.join("hosts.txt"), hosts.into_iter().collect::<Vec<_>>().join("\n")).unwrap();
}
