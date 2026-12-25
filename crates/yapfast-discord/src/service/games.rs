//! Starting, joining and leaving Discord's games; see [`crate::games`].

use super::*;
use crate::{
    api::RequestFailure,
    commands::{APP_HANDLER, ENTRY_POINT},
    games::{self, Game},
};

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

    /// Leaves `game`, which ends once nobody plays it.
    pub async fn leave_game(&self, game: &Game) -> Result<()> {
        let session = self.session().await?;
        self.api.leave_game(game, &session).await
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
                // it; Discord answers itself for its own Wordle and any app
                // that leaves it to.
                let answers = command["handler"] == APP_HANDLER && application != games::WORDLE;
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
        Err(lost(refused, "Discord couldn't find this game."))
    }

    /// What adds a game's app, as an error to say so with.
    async fn needs_app(&self, application: &str, guild: Option<&str>) -> anyhow::Error {
        match self.api.rpc_application(application).await {
            Ok(value) => games::NeedsApp::of(application, &value, guild).into(),
            Err(error) => lost(error, "Discord has no such game."),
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

/// `error`, or `why` in place of what Discord's 404 says of messages.
fn lost(error: anyhow::Error, why: &'static str) -> anyhow::Error {
    match api::request_failure(&error) {
        RequestFailure::Discord(0) | RequestFailure::Http(404) => error.context(why),
        _ => error,
    }
}
