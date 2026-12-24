//! Emoji as the window names and finds them: the `:name` word being typed
//! and what it suggests, a custom emoji's key and what it puts in a message,
//! a reaction's shortcode, and the names Discord's settings keep favourite
//! and used emoji by ([`discord_key`], [`discord_name`]), from Discord's own
//! table where it differs from GitHub's shortcodes ([`names`]).
//!
//! What draws an emoji is the client's: the functions that list emoji take
//! whether one can be drawn.

use std::collections::HashMap;

use crate::chat::{CustomEmoji, EmojiSet};
use crate::i18n::later;

pub mod card;
pub mod names;

/// Windows 11 and the Noto Color Emoji builds Yapfast is tested with draw Unicode
/// 15.0; newer emoji would show as empty boxes.
pub const NEWEST: emojis::UnicodeVersion = emojis::UnicodeVersion::new(15, 0);

/// Discord offers these standalone letters in addition to Unicode's emoji list.
pub fn regional_indicators() -> &'static [(&'static str, &'static str)] {
    let start = names::NAMES.partition_point(|(name, _)| *name < "regional_indicator_a");
    &names::NAMES[start..start + 26]
}

/// The Discord shortcode and glyph for a single regional indicator.
pub fn regional_indicator(key: &str) -> Option<(&'static str, &'static str)> {
    let mut chars = key.chars();
    let index = u32::from(chars.next()?).checked_sub(0x1F1E6)?;
    if index < 26 && chars.next().is_none() {
        return Some(regional_indicators()[index as usize]);
    }
    None
}

/// The canonical glyph for a Unicode emoji or standalone regional indicator.
pub fn unicode_glyph(key: &str) -> Option<&'static str> {
    emojis::get(key)
        .map(emojis::Emoji::as_str)
        .or_else(|| regional_indicator(key).map(|(_, glyph)| glyph))
}

/// The glyph for a Unicode shortcode.
pub fn glyph_by_shortcode(name: &str) -> Option<&'static str> {
    let letter = name.strip_prefix("regional_indicator_");
    if let Some([letter @ b'a'..=b'z']) = letter.map(str::as_bytes) {
        return Some(regional_indicators()[usize::from(letter - b'a')].1);
    }
    emojis::get_by_shortcode(name).map(emojis::Emoji::as_str)
}

/// A custom emoji's reaction key, Discord's `name:id`.
pub fn custom_key(emoji: &CustomEmoji) -> String {
    format!("{}:{}", emoji.text.trim_matches(':'), emoji.id)
}

/// What an emoji puts in the composer: the emoji itself, or a custom emoji's
/// `:name:`, which goes out in Discord's form; see `crate::chat::wire_emoji`.
/// The link of an emoji this account can't use ([`emoji_link`]) goes in as
/// `[name](link)`, which the composer shows as the emoji; a sticker's goes
/// in as it is.
pub fn composer_text(key: &str) -> String {
    if is_link(key) {
        return match named_in_link(key) {
            Some((_, name, _)) => format!("[{}]({key})", crate::links::escape_markdown(name)),
            None => key.to_owned(),
        };
    }
    match key.split_once(':') {
        Some((name, _)) => format!(":{name}:"),
        None => key.to_owned(),
    }
}

/// [`composer_text`], telling apart custom emoji that share a name as
/// Discord's composer does: the first of `usable` keeps `:think:`, the next
/// is `:think~1:`, then `:think~2:`, so the one picked is the one sent
/// (`crate::chat::wire_emoji` reads the number back).
pub fn composer_text_among(key: &str, usable: &[CustomEmoji]) -> String {
    let text = composer_text(key);
    if is_link(key) {
        return text;
    }
    let Some((name, id)) = key.split_once(':') else {
        return text;
    };
    let place = usable
        .iter()
        .filter(|emoji| emoji.text.trim_matches(':') == name)
        .position(|emoji| emoji.id == id);
    match place {
        Some(place) if place > 0 => format!(":{name}~{place}:"),
        _ => text,
    }
}

/// Whether `key` is a link that [`emoji_link`] or [`sticker_link`] made,
/// rather than an emoji's key.
pub fn is_link(key: &str) -> bool {
    key.starts_with("https://")
}

/// A custom emoji's picture as a link to send in its place, where this
/// account can't use it (another server's, or an animated one, without
/// Nitro): Discord shows the link as the picture. The size is that of a
/// large emoji in a message; `name` keeps its name for the picture's alt
/// text.
pub fn emoji_link(emoji: &CustomEmoji) -> String {
    let name = emoji.text.trim_matches(':');
    let animated = if emoji.animated { "&animated=true" } else { "" };
    format!(
        "https://cdn.discordapp.com/emojis/{}.webp?size=48{animated}&name={name}",
        emoji.id
    )
}

/// The id and name of the emoji [`emoji_link`], or FakeNitro, made `link`
/// for, and whether it moves.
fn named_in_link(link: &str) -> Option<(&str, &str, bool)> {
    let rest = ["https://cdn.discordapp.com", "https://media.discordapp.net"]
        .into_iter()
        .find_map(|host| link.strip_prefix(host))?
        .strip_prefix("/emojis/")?;
    let (file, query) = rest.split_once('?')?;
    let (id, extension) = file.split_once('.')?;
    let name = query
        .split('&')
        .find_map(|part| part.strip_prefix("name="))?;
    let named = name.len() >= 2
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let numbered = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    let moves = extension == "gif" || query.split('&').any(|part| part == "animated=true");
    (named && numbered && matches!(extension, "webp" | "png" | "gif")).then_some((id, name, moves))
}

/// Kairo: the emoji a link stands for, when `shown`, the link's words, are
/// its name or the link itself: one with words of its own is a link.
#[cfg(feature = "discord")]
pub fn from_link(link: &str, shown: &str) -> Option<CustomEmoji> {
    let (id, name, animated) = named_in_link(link)?;
    (shown == name || shown == link).then(|| CustomEmoji {
        text: format!(":{name}:"),
        id: id.to_owned(),
        animated,
        usable: true,
        picture: yapfast_discord::ready::custom_emoji(
            id,
            animated,
            crate::chat::EMOJI_PICTURE_SIZE,
        ),
    })
}

/// Kairo: the emoji written as links in `text`, `[name](link)`, each where
/// it is and with its link.
#[cfg(feature = "discord")]
pub fn linked_in(text: &str) -> Vec<(std::ops::Range<usize>, CustomEmoji, String)> {
    use crate::inline::{Event, Tag};
    if !text.contains("/emojis/") {
        return Vec::new();
    }
    crate::inline::parse(text)
        .into_iter()
        .filter_map(|(event, range)| {
            let link = match event {
                Event::Start(Tag::Link(link)) | Event::Address(link) => link,
                _ => return None,
            };
            let shown = crate::inline::plain(&text[range.clone()]);
            Some((range, from_link(link, &shown)?, link.to_owned()))
        })
        .collect()
}

/// Kairo: a message that is one emoji's link and nothing else, as the link
/// alone, which Discord shows as the picture without any words.
#[cfg(feature = "discord")]
pub fn alone(text: &str) -> Option<String> {
    let text = text.trim();
    match linked_in(text).as_slice() {
        [(range, _, link)] if *range == (0..text.len()) => Some(link.clone()),
        _ => None,
    }
}

/// A sticker's picture as a link to send in its place, where this account
/// can't send it. A Lottie sticker (format 3) has no picture Discord would
/// show from a link, so it has none.
pub fn sticker_link(sticker: &crate::chat::Sticker) -> Option<String> {
    let extension = match sticker.format {
        1 | 2 => "png",
        4 => "gif",
        _ => return None,
    };
    Some(format!(
        "https://media.discordapp.net/stickers/{}.{extension}?size=160",
        sticker.id
    ))
}

static LINKS_ALWAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether every custom emoji and sticker goes as a link, even ones this
/// account could use, as Settings → Kairo can have it to try links with
/// Nitro; `YAPFAST_EMOJI_LINKS=always` does too. Otherwise only the ones
/// it can't use do.
pub fn links_always() -> bool {
    LINKS_ALWAYS.load(std::sync::atomic::Ordering::Relaxed)
        || std::env::var("YAPFAST_EMOJI_LINKS").is_ok_and(|value| value == "always")
}

/// Has every custom emoji and sticker go as a link, or only those this
/// account can't use.
pub fn set_links_always(on: bool) {
    LINKS_ALWAYS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// An emoji's name as a picker shows it: "Thumbs up", or a custom one's
/// `:name:`.
pub fn title(key: &str) -> String {
    if let Some((name, _)) = regional_indicator(key) {
        return format!(":{name}:");
    }
    if let Some((name, id)) = key.split_once(':')
        && !name.is_empty()
        && id.bytes().all(|byte| byte.is_ascii_digit())
    {
        return format!(":{name}:");
    }
    let name = emojis::get(key).map_or(key, emojis::Emoji::name);
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A reaction's emoji as Discord's client names it: `:name:` for a custom
/// one, whose key is already that, and the first shortcode of a Unicode one
/// that's a word, such as `:thumbsup:` rather than `:+1:`; the emoji itself
/// without one.
pub fn shortcode(key: &str) -> String {
    if let Some((name, _)) = regional_indicator(key) {
        return format!(":{name}:");
    }
    if key.starts_with(':') && key.ends_with(':') && key.len() > 2 {
        return key.to_owned();
    }
    let codes = || {
        emojis::get(key)
            .into_iter()
            .flat_map(emojis::Emoji::shortcodes)
    };
    codes()
        .find(|code| code.starts_with(|c: char| c.is_ascii_alphanumeric()))
        .or_else(|| codes().next())
        .map_or_else(|| key.to_owned(), |code| format!(":{code}:"))
}

/// Emoji names shorter than this aren't looked up while typing, as on Discord.
const MIN_QUERY: usize = 2;
const MAX_QUERY: usize = 32;

/// The `:name` word ending at `cursor`, a byte offset into `text`: where its
/// `:` is, and the name so far, of at least two letters.
pub fn query(text: &str, cursor: usize) -> Option<(usize, &str)> {
    let before = text.get(..cursor)?;
    let colon = before.rfind(':')?;
    let query = &before[colon + 1..];
    let starts_word = before[..colon]
        .chars()
        .next_back()
        .is_none_or(|previous| previous.is_whitespace() || "([{\"'".contains(previous));
    let name = |c: char| c.is_ascii_alphanumeric() || "_+-".contains(c);
    (starts_word && (MIN_QUERY..=MAX_QUERY).contains(&query.len()) && query.chars().all(name))
        .then_some((colon, query))
}

/// An emoji a list offers: its key (the emoji, or a custom one's `name:id`)
/// and the name it's offered by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub key: String,
    pub name: String,
}

/// Suggestions for a `:name` being typed, at most `limit`: emoji whose name
/// starts with `query`, then those whose name contains it, a server's custom
/// emoji first, of the Unicode ones those `drawn` says the client draws. Each
/// is named by its `:name:`.
pub fn suggestions(
    query: &str,
    custom: &[EmojiSet],
    drawn: impl Fn(&str) -> bool,
    limit: usize,
) -> Vec<Found> {
    let query = query.to_lowercase();
    // The emoji's rank and the name it matched by.
    let rank = |lower: &str| {
        if lower == query {
            Some(0)
        } else if lower.starts_with(&query) {
            Some(1)
        } else if lower.contains(&query) {
            Some(2)
        } else {
            None
        }
    };
    let mut found: Vec<(u8, bool, String, String)> = Vec::new();
    for emoji in custom.iter().flat_map(|set| &set.emoji) {
        let name = emoji.text.trim_matches(':');
        if let Some(rank) = rank(&name.to_lowercase()) {
            found.push((rank, false, name.to_owned(), custom_key(emoji)));
        }
    }
    for emoji in emojis::iter().filter(|emoji| offered(emoji, &drawn)) {
        if let Some((rank, code)) = emoji
            .shortcodes()
            .filter_map(|code| Some((rank(&code.to_lowercase())?, code)))
            .min_by_key(|(rank, _)| *rank)
        {
            found.push((rank, true, code.to_owned(), emoji.as_str().to_owned()));
        }
    }
    for &(name, glyph) in regional_indicators() {
        if let Some(rank) = rank(name)
            && drawn(glyph)
        {
            found.push((rank, true, name.to_owned(), glyph.to_owned()));
        }
    }
    // Stable, so each rank keeps custom emoji, then Unicode's own order.
    found.sort_by_key(|(rank, unicode, ..)| (*rank, *unicode));
    found
        .into_iter()
        .take(limit)
        .map(|(_, _, name, key)| Found {
            key,
            name: format!(":{name}:"),
        })
        .collect()
}

/// Whether a list offers this Unicode emoji: one of the versions Discord's
/// client offers that the client draws.
pub fn offered(emoji: &emojis::Emoji, drawn: impl Fn(&str) -> bool) -> bool {
    emoji.unicode_version() <= NEWEST && drawn(emoji.as_str())
}

/// The picker's key for an emoji as Discord's settings name it, and whether it
/// may be used here: a custom emoji's id, found in `custom`, or a Unicode
/// emoji's Discord name, such as `slight_smile`, `thumbsup_tone2`,
/// `person_tone1_bald` or `flag_fr`, from Discord's own names where they differ
/// from GitHub's shortcodes. `None` for a custom emoji not there, or a name
/// Yapfast doesn't know. A number can be a Unicode emoji's name too: `100`.
pub fn discord_key(name: &str, custom: &HashMap<&str, &CustomEmoji>) -> Option<(String, bool)> {
    if let Some(emoji) = custom.get(name) {
        return Some((custom_key(emoji), emoji.usable));
    }
    if name.starts_with("regional_indicator_") {
        return glyph_by_shortcode(name).map(|glyph| (glyph.to_owned(), true));
    }
    // A skin tone comes last in most names, but in some within them.
    let (base, tone) = match name.split_once("_tone") {
        Some((start, rest)) if !rest.contains("_tone") => {
            let (tone, end) = rest.split_at_checked(1)?;
            (format!("{start}{end}"), tone)
        }
        _ => (name.to_owned(), ""),
    };
    let names = names::NAMES;
    let emoji = names
        .binary_search_by_key(&base.as_str(), |(name, _)| name)
        .ok()
        .and_then(|at| emojis::get(names[at].1))
        .or_else(|| country_flag(&base))
        .or_else(|| emojis::get_by_shortcode(&base))?;
    let emoji = match tone {
        "" => emoji,
        "1" => emoji.with_skin_tone(emojis::SkinTone::Light)?,
        "2" => emoji.with_skin_tone(emojis::SkinTone::MediumLight)?,
        "3" => emoji.with_skin_tone(emojis::SkinTone::Medium)?,
        "4" => emoji.with_skin_tone(emojis::SkinTone::MediumDark)?,
        "5" => emoji.with_skin_tone(emojis::SkinTone::Dark)?,
        _ => return None,
    };
    (emoji.unicode_version() <= NEWEST).then(|| (emoji.as_str().to_owned(), true))
}

/// The name Discord's settings keep the emoji of picker key `key` by, as
/// [`discord_key`] reads it back: a custom emoji's id, or a Unicode emoji's
/// Discord name without its skin tone, as Discord's client stars the emoji
/// itself.
pub fn discord_name(key: &str) -> Option<String> {
    if let Some((_, id)) = key.rsplit_once(':') {
        return Some(id.to_owned());
    }
    if let Some((name, _)) = regional_indicator(key) {
        return Some(name.to_owned());
    }
    let emoji = emojis::get(key)?;
    let base = emoji
        .with_skin_tone(emojis::SkinTone::Default)
        .unwrap_or(emoji);
    let flag = || {
        let letters: Option<String> = base
            .as_str()
            .chars()
            .map(|point| {
                let letter = u32::from(point).checked_sub(0x1F1E6)?;
                (letter < 26).then(|| char::from(b'a' + letter as u8))
            })
            .collect();
        letters
            .filter(|letters| letters.len() == 2)
            .map(|letters| format!("flag_{letters}"))
    };
    // The emoji's first name, which Discord's client takes a favourite out
    // by, then any other it reads back as this emoji: some of GitHub's name
    // another one on Discord.
    let none = HashMap::new();
    let plain = |text: &str| text.replace('\u{FE0F}', "");
    let first = names::FIRST
        .iter()
        .find(|(glyph, _)| plain(glyph) == plain(base.as_str()))
        .map(|(_, name)| (*name).to_owned());
    first
        .into_iter()
        .chain(
            base.shortcodes()
                .filter(|code| code.starts_with(|c: char| c.is_ascii_alphanumeric()))
                .map(str::to_owned),
        )
        .chain(
            names::NAMES
                .iter()
                .filter(|(_, glyph)| {
                    emojis::get(glyph).map(emojis::Emoji::as_str) == Some(base.as_str())
                })
                .map(|(name, _)| (*name).to_owned()),
        )
        .chain(flag())
        .chain(base.shortcodes().map(str::to_owned))
        .find(|name| discord_key(name, &none).is_some_and(|(found, _)| found == base.as_str()))
}

/// The flag `flag_xx` names, from its country's two letters: GitHub's shortcode
/// `cl` is the CL button, not Chile's flag.
fn country_flag(name: &str) -> Option<&'static emojis::Emoji> {
    let code = name.strip_prefix("flag_").filter(|code| code.len() == 2)?;
    let flag: String = code
        .bytes()
        .map(|letter| char::from_u32(0x1F1E6 + u32::from(letter.checked_sub(b'a')?)))
        .collect::<Option<_>>()?;
    emojis::get(&flag)
}

/// The picker's keys of the emoji `names`, those Discord's settings name, and
/// whether each may be used here, leaving out those there's no showing.
pub fn discord_keys<'a>(
    names: impl IntoIterator<Item = &'a String>,
    custom: &HashMap<&str, &CustomEmoji>,
) -> Vec<(String, bool)> {
    names
        .into_iter()
        .filter_map(|name| discord_key(name, custom))
        .collect()
}

/// Unicode's categories as the pickers head them, with the emoji each is
/// shown by on the picker's rail. The names are English, for the window to
/// translate where it shows them.
pub fn category(group: emojis::Group) -> (&'static str, &'static str) {
    match group {
        emojis::Group::SmileysAndEmotion => ("😀", later("Smileys & emotion")),
        emojis::Group::PeopleAndBody => ("👋", later("People & body")),
        emojis::Group::AnimalsAndNature => ("🐻", later("Animals & nature")),
        emojis::Group::FoodAndDrink => ("🍔", later("Food & drink")),
        emojis::Group::TravelAndPlaces => ("✈️", later("Travel & places")),
        emojis::Group::Activities => ("⚽", later("Activities")),
        emojis::Group::Objects => ("💡", later("Objects")),
        emojis::Group::Symbols => ("🔣", later("Symbols")),
        emojis::Group::Flags => ("🏁", later("Flags")),
    }
}

/// The Unicode emoji whose name or a shortcode holds `query`, lowercase.
pub fn matches(emoji: &emojis::Emoji, query: &str) -> bool {
    emoji.name().contains(query) || emoji.shortcodes().any(|code| code.contains(query))
}

/// The Unicode emoji a `:name:` stands for, as Discord's client turns one
/// typed in the composer into the emoji itself: `:sob:` is 😭. None for a
/// name a custom emoji in `custom` has (it goes out as that emoji), or one
/// no emoji has.
fn shortcode_glyph(name: &str, custom: &[CustomEmoji]) -> Option<String> {
    let valid = name.len() >= 2
        && name.len() <= MAX_QUERY
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'));
    if !valid
        || custom
            .iter()
            .any(|emoji| emoji.text.trim_matches(':') == name)
    {
        return None;
    }
    discord_key(name, &HashMap::new())
        .map(|(key, _)| key)
        .filter(|key| !key.contains(':'))
}

/// Whether a `:name:` may start after `before`: at the start, or after a
/// space or punctuation, not inside a word, a time (`10:30:45`) or a
/// custom emoji's `<:name:id>`.
fn starts_after(before: Option<char>) -> bool {
    before.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, ':' | '<' | '_')))
}

/// A `:name:` just typed, its closing colon at `caret`'s left: where it
/// starts and the emoji to put there, as Discord's composer does as the
/// colon goes in. Not in code, between backticks.
pub fn typed_shortcode(
    text: &str,
    caret: usize,
    custom: &[CustomEmoji],
) -> Option<(usize, String)> {
    let before = text.get(..caret)?.strip_suffix(':')?;
    let open = before.rfind(':')?;
    let name = &before[open + 1..];
    let start_ok = starts_after(before[..open].chars().next_back());
    let after_ok = text[caret..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric());
    let in_code = before[..open].matches('`').count() % 2 == 1;
    if !start_ok || !after_ok || in_code {
        return None;
    }
    Some((open, shortcode_glyph(name, custom)?))
}

/// `text` with each `:name:` of a Unicode emoji, outside code, as the emoji
/// itself, as Discord's client sends what it typed: other clients show
/// `:sob:` as written. A custom emoji's name is left for
/// [`crate::chat::wire_emoji`].
pub fn unicode_shortcodes(text: &str, custom: &[CustomEmoji]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut code = false;
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        if next == '`' {
            code = !code;
        }
        if !code
            && next == ':'
            && starts_after(out.chars().next_back())
            && let Some(end) = rest[1..].find(':')
            && rest[end + 2..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric())
            && let Some(glyph) = shortcode_glyph(&rest[1..1 + end], custom)
        {
            out.push_str(&glyph);
            rest = &rest[end + 2..];
            continue;
        }
        out.push(next);
        rest = &rest[next.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(text: &str, id: &str, usable: bool) -> CustomEmoji {
        CustomEmoji {
            text: text.into(),
            id: id.into(),
            animated: false,
            usable,
            picture: String::new(),
        }
    }

    #[test]
    fn a_typed_shortcode_becomes_its_emoji_as_discords_composer_does() {
        let pog = [custom(":pog:", "5", true)];
        let typed = |text: &str| typed_shortcode(text, text.len(), &pog);
        assert_eq!(typed("so sad :sob:"), Some((7, "😭".into())));
        assert_eq!(typed(":joy:"), Some((0, "😂".into())));
        assert_eq!(typed(":+1:"), Some((0, "👍".into())));
        assert_eq!(typed("at 10:30:"), None, "a time");
        assert_eq!(typed(":pog:"), None, "a custom emoji's, sent as it");
        assert_eq!(typed("`code :sob:"), None, "in code");
        assert_eq!(typed(":nothing_by_this_name:"), None);
        assert_eq!(typed("word:sob:"), None, "inside a word");
        // Only where the colon was just typed.
        assert_eq!(typed_shortcode(":sob: x", 7, &pog), None);
    }

    #[test]
    fn a_sent_messages_shortcodes_go_as_their_emoji() {
        let pog = [custom(":pog:", "5", true)];
        assert_eq!(
            unicode_shortcodes("gg :sob::joy: :pog: `:sob:` 10:30:45 <:sob:1> :nope:", &pog),
            "gg 😭😂 :pog: `:sob:` 10:30:45 <:sob:1> :nope:"
        );
    }

    #[test]
    fn written_custom_emoji_are_found_where_they_sit() {
        let usable = [custom(":think:", "1", true), custom(":think:", "3", true)];
        let text = "a :think: b :think~1: `:think:` <:think:1> 10:30 :nope:";
        let found: Vec<_> = crate::chat::custom_emoji_in(text, &usable)
            .into_iter()
            .map(|(range, emoji)| (range, emoji.id.as_str()))
            .collect();
        assert_eq!(found, [(2..9, "1"), (12..21, "3")]);
    }

    #[test]
    fn the_picked_one_of_emoji_sharing_a_name_is_the_one_sent() {
        let usable = [
            custom(":think:", "1", true),
            custom(":pog:", "2", true),
            custom(":think:", "3", true),
            custom(":think:", "4", true),
        ];
        assert_eq!(composer_text_among("think:1", &usable), ":think:");
        assert_eq!(composer_text_among("think:3", &usable), ":think~1:");
        assert_eq!(composer_text_among("think:4", &usable), ":think~2:");
        assert_eq!(composer_text_among("pog:2", &usable), ":pog:");
        assert_eq!(
            crate::chat::wire_emoji(":think: :think~1: :think~2: :think~9: :pog:", &usable),
            "<:think:1> <:think:3> <:think:4> :think~9: <:pog:2>"
        );
    }

    #[test]
    fn emoji_links() {
        let mut emoji = custom(":pog:", "123", false);
        assert_eq!(
            emoji_link(&emoji),
            "https://cdn.discordapp.com/emojis/123.webp?size=48&name=pog"
        );
        emoji.animated = true;
        assert_eq!(
            emoji_link(&emoji),
            "https://cdn.discordapp.com/emojis/123.webp?size=48&animated=true&name=pog"
        );
        // A link goes into the composer behind the emoji's name; a key still
        // becomes `:name:`.
        let link = emoji_link(&emoji);
        assert_eq!(composer_text(&link), format!("[pog]({link})"));
        let sticker = "https://media.discordapp.net/stickers/1.png?size=160";
        assert_eq!(composer_text(sticker), sticker);
        assert_eq!(composer_text("pog:123"), ":pog:");
    }

    /// `[name](link)` is the emoji, wherever it's read back; a link with
    /// other words, or in code, isn't.
    #[cfg(feature = "discord")]
    #[test]
    fn emoji_read_back_from_links() {
        let mut emoji = custom(":big_heart:", "123", false);
        emoji.animated = true;
        let link = emoji_link(&emoji);
        let written = composer_text(&link);
        assert_eq!(written, format!("[big\\_heart]({link})"));
        let text = format!("hi {written}{written} [look]({link}) `{written}`");
        let found = linked_in(&text);
        assert_eq!(found.len(), 2);
        assert_eq!(&text[found[0].0.clone()], written);
        assert_eq!((found[0].1.id.as_str(), found[0].1.animated), ("123", true));
        assert_eq!(found[0].1.text, ":big_heart:");
        // Alone, it goes as the link, whose words Discord hides.
        assert_eq!(alone(&format!(" {written} ")), Some(link));
        assert_eq!(alone(&text), None);
        emoji.id = "x".into();
        assert!(from_link(&emoji_link(&emoji), "big_heart").is_none());
        assert!(from_link("https://evil.example/emojis/1.png?name=pog", "pog").is_none());
    }

    #[test]
    fn sticker_links() {
        let mut sticker = crate::chat::Sticker {
            id: "9".into(),
            format: 1,
            ..Default::default()
        };
        assert_eq!(
            sticker_link(&sticker).as_deref(),
            Some("https://media.discordapp.net/stickers/9.png?size=160")
        );
        sticker.format = 4;
        assert_eq!(
            sticker_link(&sticker).as_deref(),
            Some("https://media.discordapp.net/stickers/9.gif?size=160")
        );
        sticker.format = 3;
        assert_eq!(
            sticker_link(&sticker),
            None,
            "Lottie has no picture to link"
        );
    }

    #[test]
    fn finds_emoji_by_discord_names() {
        assert!(
            names::NAMES.windows(2).all(|pair| pair[0].0 < pair[1].0),
            "sorted"
        );
        let talk = custom(":talk:", "5", false);
        let custom = HashMap::from([("5", &talk)]);
        let key = |name| discord_key(name, &custom).map(|(key, _)| key);
        // Discord's own names, then GitHub's that it shares.
        assert_eq!(key("skull_crossbones").as_deref(), Some("☠️"));
        assert_eq!(key("slight_smile").as_deref(), Some("🙂"));
        assert_eq!(key("joy").as_deref(), Some("😂"));
        assert_eq!(key("thumbsup_tone4").as_deref(), Some("👍🏾"));
        assert_eq!(key("person_tone1_bald").as_deref(), Some("🧑🏻‍🦲"));
        assert_eq!(key("6"), None, "a custom emoji not usable here");
        assert_eq!(key("no_such_emoji"), None);
        // Whether it may be used comes with a custom emoji.
        assert_eq!(discord_key("5", &custom), Some(("talk:5".into(), false)));
        // A number that's no custom emoji can be a Unicode emoji's name.
        assert_eq!(key("100").as_deref(), Some("💯"));
        assert_eq!(key("1234").as_deref(), Some("🔢"));
        // Flags are their country's, though GitHub's shortcode is something else.
        assert_eq!(key("flag_fr").as_deref(), Some("🇫🇷"));
        assert_eq!(key("flag_cl").as_deref(), Some("🇨🇱"));
        assert_eq!(key("flag_tv").as_deref(), Some("🇹🇻"));
        // Where JoyPixels and Discord mean different emoji by a name.
        assert_eq!(key("beach_umbrella").as_deref(), Some("⛱️"));
        assert_eq!(key("city_sunset").as_deref(), Some("🌇"));
    }

    #[test]
    fn names_an_emoji_as_discord_keeps_its_favourites() {
        // As Discord's settings name them, read back to the same emoji.
        for (key, name) in [
            ("☠️", "skull_crossbones"),
            ("🙂", "slight_smile"),
            ("😂", "joy"),
            ("🇫🇷", "flag_fr"),
            ("🇨🇱", "flag_cl"),
            ("💯", "100"),
            ("⛱️", "beach_umbrella"),
            ("talk:5", "5"),
        ] {
            assert_eq!(discord_name(key).as_deref(), Some(name), "{key}");
        }
        // Discord's first name, not GitHub's `+1` or the `thumbs_up` it reads
        // too, and a hyphen as Discord writes it.
        assert_eq!(discord_name("👍").as_deref(), Some("thumbsup"));
        assert_eq!(discord_name("📧").as_deref(), Some("e_mail"));
        // A skin tone is the emoji itself, which Discord's client stars.
        assert_eq!(discord_name("👍🏾").as_deref(), Some("thumbsup"));
        assert_eq!(discord_name("not an emoji"), None);
    }

    #[test]
    fn suggests_emoji_for_the_name_being_typed() {
        assert_eq!(query("look :thu", 9), Some((5, "thu")));
        assert_eq!(query(":+1", 3), Some((0, "+1")));
        assert_eq!(query("(:pizza", 7), Some((1, "pizza")));
        assert_eq!(query("look :t", 7), None, "two letters at least");
        assert_eq!(query("at 10:30", 8), None, "not after a letter or digit");
        assert_eq!(query(":thumbs up", 10), None, "a space ends it");
        assert_eq!(query(":pog:", 5), None, "a closed name");

        let custom = [EmojiSet {
            id: "90".into(),
            server: "Games".into(),
            icon: None,
            emoji: vec![custom(":thunk:", "5", true)],
        }];
        let all = |_: &str| true;
        let found = suggestions("thu", &custom, all, 10);
        assert_eq!(found[0].key, "thunk:5", "a server's emoji first");
        assert_eq!(found[0].name, ":thunk:");
        assert!(
            found[1..]
                .iter()
                .any(|found| found.key == "👍" && found.name == ":thumbsup:")
        );
        assert!(found.len() <= 10);
        let exact = suggestions("pizza", &[], all, 10);
        assert_eq!(
            (exact[0].key.as_str(), exact[0].name.as_str()),
            ("🍕", ":pizza:")
        );
        assert!(suggestions("zzzzzz", &[], all, 10).is_empty());
        assert!(
            suggestions("pizza", &[], |_| false, 10).is_empty(),
            "only what the client draws"
        );
    }

    #[test]
    fn regional_indicators_use_discord_names_and_unicode_glyphs() {
        let custom = HashMap::new();
        let found: Vec<_> = suggestions("indi", &[], |_| true, usize::MAX)
            .into_iter()
            .filter(|entry| entry.name.starts_with(":regional_indicator_"))
            .collect();
        assert_eq!(found.len(), 26);
        for (index, entry) in found.iter().enumerate() {
            let letter = char::from(b'a' + index as u8);
            let name = format!("regional_indicator_{letter}");
            let glyph = char::from_u32(0x1F1E6 + index as u32).unwrap().to_string();
            assert_eq!(entry.key, glyph);
            assert_eq!(entry.name, format!(":{name}:"));
            assert_eq!(composer_text(&entry.key), glyph);
            assert_eq!(discord_key(&name, &custom), Some((glyph.clone(), true)));
            assert_eq!(discord_name(&glyph).as_deref(), Some(name.as_str()));
            assert_eq!(unicode_glyph(&glyph), Some(glyph.as_str()));
        }
        assert!(suggestions("regional_indicator_z", &[], |_| false, 1).is_empty());
        assert_eq!(discord_key("regional_indicator_aa", &custom), None);
        assert_eq!(regional_indicator("🇫🇷"), None);
    }

    #[test]
    fn names_emoji_as_the_pickers_show_them() {
        assert_eq!(title("👍"), "Thumbs up");
        assert_eq!(title("talk:5"), ":talk:");
        assert_eq!(composer_text("talk:5"), ":talk:");
    }

    #[test]
    fn names_reactions_with_unicode_shortcodes_and_preserves_other_keys() {
        for (key, expected) in [
            ("👍", ":thumbsup:"),
            ("🎉", ":tada:"),
            (":talk:", ":talk:"),
            ("talk:5", "talk:5"),
        ] {
            assert_eq!(shortcode(key), expected);
        }
    }
}
