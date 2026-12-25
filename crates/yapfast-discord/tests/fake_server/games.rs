//! Discord's games: starting, joining and leaving one, and the talk with its
//! page. The page's own end, Discord's SDK in a browser, is in
//! testing/games/.

use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use yapfast_discord::games::{
    Game, NeedsApp, Share, WORDLE,
    bridge::{Application, Bridge, Do, Question},
};

use super::*;

/// One whose app has to be added first.
const COLONIST: &str = "1400000000000000988";

/// The requests about games the fake got, oldest first, as `METHOD path`.
fn asked(server: &str) -> Vec<String> {
    let requests: Vec<Value> =
        serde_json::from_str(&control(server, "GET", "/_control/games", "")).unwrap();
    requests
        .iter()
        .map(|request| {
            format!(
                "{} {}",
                request["method"].as_str().unwrap(),
                request["path"].as_str().unwrap()
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts testing/fake_discord.ts with bun; run scripts/test-fake-discord"]
async fn starts_joins_and_leaves_a_game() {
    let fixture = Fixture::start("starts_a_game").await;
    let (discord, server) = (&fixture.discord, fixture.server);
    let me = fixture.snapshot.user_id.clone().unwrap();
    let (guild, general) = (fixture.guild.as_str(), fixture.general.as_str());

    // Wordle starts with its app's command, which its app answers.
    let wordle = discord
        .play(Some(guild), general, WORDLE, false)
        .await
        .unwrap();
    assert_eq!(wordle.people(), [me.as_str()]);
    assert_eq!(wordle.guild.as_deref(), Some(guild));
    let started = snapshot_where(discord, |snapshot| {
        snapshot.games.in_channel(general).count() == 1
    })
    .await;
    assert_eq!(started.games.in_channel(general).next(), Some(&wordle));
    let mut live = discord.live();
    discord.leave_game(&wordle).await.unwrap();
    let left = live_where(&mut live, |event| match event {
        Live::Game { game, playing } => Some((game, playing)),
        _ => None,
    })
    .await;
    assert!(left.0.id == wordle.id && left.0.players.is_empty() && !left.1);
    snapshot_where(discord, |snapshot| snapshot.games.is_empty()).await;

    // One going on is joined, never started again beside itself, and takes
    // adding no app.
    post_control(
        server,
        &format!("/_control/game?user=bob&channel={general}&app={COLONIST}"),
        "",
    );
    snapshot_where(discord, |snapshot| !snapshot.games.is_empty()).await;
    let colonist = discord
        .play(Some(guild), general, COLONIST, false)
        .await
        .unwrap();
    assert_eq!(colonist.people(), [fixture.bob.as_str(), &me]);
    assert_eq!(
        asked(server),
        [
            format!("GET /applications/{WORDLE}/application-command-index"),
            "POST /interactions".to_owned(),
            format!(
                "POST /applications/{WORDLE}/activities/{}/instances/{}/leave",
                wordle.location, wordle.instance
            ),
            format!("POST /activities/{general}/{COLONIST}"),
        ]
    );

    // A start Discord turns down says why.
    post_control(server, "/_control/game-refuses", "13");
    let refused = discord
        .play(Some(guild), &fixture.lounge, WORDLE, false)
        .await
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "You aren't allowed to start this game here."
    );
    // One Discord dropped says so, rather than something of messages.
    let gone = discord.play(Some(guild), general, "1007373802981822582", false);
    assert_eq!(
        gone.await.unwrap_err().to_string(),
        "Discord doesn't have this game anymore."
    );
}

/// An app that answers for itself has to be added before its game starts,
/// which only the person does; then it starts.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts testing/fake_discord.ts with bun; run scripts/test-fake-discord"]
async fn a_game_starts_once_its_app_is_added() {
    let fixture = Fixture::start("adds_a_game").await;
    let (discord, server) = (&fixture.discord, fixture.server);
    let (guild, general) = (fixture.guild.as_str(), fixture.general.as_str());
    let start = |added| discord.play(Some(guild), general, COLONIST, added);

    let refused = start(false).await.unwrap_err();
    let needs = refused.downcast::<NeedsApp>().unwrap();
    assert_eq!(
        needs.query,
        format!("client_id={COLONIST}&scope=applications.commands&integration_type=1")
    );
    // Said to be added when it isn't, it's refused rather than asked again.
    let refused = start(true).await.unwrap_err();
    assert!(!refused.is::<NeedsApp>(), "{refused}");

    let request = yapfast_discord::oauth::Request::parse(&needs.query).unwrap();
    assert!(request.user_install && !request.guild_install());
    let preview = discord.oauth_preview(&request).await.unwrap();
    assert_eq!(preview.name, "Colonist");
    discord.authorize_oauth(&request, None).await.unwrap();

    let game = start(true).await.unwrap();
    assert_eq!(game.application, COLONIST);
    let index = format!("GET /applications/{COLONIST}/application-command-index");
    assert_eq!(
        asked(server),
        [
            &index,
            &index,
            "POST /interactions",
            "POST /oauth2/authorize",
            &index,
            "POST /interactions"
        ]
    );
}

/// The page's end of the talk: what it sends, and what it's told.
struct Page {
    bridge: Arc<Bridge>,
    told: mpsc::UnboundedReceiver<Do>,
}

impl Page {
    fn open(discord: &Discord, game: &Arc<Game>) -> Self {
        let (tell, told) = mpsc::unbounded_channel();
        let application = Application {
            id: game.application.clone(),
            name: "Wordle".into(),
            user_install: true,
            links: false,
        };
        let bridge = Bridge::new(
            discord.clone(),
            application,
            game.clone(),
            "frame".into(),
            tell,
        );
        Self { bridge, told }
    }

    /// The page says who it is, as its first word.
    async fn greet(&mut self, game: &str) {
        let hello =
            json!([0, {"v": 1, "encoding": "json", "client_id": game, "frame_id": "frame"}]);
        self.bridge.said(hello);
        assert_eq!(self.frame().await["evt"], json!("READY"));
    }

    fn send(&self, cmd: &str, args: Value) {
        self.bridge
            .said(json!([1, {"cmd": cmd, "args": args, "nonce": cmd}]));
    }

    async fn next(&mut self) -> Do {
        timeout(WAIT, self.told.recv())
            .await
            .expect("Kairo said nothing")
            .unwrap()
    }

    /// The next frame the page gets.
    async fn frame(&mut self) -> Value {
        match self.next().await {
            Do::Say(message) => {
                assert_eq!(message[0], 1, "{message}");
                message[1].clone()
            }
            other => panic!("expected a frame, not {other:?}"),
        }
    }

    async fn ask(&mut self, cmd: &str, args: Value) -> Value {
        self.send(cmd, args);
        self.frame().await
    }

    async fn shares(&mut self) -> (u64, Share) {
        match self.next().await {
            Do::Share { id, what } => (id, what),
            other => panic!("expected something to share, not {other:?}"),
        }
    }

    async fn question(&mut self) -> (u64, Question) {
        match self.next().await {
            Do::Ask { id, question } => (id, question),
            other => panic!("expected a question, not {other:?}"),
        }
    }
}

/// What Discord's launcher offers, and what a game's Share, Invite and
/// picture buttons give a chat.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts testing/fake_discord.ts with bun; run scripts/test-fake-discord"]
async fn lists_games_and_sends_what_one_shares() {
    let fixture = Fixture::start("shares_from_a_game").await;
    let (discord, server) = (&fixture.discord, fixture.server);
    let (guild, general) = (fixture.guild.as_str(), fixture.general.as_str());
    let me = fixture.snapshot.user_id.clone().unwrap();

    let games = discord.offered_games().await.unwrap();
    let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
    assert!(names.contains(&"Wordle") && names.contains(&"Watch Together"));
    // Alice is an adult; one Discord is still making lists for nobody.
    assert!(names.contains(&"Grown-Up Casino") && !names.contains(&"Unfinished"));
    // Gartic Phone isn't one of Discord's, and lists all the same.
    let without: Vec<_> = games.iter().filter(|game| game.icon.is_none()).collect();
    assert_eq!((without.len(), &*without[0].name), (1, "Gartic Phone"));
    // Any other Discord has is found by name, and starts like the rest.
    let found = discord.find_games("scribble & skribbl").await.unwrap();
    assert!(found.is_empty(), "the words go whole");
    let found = discord.find_games("SKRIB").await.unwrap();
    let theirs: Vec<_> = found.iter().map(|game| game.name.as_str()).collect();
    assert_eq!(theirs, ["Skribbl", "Skribbl Night"], "games, no bots");
    assert_eq!(found[0].about, "Draw and guess.");
    assert!(!names.contains(&"Skribbl"));
    let skribbl = &found[0].application;
    let game = discord.play(Some(guild), general, skribbl, false).await;
    discord.leave_game(&game.unwrap()).await.unwrap();
    post_control(server, "/_control/game-list-fails", "");
    assert!(discord.offered_games().await.is_err());

    let game = discord
        .play(Some(guild), general, WORDLE, false)
        .await
        .unwrap();
    let mut page = Page::open(discord, &game);
    page.greet(WORDLE).await;

    let mut live = discord.live();
    let mut message = async || {
        live_where(&mut live, |event| match event {
            Live::Created(message) if message.author_id == me => Some(message),
            _ => None,
        })
        .await
    };
    let send = async |what: Share, note: &str| {
        let ready = discord.ready_to_share(general, what).await.unwrap();
        let sent = discord.share(guild, general, &ready, note, false).await;
        sent.unwrap();
    };

    // A link, with the game's words, which don't call everyone.
    page.send(
        "SHARE_LINK",
        json!({"message": "I won, @everyone!", "custom_id": "round 7"}),
    );
    let (id, what) = page.shares().await;
    let link =
        format!("https://discord.com/activities/{WORDLE}?referrer_id={me}&custom_id=round+7");
    let words = "I won, @\u{200b}everyone!";
    assert_eq!(
        what,
        Share::Link {
            message: words.into(),
            link: link.clone(),
        }
    );
    send(what, "Look:").await;
    assert_eq!(message().await.content, format!("Look:\n{words}\n{link}"));
    page.bridge.answered(id, true);
    let answer = page.frame().await;
    assert_eq!(
        answer["data"],
        json!({"success": true, "didCopyLink": false, "didSendMessage": true})
    );

    // An invite that opens the game: the page hears at once.
    page.send("OPEN_INVITE_DIALOG", Value::Null);
    let (_, what) = page.shares().await;
    assert_eq!(page.frame().await["data"], Value::Null);
    send(what, "").await;
    let invited = message().await.content;
    let invites: Value =
        serde_json::from_str(&control(server, "GET", "/_control/invites", "")).unwrap();
    let invite = invites.as_array().unwrap().last().unwrap();
    assert_eq!(
        invited,
        format!("https://discord.gg/{}", invite["code"].as_str().unwrap())
    );
    assert_eq!(invite["target_application"]["id"], json!(WORDLE));

    // A picture she picks goes to Discord, and then to a chat.
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("hello.gif");
    let picture = include_bytes!("../../../../testing/fixtures/gifs/hello.gif");
    std::fs::write(&file, picture).unwrap();
    page.send("INITIATE_IMAGE_UPLOAD", Value::Null);
    assert_eq!(page.next().await, Do::Pick);
    page.bridge.picked(Some(file));
    let uploaded = page.frame().await["data"]["image_url"].clone();
    page.send("OPEN_SHARE_MOMENT_DIALOG", json!({"mediaUrl": uploaded}));
    let (id, what) = page.shares().await;
    assert_eq!(what, Share::Picture(uploaded.as_str().unwrap().into()));
    send(what, "").await;
    let sent = message().await;
    assert_eq!(sent.attachments[0].name, "hello.gif");
    page.bridge.answered(id, false);
    assert_eq!(page.frame().await["data"], Value::Null);

    // Right after no, a page can't ask again; nor ever share what isn't
    // Discord's.
    let again = page.ask("SHARE_LINK", json!({"message": "Please"})).await;
    assert_eq!(again["data"]["code"], json!(5011));
    let outside = json!({"mediaUrl": "https://example.com/a.png"});
    let outside = page.ask("OPEN_SHARE_MOMENT_DIALOG", outside).await;
    assert_eq!(outside["data"]["code"], json!(4000));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts testing/fake_discord.ts with bun; run scripts/test-fake-discord"]
async fn a_games_page_gets_what_the_person_allowed() {
    let fixture = Fixture::start("talks_with_a_game").await;
    let discord = &fixture.discord;
    let me = fixture.snapshot.user_id.clone().unwrap();
    let game = discord
        .play(Some(&fixture.guild), &fixture.lounge, WORDLE, false)
        .await
        .unwrap();
    let mut page = Page::open(discord, &game);

    // Nothing is answered before the page said who it is, and another
    // game's page is turned away.
    page.send("GET_PLATFORM_BEHAVIORS", json!({}));
    let hello = |client: &str| json!([0, {"v": 1, "encoding": "json", "client_id": client, "frame_id": "frame"}]);
    page.bridge.said(hello(COLONIST));
    let Do::Say(closed) = page.next().await else {
        panic!("expected a close");
    };
    assert_eq!((&closed[0], &closed[1]["code"]), (&json!(2), &json!(4007)));
    page.bridge.said(hello(WORDLE));
    let ready = page.frame().await;
    assert_eq!(
        (&ready["cmd"], &ready["evt"]),
        (&json!("DISPATCH"), &json!("READY"))
    );
    assert_eq!(ready["data"]["user"]["id"], json!(me));

    // Before the person allows more, it may know who plays, and nothing
    // that needs a scope.
    let players = page
        .ask("GET_ACTIVITY_INSTANCE_CONNECTED_PARTICIPANTS", Value::Null)
        .await;
    assert_eq!(players["data"]["participants"][0]["id"], json!(me));
    let refused = page
        .ask("GET_CHANNEL", json!({"channel_id": fixture.lounge}))
        .await;
    assert_eq!(
        (&refused["evt"], &refused["data"]["code"]),
        (&json!("ERROR"), &json!(4006))
    );

    // Saying no gives no code. Yes does, and it isn't asked again.
    let wants = json!({
        "client_id": WORDLE, "response_type": "code", "state": "", "prompt": "none",
        "scope": ["identify", "guilds", "rpc.voice.read"],
    });
    page.send("AUTHORIZE", wants.clone());
    let (id, question) = page.question().await;
    assert_eq!(question.title, "Wordle wants to");
    assert_eq!(question.lines.len(), 3);
    page.bridge.answered(id + 1, true);
    page.bridge.answered(id, false);
    assert_eq!(page.frame().await["data"]["code"], json!(5000));
    page.send("AUTHORIZE", wants.clone());
    let (id, _) = page.question().await;
    page.bridge.answered(id, true);
    assert_eq!(page.frame().await["data"], json!({"code": "game-code"}));
    assert_eq!(
        page.ask("AUTHORIZE", wants).await["data"],
        json!({"code": "game-code"})
    );
    // What Kairo can't put in words, or another app's, isn't even asked.
    let odd = page
        .ask(
            "AUTHORIZE",
            json!({"client_id": WORDLE, "scope": "identify bot"}),
        )
        .await;
    assert_eq!(odd["data"]["code"], json!(5000));

    // The token its server got proves it.
    let wrong = page
        .ask("AUTHENTICATE", json!({"access_token": "stolen"}))
        .await;
    assert_eq!(wrong["data"]["code"], json!(4009));
    let known = page
        .ask("AUTHENTICATE", json!({"access_token": "game-token"}))
        .await;
    assert_eq!(known["data"]["user"]["id"], json!(me));
    assert_eq!(known["data"]["scopes"][0], json!("identify"));
    // The account is still signed in: the refusal was the game's.
    assert_eq!(discord.snapshots().borrow().status, Status::Online);

    let channel = page
        .ask("GET_CHANNEL", json!({"channel_id": fixture.lounge}))
        .await;
    assert_eq!(channel["data"]["type"], json!(2));
    assert_eq!(channel["data"]["guild_id"], json!(fixture.guild));
    assert!(
        !channel["data"]["voice_states"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Asked for who plays, it's told now and as that changes.
    page.bridge.said(json!([1, {
        "cmd": "SUBSCRIBE", "args": {}, "nonce": "s",
        "evt": "ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE",
    }]));
    let participants = |frame: &Value| frame["data"]["participants"].as_array().map(Vec::len);
    assert_eq!(
        page.frame().await["data"],
        json!({"evt": "ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE"})
    );
    assert_eq!(participants(&page.frame().await), Some(1));
    let mut live = discord.live();
    post_control(
        fixture.server,
        &format!("/_control/game?user=bob&channel={}", fixture.lounge),
        "",
    );
    let joined = live_where(&mut live, |event| match event {
        Live::Game {
            game,
            playing: true,
        } => Some(game),
        _ => None,
    })
    .await;
    page.bridge.game_changed(joined);
    let told = page.frame().await;
    assert_eq!(participants(&told), Some(2));
    assert_eq!(told["data"]["participants"][1]["username"], json!("bob"));

    // A link opens once the person says so, in their browser. No soon after
    // no isn't asked.
    page.send(
        "OPEN_EXTERNAL_LINK",
        json!({"url": "https://example.com/a?b=c"}),
    );
    let (id, question) = page.question().await;
    assert_eq!(question.lines, ["https://example.com/a?b=c"]);
    page.bridge.answered(id, true);
    assert_eq!(
        page.next().await,
        Do::Open("https://example.com/a?b=c".into())
    );
    assert_eq!(page.frame().await["data"], json!({"opened": true}));
    for link in ["file:///C:/Windows", "javascript:alert(1)", "nonsense"] {
        let answer = page.ask("OPEN_EXTERNAL_LINK", json!({"url": link})).await;
        assert_eq!(answer["data"], json!({"opened": false}), "{link}");
    }
    page.send("OPEN_EXTERNAL_LINK", json!({"url": "https://example.com"}));
    let (id, _) = page.question().await;
    page.bridge.answered(id, false);
    assert_eq!(page.frame().await["data"], json!({"opened": false}));
    let again = page
        .ask("OPEN_EXTERNAL_LINK", json!({"url": "https://example.com"}))
        .await;
    assert_eq!(again["data"], json!({"opened": false}));

    // A page that loads again starts over, with nothing allowed.
    page.bridge.said(hello(WORDLE));
    page.frame().await;
    let channel = page
        .ask("GET_CHANNEL", json!({"channel_id": fixture.lounge}))
        .await;
    assert_eq!(channel["data"]["code"], json!(4006));
}
