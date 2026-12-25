//! Play a Game, and what a game shares.

use iced::keyboard::{self, key};
use yapfast_core::{
    chat::Event as Told,
    games::{Offered, Share},
};

use super::*;
use crate::{game_picker, games::Event};

const ROOM: &str = "discord:10:11";

fn escape(app: &mut App) {
    let key = keyboard::Key::Named(key::Named::Escape);
    let _ = app.update(Message::Key(key, keyboard::Modifiers::default()));
}

fn offered(id: &str, name: &str, about: &str) -> Offered {
    Offered {
        application: id.into(),
        name: name.into(),
        about: about.into(),
        icon: None,
    }
}

#[test]
fn play_a_game_finds_one_and_lists_it_first_the_next_time() {
    let (mut app, _folder) = preview();
    let games = vec![
        offered("3", "Chess", "Take a king."),
        offered("4", "Putt Party", "Golf in a park."),
    ];
    app.client.app.apply(Told::GamesOffered(Ok(games)));
    let open = |app: &mut App| {
        let _ = app.update(Message::Games(Event::Pick(ROOM.into())));
    };
    open(&mut app);
    assert!(shows(&app, "Play a Game") && shows(&app, "Everyone in the chat can join."));
    assert!(shows(&app, "Chess") && shows(&app, "Take a king."));
    // Letters go to the search, and Enter plays the first it finds.
    interact(&mut app, |ui| {
        ui.click(Id::new(game_picker::SEARCH)).expect("the search");
        ui.typewrite("park");
    });
    assert!(shows(&app, "Putt Party") && !shows(&app, "Chess"));
    interact(&mut app, |ui| {
        ui.click(Id::new(game_picker::SEARCH)).expect("the search");
        ui.tap_key(keyboard::Key::Named(key::Named::Enter));
    });
    assert!(!shows(&app, "Play a Game"), "playing one closes it");
    let playing = app.client.state().game.as_ref().expect("starting");
    assert_eq!((&*playing.name, &*playing.room), ("Putt Party", ROOM));
    assert_eq!(app.layout.recent_games[0].name, "Putt Party");

    open(&mut app);
    let recent = &app.layout.recent_games;
    assert_eq!(
        app.client.state().listed_games(recent)[0].name,
        "Putt Party"
    );
    escape(&mut app);
    assert!(!shows(&app, "Play a Game"), "Escape closes it");
}

#[test]
fn a_games_picture_shares_through_the_forward_dialog() {
    let (mut app, _folder) = preview();
    app.client.app.apply(Told::GameOpened {
        room: ROOM.into(),
        application: "3".into(),
        name: "Chess".into(),
    });
    let what = Share::Picture("https://cdn.discordapp.com/a.png".into());
    app.client.app.apply(Told::GameShares { id: 1, what });
    let _ = app.sync();
    assert!(shows(&app, "Share from Chess") && shows(&app, "A picture from Chess"));
    assert!(!shows(&app, "Forward To"));
    escape(&mut app);
    assert!(app.client.state().forwarding.is_none());
}
