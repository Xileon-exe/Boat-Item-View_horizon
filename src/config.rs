//! The original's settings, one for one from
//! `me.soapsuds.boatiview.fabric.config.BConfig$BClientConfig`, in the same
//! TOML file (`config/boatiview/client.toml`) with the same keys, defaults and
//! comments.
//!
//! The original's two options are `show_hands` and `whitelisted_items`. A list
//! of item ids is not one of Horizon's setting kinds (toggle, choice, range,
//! colour), so the config file stays the place both live, exactly as the
//! original documents it; the mod also offers `show_hands` as a Mods-page
//! toggle, and the file can switch the feature off on its own.

use crate::logic;

/// The file the original writes, under the game's `config/` folder.
pub const CONFIG_FILE: &str = "boatiview/client.toml";

/// The text written when the file is missing: the original's keys, order and
/// defaults, with its `@Comment` texts as TOML comments, plus this port's
/// `whitelist_only`, which the original does not have.
pub const DEFAULT_TEXT: &str = "\
#Toggle whether the item held in hand should be rendered whilst the boat is moving
show_hands = true
#Show the hand whatever it holds. Set to true to keep only the items listed below
whitelist_only = false
#List of items that will make the hand display when a boat is moving. Seperate every entry except the last one with commas
#To include all items for a particular modid use the wildcard character '*'. E.g. modid:*.
#If no Mod ID is specified before the '*' character, all items will be included. E.g. '*'
whitelisted_items = [\"minecraft:filled_map\"]
";

/// `BConfig$BClientConfig`: the client's options, the original's two and this
/// port's `whitelist_only`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    /// `show_hands = true`.
    pub show_hands: bool,
    /// `whitelist_only = false`: show every hand, or only the listed items.
    /// This port's own key, not one of the original's.
    pub whitelist_only: bool,
    /// `whitelisted_items = ["minecraft:filled_map"]`.
    pub whitelisted_items: Vec<String>,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            show_hands: logic::DEFAULT_SHOW_HANDS,
            whitelist_only: logic::DEFAULT_WHITELIST_ONLY,
            whitelisted_items: logic::DEFAULT_WHITELISTED_ITEMS
                .iter()
                .map(|entry| (*entry).to_owned())
                .collect(),
        }
    }
}

/// Reads the original's file: `show_hands` and `whitelisted_items`, in any
/// table (`[client]` or none, as the original's partition file writes them),
/// with `#` comments, single-line or spread-over-lines arrays. Anything else
/// is left alone, and a missing or unreadable key keeps its default.
pub fn parse(text: &str) -> ClientConfig {
    let mut config = ClientConfig::default();
    // An entry whose array has not closed yet, joined from the next lines.
    let mut pending: Option<String> = None;
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if let Some(buffer) = pending.as_mut() {
            buffer.push(' ');
            buffer.push_str(line);
            if brackets_balanced(buffer) {
                let entry = pending.take().unwrap_or_default();
                apply(&mut config, &entry);
            }
            continue;
        }
        if line.is_empty() || line.starts_with('[') {
            continue;
        }
        match split_entry(line) {
            Some((_, value)) if !brackets_balanced(value) => pending = Some(line.to_owned()),
            _ => apply(&mut config, line),
        }
    }
    config
}

/// One `key = value` line of the file.
fn apply(config: &mut ClientConfig, entry: &str) {
    let Some((key, value)) = split_entry(entry) else {
        return;
    };
    match key {
        "show_hands" => {
            if let Some(show) = parse_bool(value) {
                config.show_hands = show;
            }
        }
        "whitelist_only" => {
            if let Some(only) = parse_bool(value) {
                config.whitelist_only = only;
            }
        }
        "whitelisted_items" => {
            if let Some(items) = parse_list(value) {
                config.whitelisted_items = items;
            }
        }
        _ => {}
    }
}

/// `key = value`, trimmed, with a trailing `,` the original's serializer adds
/// to multi-line arrays dropped.
fn split_entry(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    let value = value.trim().trim_end_matches(',').trim();
    (!key.is_empty()).then_some((key, value))
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// An array of strings, as the original's `List<String>` is written.
fn parse_list(value: &str) -> Option<Vec<String>> {
    let value = value.trim();
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    let mut items = Vec::new();
    for part in split_items(inner) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        items.push(parse_string(part)?);
    }
    Some(items)
}

fn split_items(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    for (index, c) in inner.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, ',') => {
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    parts
}

fn parse_string(value: &str) -> Option<String> {
    let value = value.trim();
    let quote = value.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = value.strip_prefix(quote)?.strip_suffix(quote)?;
    Some(unescape(inner))
}

fn unescape(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn brackets_balanced(value: &str) -> bool {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in value.chars() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '[') => depth += 1,
            (None, ']') => depth -= 1,
            _ => {}
        }
    }
    depth <= 0 && quote.is_none()
}

/// `#` starts a comment, unless it is inside a string.
fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (index, c) in line.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '#') => return &line[..index],
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_file_parses_back_to_the_defaults() {
        assert_eq!(parse(DEFAULT_TEXT), ClientConfig::default());
        assert_eq!(ClientConfig::default().show_hands, true);
        assert_eq!(ClientConfig::default().whitelist_only, false);
        assert_eq!(
            ClientConfig::default().whitelisted_items,
            vec!["minecraft:filled_map".to_owned()]
        );
    }

    #[test]
    fn the_original_file_switches_the_feature_off() {
        let text = "show_hands = false\nwhitelisted_items = [\"minecraft:filled_map\"]\n";
        assert!(!parse(text).show_hands);
    }

    /// A file written before `whitelist_only` existed — the original's own
    /// two keys — keeps showing every hand.
    #[test]
    fn a_file_without_the_new_key_shows_every_hand() {
        let text = "show_hands = true\nwhitelisted_items = [\"minecraft:filled_map\"]\n";
        let config = parse(text);
        assert_eq!(config.whitelist_only, false);
        assert_eq!(config, ClientConfig::default());
    }

    #[test]
    fn whitelist_only_is_read_in_both_states() {
        assert!(parse("whitelist_only = true").whitelist_only);
        assert!(!parse("whitelist_only = false").whitelist_only);
        assert!(!parse("whitelist_only = maybe").whitelist_only);
        assert!(parse("[client]\nwhitelist_only = true\n").whitelist_only);
        assert!(parse("  whitelist_only = true # on  \n").whitelist_only);
    }

    #[test]
    fn the_original_partition_table_is_read_too() {
        let text = "[client]\n\tshow_hands = false\n\twhitelisted_items = [\"minecraft:carrot\", \"modid:*\"]\n";
        let config = parse(text);
        assert!(!config.show_hands);
        assert_eq!(config.whitelisted_items, ["minecraft:carrot", "modid:*"]);
    }

    #[test]
    fn comments_and_an_array_spread_over_lines_are_read() {
        let text = "\
# a comment
show_hands = true   # trailing
whitelisted_items = [
    \"minecraft:filled_map\",  # the default
    'minecraft:carrot',
]
";
        let config = parse(text);
        assert_eq!(
            config.whitelisted_items,
            ["minecraft:filled_map", "minecraft:carrot"]
        );
    }

    #[test]
    fn malformed_values_keep_the_defaults() {
        let config = parse("show_hands = maybe\nwhitelisted_items = \"not an array\"\n");
        assert_eq!(config, ClientConfig::default());
        assert_eq!(parse(""), ClientConfig::default());
        assert_eq!(parse("show_hands = false\nshow_hands = true\n").show_hands, true);
    }

    #[test]
    fn an_empty_list_is_kept_empty_as_in_the_original() {
        assert!(parse("whitelisted_items = []").whitelisted_items.is_empty());
    }
}
