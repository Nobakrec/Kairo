//! Play a Game, and what a game played here shares.

use yapfast_discord::games::{GARTIC_PHONE, Offered, Share, WORDLE};

use super::*;

const GENERAL: &str = "discord:10:11";

fn offered(id: &str, name: &str, about: &str) -> Offered {
    Offered {
        application: id.into(),
        name: name.into(),
        about: about.into(),
        icon: None,
    }
}

fn listed(app: &Application, recent: &[Offered]) -> Vec<String> {
    let games = app.state.listed_games(recent);
    games.iter().map(|game| game.name.clone()).collect()
}

/// What the backend was told, which is all these effects are.
fn told(effects: Vec<Effect>) -> Vec<DiscordCommand> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Backend(Command::Discord(command)) => Some(command),
            _ => None,
        })
        .collect()
}

/// `app` with Wordle's window open in #general.
fn playing() -> Application {
    let mut app = discord_server();
    app.apply(Event::GameOpened {
        room: GENERAL.into(),
        application: WORDLE.into(),
        name: "Wordle".into(),
    });
    app
}

#[test]
fn play_a_game_lists_what_discord_offers_and_finds_it() {
    let mut app = discord_server();
    let asks = |app: &mut Application| {
        let told = told(app.dispatch(Action::PickGame(GENERAL.into())));
        matches!(told.as_slice(), [DiscordCommand::OfferGames])
    };
    // Those Kairo always has list at once, and Discord is asked once.
    assert!(asks(&mut app));
    assert!(app.state.dialog_open());
    assert_eq!(listed(&app, &[]), ["Wordle", "Gartic Phone"]);
    assert!(!asks(&mut app));
    // No answer is asked for again.
    app.apply(Event::GamesOffered(Err("Can't reach Discord.".into())));
    assert_eq!(listed(&app, &[]), ["Wordle", "Gartic Phone"]);
    assert!(app.state.offered_games.error.is_some());
    assert!(asks(&mut app));
    app.apply(Event::GamesOffered(Ok(vec![
        offered("3", "Chess In The Park", "Take a king."),
        offered("4", "Putt Party", "Golf in a park."),
        offered("5", "Land-io", ""),
        offered(WORDLE, "Wordle", "Guess a word."),
        offered(GARTIC_PHONE, "Gartic Phone", ""),
    ])));
    assert!(!asks(&mut app), "a list is good for hours");
    // Those played lately first, one the launcher doesn't have as well, then
    // the two Kairo always has.
    let recent = [offered("8", "Skribbl", ""), offered("4", "Putt", "")];
    let first = ["Skribbl", "Putt Party", "Wordle", "Gartic Phone"];
    let rest = ["Chess In The Park", "Land-io"];
    assert_eq!(listed(&app, &recent), [&first[..], &rest].concat());
    let mut search = |query: &str| {
        app.dispatch(Action::SearchGames(query.into()));
        listed(&app, &recent)
    };
    assert_eq!(search(" LAND"), ["Land-io"]);
    // By name first, then by what a game says of itself.
    assert_eq!(search("park"), ["Chess In The Park", "Putt Party"]);
    assert_eq!(search("skrib"), ["Skribbl"]);
    assert!(search("fortnite").is_empty());

    // Once she stops typing, more are looked for among all of Discord's.
    let looks = told(app.dispatch(Action::MoreGames));
    assert!(matches!(
        looks.as_slice(),
        [DiscordCommand::MoreGames(query)] if query == "fortnite"
    ));
    let found = |query: &str, games: &[Offered]| Event::MoreGames {
        query: query.into(),
        games: games.to_vec(),
    };
    app.apply(found("fort", &[offered("6", "Forts", "")]));
    assert!(
        listed(&app, &[]).is_empty(),
        "an answer to what she typed before"
    );
    app.apply(found("fortnite", &[offered("7", "Fort Night", "")]));
    assert_eq!(listed(&app, &[]), ["Fort Night"]);
    assert!(app.dispatch(Action::MoreGames).is_empty(), "found already");
    app.dispatch(Action::SearchGames("f".into()));
    assert!(
        app.dispatch(Action::MoreGames).is_empty(),
        "too short to tell"
    );
    app.dispatch(Action::SearchGames("park".into()));
    let again = [
        offered("3", "Chess In The Park", ""),
        offered("9", "chess in the park", "Somebody else's, by its name."),
        offered("6", "Benches", "In a park."),
        offered("7", "Parkour", ""),
    ];
    app.apply(found("park", &again));
    assert_eq!(
        listed(&app, &[]),
        ["Chess In The Park", "Putt Party", "Parkour", "Benches"]
    );

    // Playing one closes it, and one only found keeps its name.
    let effects = app.dispatch(Action::PlayGame {
        room: GENERAL.into(),
        application: "7".into(),
    });
    assert!(matches!(
        told(effects).as_slice(),
        [DiscordCommand::PlayGame { application, .. }] if application == "7"
    ));
    assert!(app.state.pick_game.is_none() && !app.state.dialog_open());
    assert_eq!(app.state.game.as_ref().unwrap().name, "Parkour");
}

/// Gartic Phone isn't Discord's any more: it opens on its own website, and
/// the link to a room there goes to the chat.
#[test]
fn a_game_on_its_own_website_goes_by_links() {
    let link = "https://garticphone.com/en/?c=00e2e5654c";
    let mut app = discord_server();
    let starts = |effects: Vec<Effect>| match told(effects).as_slice() {
        [
            DiscordCommand::PlayGame {
                application, link, ..
            },
        ] if application == GARTIC_PHONE => Some(link.clone()),
        _ => None,
    };
    let play = || Action::PlayGame {
        room: GENERAL.into(),
        application: GARTIC_PHONE.into(),
    };
    assert_eq!(starts(app.dispatch(play())), Some(None));
    assert_eq!(app.state.game.as_ref().unwrap().name, "Gartic Phone");
    let opened = || Event::GameOpened {
        room: GENERAL.into(),
        application: GARTIC_PHONE.into(),
        name: "Gartic Phone".into(),
    };
    app.apply(opened());

    // The link she copies there is hers to send, to this chat first.
    let what = Share::Room(link.into());
    app.apply(Event::GameShares { id: 1, what });
    let forwarding = app.state.forwarding.clone().unwrap();
    assert_eq!(forwarding.chosen, [GENERAL]);
    assert_eq!(forwarding.quote, "An invite to play Gartic Phone");
    assert!(matches!(
        told(app.dispatch(Action::Forward(String::new()))).as_slice(),
        [DiscordCommand::ShareGame { what, .. }] if **what == Share::Room(link.into())
    ));

    // Someone else's opens in the game's window, even when it's open on
    // another room.
    let join = |link: &str| Action::JoinGameRoom {
        room: GENERAL.into(),
        link: link.into(),
    };
    assert_eq!(starts(app.dispatch(join(link))), Some(Some(link.into())));
    assert!(!app.state.game.as_ref().unwrap().open);
    app.apply(opened());
    assert!(matches!(
        told(app.dispatch(play())).as_slice(),
        [DiscordCommand::FocusGame]
    ));
    assert!(
        app.dispatch(join("https://garticphone.com/en/privacy"))
            .is_empty()
    );
}

#[test]
fn what_a_game_shares_goes_where_she_picks_and_the_game_hears() {
    let link = || Share::Link {
        message: "I won!".into(),
        link: "https://discord.com/activities/1".into(),
    };
    let shares = |app: &mut Application, id, what| app.apply(Event::GameShares { id, what });
    let mut app = playing();
    let effects = shares(&mut app, 7, link());
    assert!(effects.iter().any(|it| matches!(it, Effect::ShowWindow)));
    // The chat it's played in is chosen, and more can be.
    let forwarding = app.state.forwarding.clone().unwrap();
    assert_eq!(forwarding.chosen, [GENERAL]);
    assert_eq!(forwarding.quote, "I won!");
    app.dispatch(Action::ChooseForward("discord:10:13".into()));
    let open = app.state.selected.clone();
    let sent = told(app.dispatch(Action::Forward("@silent look ".into())));
    let [
        DiscordCommand::ShareGame {
            request,
            game,
            what,
            rooms,
            note,
            silent: true,
        },
    ] = sent.as_slice()
    else {
        panic!("it's sent once, to both");
    };
    assert_eq!((game.as_str(), note.as_str()), (GENERAL, "look"));
    assert_eq!(**what, link());
    assert_eq!(rooms, &[GENERAL, "discord:10:13"]);
    assert_eq!(app.state.selected, open, "no chat opens: she's in the game");

    // One failing opens the dialog again for it, and the game waits.
    let request = *request;
    let forwarded = |app: &mut Application, room: &str, result| {
        told(app.apply(Event::Forwarded {
            request,
            room: room.into(),
            result,
        }))
    };
    assert!(forwarded(&mut app, GENERAL, Ok(())).is_empty());
    let failed = Err(ForwardFailure::Forward("Slowmode is on.".into()));
    assert!(forwarded(&mut app, "discord:10:13", failed).is_empty());
    let again = app.state.forwarding.clone().unwrap();
    assert_eq!(again.chosen, ["discord:10:13"]);
    assert!(again.error.unwrap().contains("Slowmode is on."));
    // Giving up there still sent it to the first.
    let closed = told(app.dispatch(Action::CloseForward));
    assert!(matches!(
        closed.as_slice(),
        [DiscordCommand::GameShared { id: 7, sent: true }]
    ));

    // An invite is for others than those already there; closing sends
    // nothing, and another one takes an open one's place.
    shares(&mut app, 8, Share::Invite(WORDLE.into()));
    assert!(app.state.forwarding.as_ref().unwrap().chosen.is_empty());
    let replaced = told(shares(&mut app, 9, link()));
    assert!(matches!(
        replaced.first(),
        Some(DiscordCommand::GameShared { id: 8, sent: false })
    ));
    let closed = told(app.dispatch(Action::CloseForward));
    assert!(matches!(
        closed.as_slice(),
        [DiscordCommand::GameShared { id: 9, sent: false }]
    ));

    // Nothing opens for a game that's over.
    app.apply(Event::GameClosed(None));
    assert!(shares(&mut app, 10, link()).is_empty());
    assert!(app.state.forwarding.is_none());
}
