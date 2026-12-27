//! lists <out folder> <name>=<list.txt> ...
//! Writes <name>.json with what WebKit blocks, hide.json with what it hides on pages, and hosts.txt with the domains that are blocked outright.
use adblock::lists::{FilterSet, ParseOptions};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Options that still mean "blocked on every site".
const LOADS: [&str; 11] = ["third-party", "script", "image", "xmlhttprequest", "subdocument", "ping", "stylesheet", "font", "media", "websocket", "other"];

fn convert(lines: &[String]) -> Vec<Value> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(lines.join("\n"), ParseOptions::default());
    set.into_content_blocking().unwrap().0.iter().map(|r| serde_json::to_value(r).unwrap()).collect()
}
/// Without the one the converter adds by itself, which would let every page off.
fn exceptions(lines: &[String]) -> Vec<Value> { convert(lines).into_iter().filter(|r| r["trigger"]["url-filter"] != ".*" || !r["trigger"]["if-domain"].is_null()).collect() }
fn kind(r: &Value) -> &str { r["action"]["type"].as_str().unwrap() }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, mut hosts) = (std::path::Path::new(&args[0]), BTreeSet::new());
    let lists: Vec<(&str, String)> = args[1..].iter().filter_map(|a| a.split_once('=')).map(|(n, p)| (n, std::fs::read_to_string(p).unwrap())).collect();

    // "site#@#.x": don't hide .x there. The converter turns it around and hides .x everywhere else, so these are worked in here.
    let mut spared: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for l in lists.iter().flat_map(|x| x.1.lines()) {
        if let Some((d, s)) = l.split_once("#@#") { spared.entry(s).or_default().extend(d.split(',').filter(|d| !d.is_empty() && !d.starts_with('~')).map(|d| format!("~{d}"))) }
    }
    // Sites where nothing general is hidden, and sites where nothing is hidden at all. The converter drops both.
    let (mut general, mut all): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let (mut allowed, mut hidden, mut blocked) = (vec![], vec![], vec![]);
    for (name, text) in &lists {
        let (mut plain, mut ends) = (vec![], vec![]);
        for l in text.lines() {
            if l.starts_with('!') || l.starts_with('[') || l.contains("#@#") { continue }
            if let Some(r) = l.strip_prefix("@@||") {
                if let Some((h, o)) = r.split_once('$') {
                    let o: Vec<&str> = o.split(',').collect(); let on = o.iter().find(|o| o.starts_with("domain=")).map(|o| format!("${o}")).unwrap_or_default();
                    let set = if o.iter().any(|o| ["elemhide", "ehide", "document"].contains(o)) { Some(&mut all) } else if o.iter().any(|o| ["generichide", "ghide"].contains(o)) { Some(&mut general) } else { None };
                    if let Some(set) = set { set.push(format!("@@||{h}{on}")); continue }
                }
            }
            if let Some(s) = l.strip_prefix("##") { if let Some(d) = spared.get(s) { plain.push(format!("{}##{s}", d.join(","))); continue } }
            // "^" at the end means the word stops there. The converter drops it, and then "/log^" also blocks "/logo".
            if !l.contains("##") && !l.starts_with("@@") && l.split('$').next().unwrap().ends_with('^') { ends.push(l.to_string()) } else { plain.push(l.to_string()) }
        }
        let mut blocks = vec![];
        for r in convert(&plain) { match kind(&r) { "css-display-none" => hidden.push(r), "ignore-previous-rules" => allowed.push(r), _ => blocks.push(r) } }
        for r in convert(&ends) {
            let f = r["trigger"]["url-filter"].as_str().unwrap().to_string();
            let mut add = |tail: &str| { let mut r = r.clone(); r["trigger"]["url-filter"] = json!(format!("{f}{tail}")); blocks.push(r) };
            if f.ends_with('$') { add("") } else if f.starts_with("^[^:]+:") && !f.rsplit("\\.)?").next().unwrap().contains('/') { add("[/:]") } else { add("[^a-zA-Z0-9_.%-]"); add("$") }
        }
        blocked.push((*name, blocks));
        hosts.extend(text.lines().filter_map(|l| l.strip_prefix("||")).filter_map(|l| l.split_once('^'))
            .filter(|(h, rest)| !h.contains(['/', '*']) && (rest.is_empty() || rest.starts_with('$') && rest[1..].split(',').all(|o| LOADS.contains(&o)))).map(|(h, _)| h.to_string()));
    }
    // WebKit only makes an exception to what came before it in the same list, so every list gets all of them, at its end.
    for (name, mut rules) in blocked { rules.extend(allowed.iter().cloned()); write(out, name, &rules) }
    let (one, every): (Vec<Value>, Vec<Value>) = hidden.into_iter().partition(|r| !r["trigger"]["if-domain"].is_null());
    write(out, "hide", &[every, exceptions(&general), one, exceptions(&all)].concat());
    println!("{} domains, {} sites without general hiding, {} without any", hosts.len(), general.len(), all.len());
    std::fs::write(out.join("hosts.txt"), hosts.into_iter().collect::<Vec<_>>().join("\n")).unwrap();
}

fn write(out: &std::path::Path, name: &str, rules: &[Value]) {
    // WebKit refuses a list with more than 150 000 rules. One more is added in the app.
    assert!(rules.len() < 149_999, "{name} has {} rules", rules.len());
    let json = serde_json::to_string(rules).unwrap();
    println!("{name}: {} rules, {} KB", rules.len(), json.len() / 1024);
    std::fs::write(out.join(format!("{name}.json")), json).unwrap();
}
