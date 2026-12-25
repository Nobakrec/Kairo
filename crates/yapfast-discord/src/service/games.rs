//! Starting, joining and leaving Discord's games; see [`crate::games`].

use super::*;
use crate::{
    api::RequestFailure,
    commands::{APP_HANDLER, ENTRY_POINT},
    games::{self, Game, Ready, Share},
};

/// The largest picture a game shares or shows, which is Discord's own limit
/// with Nitro Basic.
const PICTURE: usize = 50 << 20;

/// What Discord's 404 for a game means.
const GONE: &str = "Discord doesn't have this game anymore.";

/// How long a game Discord was asked to start may take to begin. Its app
/// answers within 3 seconds or Discord says it failed.
const STARTING: Duration = Duration::from_secs(20);

impl Discord {
    /// Starts `application`'s game in `channel`, or joins the one going on
    /// there, and gives it once Discord says this account plays it. The
    /// person just chose to: it is never sent again. The error is a
    /// [`games::NeedsApp`] when the app has to be added first; `added` says
    /// it just was.
    pub async fn play(
        &self,
        guild: Option<&str>,
        channel: &str,
        application: &str,
        added: bool,
    ) -> Result<Arc<Game>> {
        if !games::snowflake(application) {
            bail!("Discord has no such game.");
        }
        let session = self.session().await?;
        let going = self
            .snapshots
            .borrow()
            .games
            .in_channel(channel)
            .any(|game| game.application == application);
        // Listening before asking, so an answer that comes first is heard.
        let mut live = self.live.subscribe();
        let nonce = if going {
            self.api
                .join_game(guild, channel, application, &session)
                .await
                .map_err(|error| lost(error, "That game is over."))?;
            None
        } else {
            let place = (guild, channel);
            let started = self.start_game(place, application, &session, added);
            Some(started.await?)
        };
        let begun = async {
            loop {
                match live.recv().await {
                    Ok(Live::Game {
                        game,
                        playing: true,
                    }) if game.application == application && game.channel == channel => {
                        return Ok(game);
                    }
                    Ok(Live::InteractionFailure {
                        nonce: failed,
                        reason,
                    }) if nonce.as_ref() == Some(&failed) => {
                        tracing::warn!(reason, "Discord didn't start a game");
                        return Err(anyhow!(games::failure_reason(reason)));
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => {
                        bail!("Lost the connection to Discord.");
                    }
                }
            }
        };
        tokio::time::timeout(STARTING, begun)
            .await
            .unwrap_or_else(|_| Err(anyhow!("The game didn't start. Try again.")))
    }

    /// The games to start, as Discord's launcher offers them.
    pub async fn offered_games(&self) -> Result<Vec<games::Offered>> {
        let shelf = self.api.game_shelf().await?;
        let games = games::shelf(&shelf, self.adult());
        let given = shelf["activities"].as_array().map_or(0, Vec::len);
        tracing::info!(given, listed = games.len(), "Discord's launcher came");
        Ok(games)
    }

    /// The games `query` finds among every one Discord has.
    pub async fn find_games(&self, query: &str) -> Result<Vec<games::Offered>> {
        let found = self.api.find_games(query).await?;
        Ok(games::found(&found, self.adult()))
    }

    /// Whether Discord lets this account see what's for adults.
    fn adult(&self) -> bool {
        let snapshot = self.snapshots.borrow();
        snapshot.account.as_ref().is_some_and(|me| me.nsfw_allowed)
    }

    /// Leaves `game`, which ends once nobody plays it.
    pub async fn leave_game(&self, game: &Game) -> Result<()> {
        let session = self.session().await?;
        self.api.leave_game(game, &session).await
    }

    /// Makes ready what the game played in `channel` shares: its picture
    /// downloaded, or its invite made.
    pub async fn ready_to_share(&self, channel: &str, what: Share) -> Result<Ready> {
        Ok(match what {
            Share::Link { message, link } => Ready::Words(format!("{message}\n{link}")),
            Share::Invite(application) => {
                let code = self.api.create_game_invite(channel, &application).await?;
                Ready::Words(format!("https://discord.gg/{code}"))
            }
            Share::Room(link) => Ready::Words(link),
            Share::Picture(url) => {
                let path = url.split(['?', '#']).next().unwrap_or_default();
                let name = path.rsplit('/').next().filter(|name| name.contains('.'));
                Ready::Picture {
                    name: name.unwrap_or("game.png").to_owned(),
                    data: self.download_now(&url, PICTURE).await?,
                }
            }
        })
    }

    /// Sends what a game shares in `channel`, after the person's own `note`;
    /// `silent` notifies nobody. The gateway shows it.
    pub async fn share(
        &self,
        guild: &str,
        channel: &str,
        what: &Ready,
        note: &str,
        silent: bool,
    ) -> Result<()> {
        let (words, files) = match what {
            Ready::Words(words) => (format!("{note}\n{words}"), vec![]),
            Ready::Picture { name, data } => (note.to_owned(), vec![(name.clone(), data.clone())]),
        };
        let options = crate::api::Sending {
            nonce: &message::nonce(),
            reply: None,
            ping_reply: false,
            silent,
        };
        self.send(guild, channel, words.trim(), options, files)
            .await
            .map(drop)
    }

    /// Uploads the picture at `path` for the game of `application` in
    /// `channel` to show; its address.
    pub(crate) async fn upload_game_picture(
        &self,
        application: &str,
        channel: &str,
        path: &Path,
    ) -> Result<String> {
        let size = tokio::fs::metadata(path).await?.len();
        if size > PICTURE as u64 {
            bail!("That picture is too big.");
        }
        let data = tokio::fs::read(path).await?;
        let kind = match data.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [0xff, 0xd8, 0xff, ..] => "image/jpeg",
            [b'G', b'I', b'F', b'8', ..] => "image/gif",
            _ => bail!("Games take PNG, JPEG and GIF pictures."),
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file = (&*name, kind, &*data);
        self.api
            .upload_game_picture(application, channel, file)
            .await
    }

    /// See [`Api::game_ticket`].
    pub async fn game_ticket(&self, application: &str, channel: &str) -> Result<String> {
        self.api.game_ticket(application, channel).await
    }

    /// A game's application, for its name and what it takes to authorize it.
    pub async fn game_application(&self, application: &str) -> Result<Value> {
        self.api.rpc_application(application).await
    }

    /// Learns the names of a game's players nobody has told yet, waiting a
    /// little for them: a server lists a game going on without its members.
    pub(crate) async fn learn_players(&self, game: &Game) {
        let Some(guild) = &game.guild else {
            return;
        };
        let unknown: Vec<_> = {
            let names = self.read_names();
            game.people()
                .into_iter()
                .filter(|user| !names.knows_member(guild, user))
                .map(|user| json!({"id": user}))
                .collect()
        };
        if !unknown.is_empty() {
            self.people(guild, &unknown).await;
        }
    }

    /// See [`Api::entitlements`].
    pub(crate) async fn entitlements(&self, application: &str) -> Result<Value> {
        self.api.entitlements(application).await
    }

    /// See [`Api::token_owner`].
    pub(crate) async fn token_owner(&self, token: &str) -> Result<Value> {
        self.api.token_owner(token).await
    }

    /// Starts a game in a server's channel or a DM with its app's Entry
    /// Point command, as Discord's client does, and gives the nonce its
    /// answer will name.
    async fn start_game(
        &self,
        (guild, channel): (Option<&str>, &str),
        application: &str,
        session: &str,
        added: bool,
    ) -> Result<String> {
        let here = async || {
            added
                || self
                    .command_index(guild, channel)
                    .await
                    .is_ok_and(|index| index.app(application).is_some())
        };
        let refused = match self.entry_point(application).await {
            Ok(command) => {
                // An app answers only for accounts and servers that added
                // it; Discord answers itself for its own apps and any that
                // leaves it to.
                let answers = command["handler"] == APP_HANDLER && !games::own(application);
                if answers && !here().await {
                    return Err(self.needs_app(application, guild).await);
                }
                let run = interactions::CommandUse {
                    nonce: message::nonce(),
                    guild: guild.map(str::to_owned),
                    channel: channel.to_owned(),
                    application: application.to_owned(),
                    command: Arc::new(command),
                    options: json!([]),
                    target: None,
                    files: Vec::new(),
                };
                let body = run.command_body(session, &[]);
                match self.api.interact(&body, true).await {
                    Ok(()) => return Ok(run.nonce),
                    Err(error) => error,
                }
            }
            Err(error) => error,
        };
        let failure = api::request_failure(&refused);
        tracing::warn!(?failure, added, "Discord refused to start a game");
        // Adding the app may change what Discord refuses, nothing else.
        let refuses = matches!(
            failure,
            RequestFailure::Discord(_) | RequestFailure::Http(400..=404)
        );
        if refuses && !here().await {
            return Err(self.needs_app(application, guild).await);
        }
        Err(lost(refused, GONE))
    }

    /// What adds a game's app, as an error to say so with.
    async fn needs_app(&self, application: &str, guild: Option<&str>) -> anyhow::Error {
        match self.api.rpc_application(application).await {
            Ok(value) => games::NeedsApp::of(application, &value, guild).into(),
            Err(error) => lost(error, GONE),
        }
    }

    /// The command that starts an application's game, as the application's
    /// own index gives it.
    async fn entry_point(&self, application: &str) -> Result<Value> {
        let path = format!("applications/{application}");
        let index = commands::built(|| self.api.command_index(&path)).await?;
        index["application_commands"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|command| command["type"] == ENTRY_POINT)
            .cloned()
            .context("This app has no game to start.")
    }
}

/// `error`, or `why` in place of what Discord's 404 says of messages and
/// applications.
fn lost(error: anyhow::Error, why: &'static str) -> anyhow::Error {
    match api::request_failure(&error) {
        RequestFailure::Discord(0 | api::UNKNOWN_APPLICATION) | RequestFailure::Http(404) => {
            error.context(why)
        }
        _ => error,
    }
}
