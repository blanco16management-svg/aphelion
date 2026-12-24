//! Aphelion's own server. It knows usernames and who invited whom, and passes the weather on. Nothing else goes there.

const SERVER: &str = "https://api.aphelionbrowser.com";

pub fn at(path: &str) -> String {
    // A test has a server of its own.
    #[cfg(feature = "drive")]
    if let Ok(s) = std::env::var("APHELION_SERVER") { return format!("{s}/{path}") }
    format!("{SERVER}/{path}")
}
