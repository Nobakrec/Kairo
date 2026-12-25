//! Starting, joining and leaving Discord's games; see [`crate::games`].

use super::*;
use crate::{
    commands::ENTRY_POINT,
    games::{self, Game},
};

/// How long a game Discord was asked to start may take to begin. Its app
/// answers within 3 seconds or Discord says it failed.
const STARTING: Duration = Duration::from_secs(20);

impl Discord {
    /// Starts `application`'s game in `channel`, or joins the one going on
    /// there, and gives it once Discord says this account plays it. The
    /// person just chose to: it is never sent again.
    ///
    /// Discord's client starts a game with its app's Entry Point command,
    /// which the app may answer with a message of its own, as Wordle's does.
    /// Without one, or where this account may not use commands, the game
    /// starts alone.
    pub async fn play(
        &self,
        guild: Option<&str>,
        channel: &str,
        application: &str,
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
        let command = if going {
            None
        } else {
            self.entry_point(application).await
        };
        // Listening before asking, so an answer that comes first is heard.
        let mut live = self.live.subscribe();
        let mut nonce = None;
        if let Some(command) = command {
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
            match self
                .api
                .interact(&run.command_body(&session, &[]), true)
                .await
            {
                Ok(()) => nonce = Some(run.nonce),
                Err(error) => {
                    tracing::debug!(failure = ?api::request_failure(&error), "could not start a game with its command");
                }
            }
        }
        if nonce.is_none() {
            self.api.join_game(channel, application, &session).await?;
        }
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

    /// The command that starts an application's game, as its index gives it.
    async fn entry_point(&self, application: &str) -> Option<Value> {
        let index = self
            .api
            .command_index(&format!("applications/{application}"))
            .await
            .inspect_err(|error| {
                tracing::debug!(failure = ?api::request_failure(error), "no command to start a game with");
            })
            .ok()??;
        index["application_commands"]
            .as_array()?
            .iter()
            .find(|command| command["type"] == ENTRY_POINT)
            .cloned()
    }
}
