//! Kairo's Activities, from the dock's game button. Kairo has no browser
//! inside to run Discord's Activities in, so it offers what works without
//! one: games whose own websites host a room for a link (Gartic Phone),
//! played in the browser while the call stays in Kairo; and the call
//! opened in Discord, for an Activity that's only there.

use iced::{Element, widget::column};

use super::popup_row;
use crate::{app::Message, call::Event, controls::Check, pictures::Icon};

/// The menu's width, a device menu's.
pub const WIDTH: f32 = super::DEVICE_WIDTH;

/// Games with a website of their own that hosts a room for a link to
/// share: their names and the page that starts one.
pub const IN_BROWSER: &[(&str, &str)] = &[("Gartic Phone", "https://garticphone.com/")];

/// The menu: each game in the browser, then the call in Discord.
pub fn menu<'a>(ctx: crate::ctx::Ctx<'a>) -> Element<'a, Message> {
    let mut rows = column![].padding(6).spacing(2);
    for &(name, page) in IN_BROWSER {
        rows = rows.push(popup_row(
            ctx,
            name,
            Some("Host a room in your browser and share its link. The call stays here.".into()),
            Some(Icon::Gamepad),
            Check::None,
            Some(Message::Call(Event::PlayInBrowser(page))),
        ));
    }
    let in_discord = ctx
        .state
        .voice
        .room
        .as_deref()
        .and_then(discord_page)
        .is_some();
    rows = rows.push(popup_row(
        ctx,
        "Open this call in Discord",
        Some(
            "For Discord's own Activities. Kairo leaves the call so you can join it there.".into(),
        ),
        Some(Icon::Discord),
        Check::None,
        in_discord.then_some(Message::Call(Event::PlayInDiscord)),
    ));
    rows.into()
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
