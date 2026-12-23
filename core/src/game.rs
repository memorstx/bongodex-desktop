//! Reads the few Bongo Cat settings listed in the privacy notice. Unity stores them as
//! `NAME_h<hash>` values. Every other value is ignored.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub enum RawValue {
    Number(u32),
    Text(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    #[serde(alias = "SkinItemId", default)]
    pub skin: u32,
    #[serde(alias = "HatItemId", default)]
    pub hat: u32,
    #[serde(alias = "BongosItemId", default)]
    pub bongos: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub equipped: Vec<u32>,
    pub emotes: Vec<u32>,
    pub favorites: Vec<u32>,
    pub presets: Vec<Preset>,
    pub ui_theme: Option<u32>,
}

const MAX_EQUIPPED: usize = 8;
const MAX_EMOTES: usize = 32;
const MAX_FAVORITES: usize = 2000;
const MAX_PRESETS: usize = 500;

/// Removes Unity's `_h<hash>` suffix.
fn setting_name(key: &str) -> &str {
    match key.rsplit_once("_h") {
        Some((name, hash)) if !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => key,
    }
}

/// Version of a numbered setting such as `EQUIPPED_ITEMS_3`.
fn version_of(name: &str, prefix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.strip_prefix('_')?.parse().ok()
}

/// Whether the app is allowed to look at this value at all.
pub fn is_relevant(key: &str) -> bool {
    let name = setting_name(key);
    name == "PRESETS"
        || name == "UI_THEME"
        || favorite_id(name).is_some()
        || version_of(name, "EQUIPPED_ITEMS").is_some()
        || version_of(name, "EQUIPPED_EMOTES").is_some()
}

fn favorite_id(name: &str) -> Option<u32> {
    name.strip_prefix("Favorite_")?.parse().ok()
}

fn clean_ids(mut ids: Vec<u32>, max: usize) -> Vec<u32> {
    ids.retain(|id| (1..1_000_000).contains(id));
    ids.sort_unstable();
    ids.dedup();
    ids.truncate(max);
    ids
}

/// The game keeps older versions of a setting. The newest one holding a JSON list is current.
fn newest_list(values: &[(String, RawValue)], prefix: &str) -> Option<Vec<u32>> {
    values
        .iter()
        .filter_map(|(key, value)| {
            let version = version_of(setting_name(key), prefix)?;
            let RawValue::Text(text) = value else { return None };
            Some((version, serde_json::from_str::<Vec<u32>>(text).ok()?))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, ids)| ids)
}

/// `None` means that the game changed how it stores the equipped items.
pub fn parse(values: &[(String, RawValue)]) -> Option<GameState> {
    let mut state = GameState {
        equipped: clean_ids(newest_list(values, "EQUIPPED_ITEMS")?, MAX_EQUIPPED),
        emotes: clean_ids(newest_list(values, "EQUIPPED_EMOTES").unwrap_or_default(), MAX_EMOTES),
        ..GameState::default()
    };
    for (key, value) in values {
        let name = setting_name(key);
        match value {
            RawValue::Number(1) => state.favorites.extend(favorite_id(name)),
            RawValue::Number(theme) if name == "UI_THEME" && *theme > 0 => state.ui_theme = Some(*theme),
            RawValue::Text(text) if name == "PRESETS" => {
                state.presets = serde_json::from_str(text).unwrap_or_default();
                state.presets.truncate(MAX_PRESETS);
            }
            _ => {}
        }
    }
    state.favorites = clean_ids(state.favorites, MAX_FAVORITES);
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(key: &str, value: &str) -> (String, RawValue) {
        (key.into(), RawValue::Text(value.into()))
    }
    fn number(key: &str, value: u32) -> (String, RawValue) {
        (key.into(), RawValue::Number(value))
    }

    #[test]
    fn reads_the_current_format() {
        let state = parse(&[
            text("EQUIPPED_ITEMS_h1360029109", "579,385,385"),
            text("EQUIPPED_ITEMS_2_h1", "566,265"),
            text("EQUIPPED_ITEMS_3_h3602947449", "[1613,766]"),
            text("EQUIPPED_EMOTES_3_h2", "[526,494]"),
            text("PRESETS_h3", r#"[{"SkinItemId":421,"HatItemId":131,"BongosItemId":0}]"#),
            number("Favorite_599_h4", 1),
            number("Favorite_302_h5", 0),
            number("UI_THEME_h6", 1192),
        ])
        .unwrap();
        assert_eq!(state.equipped, [766, 1613]);
        assert_eq!(state.emotes, [494, 526]);
        assert_eq!(state.favorites, [599]);
        assert_eq!(state.presets, [Preset { skin: 421, hat: 131, bongos: 0 }]);
        assert_eq!(state.ui_theme, Some(1192));
    }

    #[test]
    fn prefers_a_newer_version_and_reports_unknown_formats() {
        let newer = parse(&[text("EQUIPPED_ITEMS_3_h1", "[1]"), text("EQUIPPED_ITEMS_4_h2", "[2]")]);
        assert_eq!(newer.unwrap().equipped, [2]);
        assert_eq!(parse(&[text("EQUIPPED_ITEMS_3_h1", "<xml>")]), None);
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn ignores_everything_else() {
        for key in ["LAST_LOBBY_h1", "playerHidden_1_h2", "unity_connect.session_id_h3", "language_h4", "Favorite_x_h5"] {
            assert!(!is_relevant(key), "{key}");
        }
        assert!(is_relevant("Favorite_599_h1"));
        assert!(is_relevant("EQUIPPED_ITEMS_3_h1"));
    }
}
