//! Kairo's Activities, from the dock's game button: the games going on in the
//! call, to join, the two to start in it that come first, and the rest of
//! them (`crate::game_picker`), each played in a window of its own
//! (`crate::games`); where this computer can't show one, games whose own
//! websites host a room for a link (Gartic Phone), played in the browser
//! while the call stays in Kairo; and the call opened in Discord, for an
//! Activity Kairo doesn't offer.

use std::borrow::Cow;

use iced::{Element, widget::column};

use super::popup_row;
use crate::{app::Message, call::Event, controls::Check, games, pictures::Icon};

/// The menu's width, a device menu's.
pub const WIDTH: f32 = super::DEVICE_WIDTH;

/// How many games to start the menu has of its own.
const FIRST: usize = 2;

/// Games with a website of their own that hosts a room for a link to
/// share: their names and the page that starts one.
pub const IN_BROWSER: &[(&str, &str)] = &[("Gartic Phone", "https://garticphone.com/")];

/// The menu: the games going on, those to start, then the call in Discord.
pub fn menu<'a>(ctx: crate::ctx::Ctx<'a>) -> Element<'a, Message> {
    let row = |label: Cow<'a, str>, words: Cow<'a, str>, icon, press| {
        popup_row(ctx, label, Some(words), Some(icon), Check::None, press)
    };
    let room = ctx.state.voice.room.as_deref();
    let mut rows = Vec::new();
    if let Some(room) = room.filter(|_| yapfast_core::games::available()) {
        let hidden = ctx.privacy.covers(crate::privacy::Detail::DisplayNames);
        let play = |application: &str| {
            Some(Message::Games(games::Event::Play {
                room: room.to_owned(),
                application: application.to_owned(),
            }))
        };
        let going = ctx.state.games_here(room);
        rows.extend(going.iter().map(|game| {
            let who = games::who(game, hidden).unwrap_or_default();
            let (label, press) = if game.mine.is_some() {
                let show = Message::Games(games::Event::Show);
                (game.name.clone(), Some(show))
            } else {
                (format!("Join {}", game.name), play(&game.application))
            };
            row(label.into(), who.into(), Icon::Gamepad, press)
        }));
        rows.extend(
            ctx.state
                .listed_games(&ctx.layout.recent_games)
                .into_iter()
                .take(FIRST)
                .filter(|game| !going.iter().any(|on| on.application == game.application))
                .map(|game| {
                    let words = match yapfast_core::games::site(&game.application) {
                        Some(_) => "Friends join with a link",
                        None => "Everyone in the call can join",
                    };
                    let press = play(&game.application);
                    row(
                        game.name.as_str().into(),
                        words.into(),
                        Icon::Gamepad,
                        press,
                    )
                }),
        );
        rows.push(row(
            "More Games".into(),
            "All the ones Discord has".into(),
            Icon::Gamepad,
            Some(Message::Games(games::Event::Pick(room.to_owned()))),
        ));
    } else {
        rows.extend(IN_BROWSER.iter().map(|&(name, page)| {
            let press = Message::Call(Event::PlayInBrowser(page));
            let words = "Host a room in your browser";
            row(name.into(), words.into(), Icon::Gamepad, Some(press))
        }));
    }
    rows.push(row(
        "Open this call in Discord".into(),
        "Kairo leaves it so you can join there".into(),
        Icon::Discord,
        room.and_then(discord_page)
            .map(|_| Message::Call(Event::PlayInDiscord)),
    ));
    column(rows).padding(6).spacing(2).into()
}

/// The call's channel on Discord's website, which joins it in the browser
/// or hands it to Discord's app. Not `discord://`, which Kairo may answer
/// itself. None for a call that isn't Discord's.
pub fn discord_page(room: &str) -> Option<String> {
    let (guild, channel) = yapfast_core::discord::parse_room(room)?;
    Some(format!("https://discord.com/channels/{guild}/{channel}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calls_page_is_its_channel_on_discords_website() {
        assert_eq!(
            discord_page("discord:10:11").as_deref(),
            Some("https://discord.com/channels/10/11")
        );
        assert_eq!(
            discord_page("discord:@me:12").as_deref(),
            Some("https://discord.com/channels/@me/12")
        );
        assert_eq!(discord_page("!room:example.org"), None);
    }
}
