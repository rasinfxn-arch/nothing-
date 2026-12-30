//! The player's own characters (`tools/custom_hero.py`): which there are. Each stands in the place of one of DCUO's bodies that nobody
//! needs, its carrier, in the player's private content folder; the list beside it (`CUSTOM.JSON`) says what they are called.
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub struct Custom {
    pub name: String,
    pub carrier: String,
}

fn listed(said: &[u8]) -> Vec<Custom> {
    let all: serde_json::Value = serde_json::from_slice(said).unwrap_or_default();
    all.as_array().into_iter().flatten().filter_map(|one| Some(Custom { name: one["name"].as_str()?.to_owned(), carrier: one["carrier"].as_str()?.to_owned() })).collect()
}

fn read() -> Vec<Custom> {
    let content = std::env::var_os("DCUO_CONTENT").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("APPDATA")?).join("dcuo-rebirth").join("content")));
    content.and_then(|content| std::fs::read(content.join("CUSTOM.JSON")).ok()).map(|said| listed(&said)).unwrap_or_default()
}

/// All of them. Looked up again every few seconds: one may have come.
pub fn all() -> Vec<Custom> {
    static KNOWN: Mutex<Option<(Instant, Vec<Custom>)>> = Mutex::new(None);
    let Ok(mut known) = KNOWN.lock() else { return Vec::new() };
    if known.as_ref().is_none_or(|known| known.0.elapsed() > Duration::from_secs(4)) {
        *known = Some((Instant::now(), read()));
    }
    known.as_ref().map(|known| known.1.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_what_the_tool_writes() {
        let said = r#"[{"name": "Somebody", "carrier": "DCHRNPCICOVIL271"}]"#;
        assert_eq!(super::listed(said.as_bytes()), [super::Custom { name: "Somebody".into(), carrier: "DCHRNPCICOVIL271".into() }]);
        assert!(super::listed(b"nothing").is_empty());
    }
}
