//! The widgets on someone's profile board, as `widgets` in their profile
//! gives them: `{id, data: {type, ...}}`, the game lists' `data` holding
//! `games: [{game_id, comment, tags}]`.

use serde_json::Value;

use crate::ready;

/// What Discord's client calls a game it has no name for.
const UNKNOWN_GAME: &str = "Unknown game";
/// How many games Discord's client asks after at once.
pub const GAMES_AT_ONCE: usize = 20;

/// A widget on a board.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Widget {
    /// Its heading, as Discord's client gives its type.
    pub title: String,
    /// The application it shows, whose name is its heading.
    pub application: Option<String>,
    /// The games it lists, for a game list.
    pub games: Vec<WidgetGame>,
    /// It's a game list, rather than something else shown only in Discord.
    pub lists_games: bool,
}

/// A game on a widget.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WidgetGame {
    pub id: String,
    /// What they said about it, on a Favorite Game.
    pub comment: Option<String>,
    /// Its name, once [`name_games`] has it.
    pub name: String,
    /// The address of its picture, once [`name_games`] has it.
    pub icon: Option<String>,
    /// How they play it, as a Favorite Game and Games in Rotation show it
    /// under its name: Discord's words, such as `intermediate`,
    /// `obsessed` and `looking_for_tips`.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// A game as `GET /games` describes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub name: String,
    /// The address of its cover, else of its icon.
    pub icon: Option<String>,
}

/// The widgets in a profile. Those of a type Discord's client doesn't know
/// are left out, as it leaves them out; a game listed twice shows once.
pub fn parse(value: &Value) -> Vec<Widget> {
    value["widgets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(widget)
        .collect()
}

fn widget(value: &Value) -> Option<Widget> {
    let data = &value["data"];
    let (title, lists_games) = match data["type"].as_str()? {
        "favorite_games" => ("Favorite Game", true),
        "current_games" => ("Games in Rotation", true),
        "want_to_play_games" => ("Want to Play", true),
        "played_games" => ("Games I Like", true),
        "application" => ("Application", false),
        "personal" => ("Personal", false),
        "clips_gallery" => ("Clips Gallery", false),
        _ => return None,
    };
    let mut seen = std::collections::HashSet::new();
    let games = data["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|game| {
            let id = game["game_id"].as_str()?;
            seen.insert(id).then(|| WidgetGame {
                id: id.to_owned(),
                comment: game["comment"]
                    .as_str()
                    .filter(|comment| !comment.trim().is_empty())
                    .map(str::to_owned),
                name: UNKNOWN_GAME.to_owned(),
                icon: None,
                tags: game["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            })
        })
        .collect();
    Some(Widget {
        title: title.to_owned(),
        application: data["application_id"].as_str().map(str::to_owned),
        games,
        lists_games,
    })
}

/// The games in an answer from `GET /games?game_ids=...`.
pub fn parse_games(value: &Value) -> Vec<Game> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|game| {
            let id = game["id"].as_str()?;
            let media = &game["media"];
            Some(Game {
                id: id.to_owned(),
                name: game["name"].as_str().unwrap_or(UNKNOWN_GAME).to_owned(),
                icon: game_picture(id, &media["cover"])
                    .or_else(|| game_picture(id, &media["icon"])),
            })
        })
        .collect()
}

/// A game's picture, which Discord's client reads as `{type, value}`: the
/// hash of one on its CDN, or an address.
fn game_picture(id: &str, media: &Value) -> Option<String> {
    let value = media["value"].as_str().filter(|value| !value.is_empty())?;
    match media["type"].as_str()? {
        "hash" => Some(ready::application_icon(id, value)),
        "url" => Some(value.to_owned()),
        _ => None,
    }
}

/// Gives the widgets' games the names and pictures in `games`; one that isn't
/// there stays an unknown game, as in Discord's client.
pub fn name_games(widgets: &mut [Widget], games: &[Game]) {
    for game in widgets.iter_mut().flat_map(|widget| &mut widget.games) {
        if let Some(known) = games.iter().find(|known| known.id == game.id) {
            game.name.clone_from(&known.name);
            game.icon.clone_from(&known.icon);
        }
    }
}

/// Heads application widgets with the names in an answer from `GET
/// /applications/public`.
pub fn name_applications(widgets: &mut [Widget], applications: &Value) {
    for widget in widgets {
        let Some(id) = widget.application.as_deref() else {
            continue;
        };
        let name = applications
            .as_array()
            .into_iter()
            .flatten()
            .find(|application| application["id"].as_str() == Some(id))
            .and_then(|application| application["name"].as_str());
        if let Some(name) = name {
            widget.title = name.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn game_lists_are_read_as_the_client_reads_them() {
        let profile = json!({"widgets": [
            {"id": "w1", "data": {"type": "favorite_games", "games": [
                {"game_id": "10", "comment": "The best", "tags": ["expert", "open_to_teach"]},
            ]}},
            {"id": "w2", "data": {"type": "current_games", "games": [
                {"game_id": "11", "comment": ""},
                {"game_id": "12"},
                {"game_id": "11"},
            ]}},
            {"id": "w3", "data": {"type": "want_to_play_games", "games": []}},
            {"id": "w4", "data": {"type": "played_games", "games": [{"game_id": "13"}]}},
        ]});
        let widgets = parse(&profile);
        let titles: Vec<_> = widgets.iter().map(|widget| widget.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Favorite Game",
                "Games in Rotation",
                "Want to Play",
                "Games I Like"
            ]
        );
        assert!(widgets.iter().all(|widget| widget.lists_games));
        assert_eq!(widgets[0].games[0].id, "10");
        assert_eq!(widgets[0].games[0].comment.as_deref(), Some("The best"));
        assert_eq!(widgets[0].games[0].tags, ["expert", "open_to_teach"]);
        let rotation: Vec<_> = widgets[1].games.iter().map(|game| &game.id).collect();
        assert_eq!(rotation, ["11", "12"], "a game listed twice shows once");
        assert_eq!(widgets[1].games[0].comment, None);
        assert_eq!(widgets[0].games[0].name, "Unknown game");
    }

    #[test]
    fn other_widgets_keep_their_heading_and_unknown_ones_go() {
        let profile = json!({"widgets": [
            {"id": "a", "data": {"type": "application", "application_id": "20"}},
            {"id": "b", "data": {"type": "personal", "header": "Hi", "sections": []}},
            {"id": "c", "data": {"type": "clips_gallery", "clips": []}},
            {"id": "d", "data": {"type": "something_new"}},
            {"id": "e"},
        ]});
        let mut widgets = parse(&profile);
        let titles: Vec<_> = widgets.iter().map(|widget| widget.title.as_str()).collect();
        assert_eq!(titles, ["Application", "Personal", "Clips Gallery"]);
        assert!(widgets.iter().all(|widget| !widget.lists_games));
        name_applications(
            &mut widgets,
            &json!([{"id": "20", "name": "A Bot", "icon": "h"}]),
        );
        assert_eq!(widgets[0].title, "A Bot");
        assert_eq!(widgets[0].application.as_deref(), Some("20"));
        assert_eq!(parse(&json!({})), []);
        assert_eq!(parse(&json!({"widgets": null})), []);
    }

    #[test]
    fn games_get_their_names_and_pictures() {
        let games = parse_games(&json!([
            {"id": "10", "name": "Icon Game", "media": {
                "icon": {"type": "hash", "value": "ic"},
                "cover": {"type": "hash", "value": "co"},
            }},
            {"id": "11", "name": "Cover Game", "media": {
                "icon": {"type": "hash", "value": ""},
                "cover": {"type": "url", "value": "https://cdn.discordapp.com/x.png"},
            }},
            {"id": "12", "name": "Bare Game"},
            {"id": "13", "name": "Icon Only", "media": {
                "icon": {"type": "hash", "value": "ic"},
            }},
            {"name": "No id"},
        ]));
        assert_eq!(games.len(), 4);
        assert!(
            games[0]
                .icon
                .as_deref()
                .unwrap()
                .contains("/app-icons/10/co.png")
        );
        assert_eq!(
            games[1].icon.as_deref(),
            Some("https://cdn.discordapp.com/x.png")
        );
        assert_eq!(games[2].icon, None);
        assert!(
            games[3]
                .icon
                .as_deref()
                .unwrap()
                .contains("/app-icons/13/ic.png")
        );

        let mut widgets = parse(&json!({"widgets": [
            {"data": {"type": "played_games", "games": [{"game_id": "12"}, {"game_id": "99"}]}},
        ]}));
        name_games(&mut widgets, &games);
        assert_eq!(widgets[0].games[0].name, "Bare Game");
        assert_eq!(widgets[0].games[1].name, "Unknown game");
    }
}

/// Discord's type for a game list by the heading Discord's client gives it.
pub fn kind_of(title: &str) -> Option<&'static str> {
    Some(match title {
        "Favorite Game" => "favorite_games",
        "Games in Rotation" => "current_games",
        "Want to Play" => "want_to_play_games",
        "Games I Like" => "played_games",
        _ => return None,
    })
}

/// The most games a list of this type holds, as Discord allows.
pub fn most_of(kind: &str) -> usize {
    match kind {
        "favorite_games" => 1,
        "current_games" => 5,
        _ => 20,
    }
}

/// A game list as it's to be saved: its type and its games in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub kind: String,
    pub games: Vec<WidgetGame>,
}

/// The board to send to `PUT /users/@me/widgets`: the widgets the profile
/// has now (`current`, the profile's answer) in their order, each game list
/// among `lists` with its new games and those not among them gone, then the
/// lists that are new. What isn't a game list stays as it came, as Discord
/// replaces the whole board.
pub fn board_body(current: &Value, lists: &[List]) -> Value {
    let mut widgets: Vec<Value> = Vec::new();
    let mut placed = std::collections::HashSet::new();
    for widget in current["widgets"].as_array().into_iter().flatten() {
        let kind = widget["data"]["type"].as_str().unwrap_or_default();
        let is_list = matches!(
            kind,
            "favorite_games" | "current_games" | "want_to_play_games" | "played_games"
        );
        if !is_list {
            widgets.push(widget.clone());
            continue;
        }
        let Some(list) = lists.iter().find(|list| list.kind == kind) else {
            continue;
        };
        if placed.insert(kind) {
            let mut widget = widget.clone();
            widget["data"]["games"] = games_body(list);
            if let Some(map) = widget.as_object_mut() {
                map.remove("updated_at");
            }
            widgets.push(widget);
        }
    }
    for list in lists {
        if !placed.contains(list.kind.as_str()) {
            widgets.push(serde_json::json!({
                "data": {"type": list.kind, "games": games_body(list)},
            }));
        }
    }
    serde_json::json!({ "widgets": widgets })
}

fn games_body(list: &List) -> Value {
    list.games
        .iter()
        .take(most_of(&list.kind))
        .map(|game| {
            let mut entry = serde_json::json!({ "game_id": game.id });
            if let Some(comment) = game.comment.as_deref().filter(|c| !c.trim().is_empty()) {
                entry["comment"] = comment.trim().into();
            }
            if !game.tags.is_empty() {
                entry["tags"] = game.tags.clone().into();
            }
            entry
        })
        .collect()
}

#[cfg(test)]
mod board_tests {
    use super::*;

    fn game(id: &str) -> WidgetGame {
        WidgetGame {
            id: id.into(),
            ..WidgetGame::default()
        }
    }

    #[test]
    fn a_board_keeps_what_isnt_a_list_and_drops_lists_taken_away() {
        let current = serde_json::json!({"widgets": [
            {"id": "1", "updated_at": "x", "data": {"type": "application", "application_id": "9"}},
            {"id": "2", "data": {"type": "played_games", "games": [{"game_id": "5"}]}},
            {"id": "3", "data": {"type": "want_to_play_games", "games": [{"game_id": "6"}]}},
        ]});
        let body = board_body(
            &current,
            &[
                List {
                    kind: "played_games".into(),
                    games: vec![game("7"), game("8")],
                },
                List {
                    kind: "favorite_games".into(),
                    games: vec![WidgetGame {
                        comment: Some(" best ".into()),
                        ..game("8")
                    }],
                },
            ],
        );
        assert_eq!(
            body,
            serde_json::json!({"widgets": [
                {"id": "1", "updated_at": "x", "data": {"type": "application", "application_id": "9"}},
                {"id": "2", "data": {"type": "played_games", "games": [{"game_id": "7"}, {"game_id": "8"}]}},
                {"data": {"type": "favorite_games", "games": [{"game_id": "8", "comment": "best"}]}},
            ]})
        );
    }
}
