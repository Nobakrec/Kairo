//! The editor of this account's Discord profile, as Discord's client has
//! it in two places: the main profile, from Edit Profile, with a display
//! name, pronouns, avatar, bio and a banner colour anyone may set and a
//! banner that takes Nitro; and the profile in one server, from a server's
//! "Edit server profile", with a nickname and pronouns anyone may set and
//! an avatar, banner and bio that take Nitro. A server's, and the main
//! one from Settings' Profiles, are edited in that page; the card's Edit
//! Profile edits the main one over the window. See "Editing one's profile"
//! in docs/discord/people.md.

use super::*;
use crate::chat::{
    BoardList, Collectible, OwnProfile, Owned, Permission, PickedPicture, ProfileChange,
    ProfileGame, ProfilePicture, ProfileWidget, Wishlist,
};

/// The longest name, pronouns and bio Discord takes, in characters: a
/// server nickname and a display name alike.
pub const NAME_LIMIT: usize = 32;
pub const PRONOUNS_LIMIT: usize = 40;
pub const BIO_LIMIT: usize = 190;

/// Where Discord's client sends someone to get Nitro.
const NITRO_PAGE: &str = "https://discord.com/nitro";

/// A text of the editor's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileText {
    /// The server nickname, or the display name.
    Name,
    Pronouns,
    Bio,
    /// The main profile's banner colour, as `#rrggbb`.
    Colour,
    /// The main profile's theme colours.
    ThemeTop,
    ThemeBottom,
}

/// What becomes of an avatar or banner.
#[derive(Clone, Debug, Default)]
pub enum PictureEdit {
    /// It stays as Discord has it.
    #[default]
    Keep,
    /// It goes, and the fallback's shows: the main profile's in a server,
    /// Discord's default avatar or none in the main profile.
    Reset,
    New(PickedPicture),
}

/// What the editor held when it last saved, so that what Discord sends back
/// afterwards replaces only what wasn't changed since.
#[derive(Clone, Debug, Default)]
pub struct Sent {
    /// Saving went through; after a failure what Discord sends back is only
    /// what it has, and the editor keeps all that's written.
    pub saved: bool,
    pub name: String,
    pub pronouns: String,
    pub bio: String,
    pub colour: String,
    pub theme: Option<[u32; 2]>,
    pub name_style: Option<crate::chat::NameStyle>,
    pub tag: Option<Option<String>>,
    /// Kairo: what's worn from the shop, as chosen then.
    pub worn: Worn,
    /// Kairo: the board as edited then.
    pub board: Option<Vec<ProfileWidget>>,
    /// [`ProfileEditor::picture_edits`] then.
    pub picture_edits: u32,
}

/// Kairo: the decoration, effect and nameplate chosen in the editor, each
/// none while it stays as it is, then its SKU, or none for none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    pub decoration: Option<Option<String>>,
    pub effect: Option<Option<String>>,
    pub nameplate: Option<Option<String>>,
}

impl Worn {
    pub fn get(&self, kind: Collectible) -> &Option<Option<String>> {
        match kind {
            Collectible::Decoration => &self.decoration,
            Collectible::Effect => &self.effect,
            Collectible::Nameplate => &self.nameplate,
        }
    }

    fn get_mut(&mut self, kind: Collectible) -> &mut Option<Option<String>> {
        match kind {
            Collectible::Decoration => &mut self.decoration,
            Collectible::Effect => &mut self.effect,
            Collectible::Nameplate => &mut self.nameplate,
        }
    }
}

/// A banner colour that isn't one, as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAColour;

/// The editor of this account's profile.
#[derive(Clone, Debug, Default)]
pub struct ProfileEditor {
    /// It's edited in Settings' Profiles, which stays open after a save,
    /// rather than on the card over the window, which a save with nothing
    /// to save closes.
    pub page: bool,
    /// The server's id and name, or none for the main profile.
    pub server: Option<String>,
    pub server_name: String,
    /// What Discord has; none while it sends it.
    pub profile: Option<OwnProfile>,
    /// The wishlist its tab shows, asked for when that tab first opens.
    pub wishlist: Wishlist,
    /// As written, starting from the profile.
    pub name: String,
    pub pronouns: String,
    pub bio: String,
    /// The banner colour, as `#rrggbb`, or empty for Discord's default.
    pub colour: String,
    /// The theme colours and name colours as written, the name's font, and
    /// what Discord has of them, taken from the account's profile when it comes.
    pub theme_top: String,
    pub theme_bottom: String,
    pub name_font: Option<u8>,
    pub name_effect: u8,
    pub name_colours: Vec<u32>,
    pub kept_theme: Option<[u32; 2]>,
    pub kept_style: Option<crate::chat::NameStyle>,
    pub look_loaded: bool,
    /// The server tag chosen: none while it stays as it is, then the server's
    /// id, or none for no tag.
    pub chosen_tag: Option<Option<String>>,
    /// The server tag last saved here, which is no longer a change.
    pub kept_tag: Option<Option<String>>,
    /// Kairo: what this account owns from the shop, what's chosen of it, and
    /// what was last saved here, which is no longer a change.
    pub owned: Owned,
    pub chosen: Worn,
    pub kept: Worn,
    /// Kairo: the profile board as edited here, none while it's as the
    /// profile has it; the games found for adding, and what was searched.
    pub board: Option<Vec<ProfileWidget>>,
    pub games_found: Vec<ProfileGame>,
    pub game_query: String,
    /// Saved, or failed part way, and waiting for what Discord now has.
    pub refreshing: bool,
    /// What the last save sent.
    pub sent: Option<Sent>,
    /// How many times a picture was chosen, reset or put back, which says
    /// whether one changed since the save.
    pub picture_edits: u32,
    pub avatar: PictureEdit,
    pub banner: PictureEdit,
    /// A picture being read, for the avatar or the banner.
    pub reading: Option<(ProfilePicture, PathBuf)>,
    /// Whether this account may change its nickname in the server.
    pub may_rename: bool,
    /// This account's Nitro, as `premium_type` gives it: 0 for none.
    pub premium: u8,
    pub saving: bool,
    pub error: Option<String>,
}

impl ProfileEditor {
    /// Waiting for Discord to send the profile.
    pub fn loading(&self) -> bool {
        self.profile.is_none() && self.error.is_none()
    }

    /// Asks Discord for the wishlist the profile says it has. Without a
    /// profile yet it stays loading, for [`Application::own_profile_loaded`];
    /// a profile without a wishlist has an empty one.
    fn ask_wishlist(&mut self) -> Vec<Effect> {
        let Some(profile) = self.profile.as_ref() else {
            self.wishlist = if self.loading() {
                Wishlist::Loading
            } else {
                Wishlist::Failed
            };
            return vec![];
        };
        let Some(place) = profile.fallback.wishlist_place.as_ref() else {
            self.wishlist = Wishlist::Loaded(Vec::new());
            return vec![];
        };
        let id = place.id.clone();
        self.wishlist = Wishlist::Loading;
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::Wishlist { id },
        ))]
    }

    /// It edits the main profile, not one server's.
    pub fn main(&self) -> bool {
        self.server.is_none()
    }

    /// Whether this account has Nitro itself, not Basic or Classic, which a
    /// banner and a server's avatar and bio take: Discord's client checks
    /// `canUsePremiumProfileCustomization`.
    pub fn nitro(&self) -> bool {
        self.premium == 2
    }

    /// Whether it has a lesser Nitro, which Discord asks it to upgrade.
    pub fn upgrade(&self) -> bool {
        self.premium != 0 && !self.nitro()
    }

    /// Whether it may set an animated avatar, which Classic may too.
    pub fn animated(&self) -> bool {
        matches!(self.premium, 1 | 2)
    }

    /// Whether this account may change a text. Discord shows the banner
    /// colour only without Nitro, which sets a banner instead.
    pub fn may_write(&self, field: ProfileText) -> bool {
        match field {
            ProfileText::Name => self.main() || self.may_rename,
            ProfileText::Pronouns => true,
            ProfileText::Bio => self.main() || self.nitro(),
            ProfileText::Colour => self.main() && !self.nitro(),
            ProfileText::ThemeTop | ProfileText::ThemeBottom => self.main() && self.nitro(),
        }
    }

    /// Whether this account may change a picture.
    pub fn may_picture(&self, kind: ProfilePicture) -> bool {
        match kind {
            ProfilePicture::Avatar => self.main() || self.nitro(),
            ProfilePicture::Banner => self.nitro(),
        }
    }

    /// The avatar or banner as it would be saved: its address, a new one's
    /// preview, or neither when the fallback's shows.
    pub fn picture(&self, kind: ProfilePicture) -> (Option<&str>, Option<&Arc<Picture>>) {
        let (edit, kept) = match kind {
            ProfilePicture::Avatar => (
                &self.avatar,
                self.profile.as_ref().and_then(|p| p.avatar.as_deref()),
            ),
            ProfilePicture::Banner => (
                &self.banner,
                self.profile.as_ref().and_then(|p| p.banner.as_deref()),
            ),
        };
        match edit {
            PictureEdit::Keep => (kept, None),
            PictureEdit::Reset => (None, None),
            PictureEdit::New(picked) => (None, Some(&picked.preview)),
        }
    }

    /// Whether there's an avatar or banner to reset or remove, as it stands
    /// or as chosen.
    pub fn resettable(&self, kind: ProfilePicture) -> bool {
        let (kept, new) = self.picture(kind);
        kept.is_some() || new.is_some()
    }

    /// The banner colour as written: none for Discord's default, and an
    /// error when it isn't a colour.
    pub fn accent(&self) -> Result<Option<u32>, NotAColour> {
        parse_colour(&self.colour)
    }

    /// The theme as written: none when both are empty; one colour alone is
    /// used for both.
    pub fn theme(&self) -> Result<Option<[u32; 2]>, NotAColour> {
        let (top, bottom) = (
            parse_colour(&self.theme_top)?,
            parse_colour(&self.theme_bottom)?,
        );
        Ok(match (top, bottom) {
            (Some(top), Some(bottom)) => Some([top, bottom]),
            (Some(one), None) | (None, Some(one)) => Some([one, one]),
            (None, None) => None,
        })
    }

    /// The name style as chosen: none with no font, effect or colour.
    pub fn name_style(&self) -> Option<crate::chat::NameStyle> {
        self.name_font.map(|font| {
            crate::chat::NameStyle::new(
                font,
                self.name_effect.max(1),
                if self.name_colours.is_empty() {
                    &[0]
                } else {
                    &self.name_colours
                },
            )
        })
    }

    /// Takes the theme and name style from the account's profile, once.
    pub fn fill_look(&mut self, profile: &crate::chat::Profile) {
        if self.look_loaded {
            return;
        }
        self.look_loaded = true;
        self.kept_theme = profile.theme;
        self.kept_style = profile.style.as_deref().copied();
        self.reset_look();
    }

    /// Puts the theme and name style back as Discord has them.
    fn reset_look(&mut self) {
        let [top, bottom] = self
            .kept_theme
            .map_or([None, None], |[top, bottom]| [Some(top), Some(bottom)]);
        self.theme_top = colour_text(top);
        self.theme_bottom = colour_text(bottom);
        let style = self.kept_style.as_ref();
        self.name_font = style.map(|style| style.font);
        self.name_effect = style.map_or(1, |style| style.effect);
        self.name_colours = style.map_or_else(Vec::new, |style| style.colors().to_vec());
    }

    /// A text that's longer than Discord takes.
    pub fn too_long(&self) -> Option<ProfileText> {
        [
            (ProfileText::Name, &self.name, NAME_LIMIT),
            (ProfileText::Pronouns, &self.pronouns, PRONOUNS_LIMIT),
            (ProfileText::Bio, &self.bio, BIO_LIMIT),
        ]
        .into_iter()
        .find(|(_, text, limit)| text.chars().count() > *limit)
        .map(|(field, _, _)| field)
    }

    /// What saving would change; none when nothing does.
    pub fn change(&self) -> Option<ProfileChange> {
        if self.refreshing {
            return None;
        }
        let profile = self.profile.as_ref()?;
        let text = |field: ProfileText, written: &str, kept: &str| {
            let written = written.trim();
            (self.may_write(field) && written != kept).then(|| written.to_owned())
        };
        let picture = |kind: ProfilePicture, edit: &PictureEdit, kept: &Option<String>| {
            let change = match edit {
                PictureEdit::Keep => None,
                PictureEdit::Reset => kept.is_some().then_some(None),
                PictureEdit::New(picked) => Some(Some(picked.clone())),
            };
            change.filter(|_| self.may_picture(kind))
        };
        let change = ProfileChange {
            name: text(ProfileText::Name, &self.name, &profile.name),
            pronouns: text(ProfileText::Pronouns, &self.pronouns, &profile.pronouns),
            bio: text(ProfileText::Bio, &self.bio, &profile.bio),
            avatar: picture(ProfilePicture::Avatar, &self.avatar, &profile.avatar),
            banner: picture(ProfilePicture::Banner, &self.banner, &profile.banner),
            primary_server: self
                .chosen_tag
                .clone()
                .filter(|chosen| self.main() && Some(chosen) != self.kept_tag.as_ref()),
            decoration: self.worn_change(Collectible::Decoration),
            effect: self.worn_change(Collectible::Effect),
            nameplate: self.worn_change(Collectible::Nameplate),
            board: self.board.as_ref().filter(|_| self.main()).map(|board| {
                board
                    .iter()
                    // An empty list isn't kept, as Discord's editor drops it.
                    .filter(|widget| widget.lists_games && !widget.games.is_empty())
                    .map(|widget| BoardList {
                        title: widget.title.clone(),
                        games: widget.games.clone(),
                    })
                    .collect()
            }),
            theme: self
                .theme()
                .ok()
                .filter(|theme| self.may_write(ProfileText::ThemeTop) && *theme != self.kept_theme),
            name_style: {
                let style = self.name_style();
                (self.may_write(ProfileText::ThemeTop) && style != self.kept_style).then_some(style)
            },
            accent: self
                .accent()
                .ok()
                .filter(|accent| self.may_write(ProfileText::Colour) && *accent != profile.accent),
        };
        let some = change.name.is_some()
            || change.pronouns.is_some()
            || change.bio.is_some()
            || change.avatar.is_some()
            || change.banner.is_some()
            || change.accent.is_some()
            || change.theme.is_some()
            || change.primary_server.is_some()
            || change.name_style.is_some()
            || change.decoration.is_some()
            || change.effect.is_some()
            || change.nameplate.is_some()
            || change.board.is_some();
        some.then_some(change)
    }
}

impl ProfileEditor {
    /// What's chosen from the shop, when it's not what was last saved.
    fn worn_change(&self, kind: Collectible) -> Option<Option<String>> {
        self.chosen
            .get(kind)
            .clone()
            .filter(|chosen| self.main() && Some(chosen) != self.kept.get(kind).as_ref())
    }
}

/// A colour as written, as `#rgb` or `#rrggbb`: none when empty.
/// A colour as written, `#rrggbb`, `#rgb` or either without the `#`;
/// none for nothing written.
pub fn parse_colour(text: &str) -> Result<Option<u32>, NotAColour> {
    let colour = text.trim();
    if colour.is_empty() {
        return Ok(None);
    }
    let hex = colour.strip_prefix('#').unwrap_or(colour);
    let hex = match hex.len() {
        3 => hex.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => hex.to_owned(),
        _ => return Err(NotAColour),
    };
    u32::from_str_radix(&hex, 16)
        .map(Some)
        .map_err(|_| NotAColour)
}

/// A colour as the editor writes it.
fn colour_text(accent: Option<u32>) -> String {
    accent
        .map(|accent| format!("#{accent:06x}"))
        .unwrap_or_default()
}

impl Application {
    /// Opens the editor of this account's main profile, as Edit Profile
    /// does, and asks Discord for it; `page` has Settings' Profiles show it.
    pub(super) fn edit_profile(&mut self, page: bool) -> Vec<Effect> {
        if self.state.discord_user.is_none() {
            return vec![];
        }
        self.state.profile_editor_changed();
        self.state.profile_editor = Some(ProfileEditor {
            page,
            premium: self.premium_type(),
            ..Default::default()
        });
        // The theme and name style come with the profile it reads.
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::OwnProfile { server: None },
        ))]
    }

    /// Opens the editor of this account's profile in a Discord server, by
    /// its server id or one of its channels' room ids, in Settings'
    /// Profiles, and asks Discord for the profile.
    pub(super) fn edit_server_profile(&mut self, place: String) -> Vec<Effect> {
        let guild = discord::parse_server(&place)
            .or_else(|| discord::parse_room(&place).map(|(guild, _)| guild));
        let Some(server) = guild.map(discord::server_id) else {
            return vec![];
        };
        if !self
            .menu_choices(&server)
            .contains(&MenuChoice::EditServerProfile)
        {
            return vec![];
        }
        let server_name = self
            .state
            .servers
            .iter()
            .find(|known| known.id == server)
            .map(|known| known.name.clone())
            .unwrap_or_default();
        self.state.profile_editor_changed();
        self.state.profile_editor = Some(ProfileEditor {
            page: true,
            may_rename: self.may(&server, Permission::ChangeNickname)
                || self.may(&server, Permission::ManageNicknames),
            premium: self.premium_type(),
            server: Some(server.clone()),
            server_name,
            ..Default::default()
        });
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::OwnProfile {
                server: Some(server),
            },
        ))]
    }

    /// This account's Nitro, as `premium_type` gives it: 0 for none.
    fn premium_type(&self) -> u8 {
        #[cfg(feature = "discord")]
        if let Some(account) = self
            .discord
            .as_ref()
            .and_then(|snapshot| snapshot.account.as_ref())
        {
            return account.premium_type;
        }
        0
    }

    /// Opens the editor's wishlist tab: asks Discord the first time, and again
    /// after a failure. While the profile is still on its way, that waits for
    /// it, which says where the wishlist is.
    pub(super) fn open_wishlist(&mut self) -> Vec<Effect> {
        let Some(editor) = self.state.edited_profile() else {
            return vec![];
        };
        match editor.wishlist {
            Wishlist::Unasked | Wishlist::Failed | Wishlist::Hidden => editor.ask_wishlist(),
            Wishlist::Loading | Wishlist::Loaded(_) => vec![],
        }
    }

    pub(super) fn wishlist_loaded(&mut self, id: &str, wishlist: Wishlist) {
        self.profile_wishlist_loaded(id, &wishlist);
        let Some(editor) = self.state.edited_profile() else {
            return;
        };
        let asked = editor
            .profile
            .as_ref()
            .and_then(|profile| profile.fallback.wishlist_place.as_ref())
            .is_some_and(|place| place.id == id);
        if asked {
            editor.wishlist = wishlist;
        }
    }

    pub(super) fn own_profile_loaded(
        &mut self,
        server: Option<String>,
        result: Result<OwnProfile, String>,
    ) -> Vec<Effect> {
        let Some(editor) = self
            .state
            .edited_profile()
            .filter(|editor| editor.server == server && (editor.loading() || editor.refreshing))
        else {
            return vec![];
        };
        let refreshed = std::mem::take(&mut editor.refreshing);
        // After a save, what was written since stays, and so does all that's
        // written when the save failed part way.
        let sent = if refreshed { editor.sent.take() } else { None };
        let unchanged = |written: &str, sent: Option<&str>| match sent {
            None => !refreshed,
            Some(sent) => written == sent,
        };
        let kept = sent.as_ref().filter(|sent| sent.saved);
        if kept.is_some_and(|sent| sent.picture_edits == editor.picture_edits) {
            editor.avatar = PictureEdit::Keep;
            editor.banner = PictureEdit::Keep;
        }
        match result {
            // What was saved stays in the editor if it can't be read back.
            Err(error) if refreshed => {
                tracing::warn!(error, "could not read back the saved profile");
            }
            Ok(profile) => {
                if unchanged(&editor.name, kept.map(|sent| sent.name.as_str())) {
                    editor.name.clone_from(&profile.name);
                }
                if unchanged(&editor.pronouns, kept.map(|sent| sent.pronouns.as_str())) {
                    editor.pronouns.clone_from(&profile.pronouns);
                }
                if unchanged(&editor.bio, kept.map(|sent| sent.bio.as_str())) {
                    editor.bio.clone_from(&profile.bio);
                }
                if unchanged(&editor.colour, kept.map(|sent| sent.colour.as_str())) {
                    editor.colour = colour_text(profile.accent);
                }
                // The theme and name style are the main profile's, which is
                // the fallback in a server.
                editor.fill_look(&profile.fallback);
                let mut profile = profile;
                // Read back after a save, its board keeps the names it has.
                if let Some(old) = editor
                    .profile
                    .as_mut()
                    .map(|old| &mut old.fallback)
                    .filter(|old| same_board(old, &profile.fallback))
                {
                    keep_board(&mut profile.fallback, old);
                }
                editor.profile = Some(profile);
            }
            Err(error) => editor.error = Some(error),
        }
        let mut effects = vec![];
        // The board's games are named once, as the full profile's are.
        if let Some(fallback) = editor
            .profile
            .as_mut()
            .map(|profile| &mut profile.fallback)
            .filter(|fallback| !fallback.board_asked && names_games(&fallback.widgets))
        {
            fallback.board_asked = true;
            effects.push(Effect::Backend(Command::Discord(
                DiscordCommand::ProfileBoard {
                    user: fallback.id.clone(),
                    widgets: fallback.widgets.clone(),
                },
            )));
        }
        // The tab opened before the profile came, so its asking is due.
        if !refreshed && editor.wishlist == Wishlist::Loading {
            effects.extend(editor.ask_wishlist());
        }
        effects
    }

    /// Sets the name style its window chose; Discord's usual font with its
    /// usual white is no style at all. Colours are hex, joined by commas.
    pub(super) fn choose_name_style(&mut self, font: u8, effect: u8, colours: &str) {
        let Some(editor) = self.state.edited_profile() else {
            return;
        };
        let colours: Vec<u32> = colours
            .split(',')
            .filter_map(|colour| parse_colour(colour).ok().flatten())
            .collect();
        if font == 11 && effect <= 1 && colours == [0xf0_f0_f2] {
            editor.name_font = None;
            editor.name_effect = 1;
            editor.name_colours.clear();
        } else {
            editor.name_font = Some(font);
            editor.name_effect = effect.max(1);
            editor.name_colours = colours;
        }
    }

    /// Lists what this account owns from the shop, the first time the
    /// editor asks, and again after a failure.
    pub(super) fn open_collectibles(&mut self) -> Vec<Effect> {
        let Some(editor) = self.state.edited_profile().filter(|editor| editor.main()) else {
            return vec![];
        };
        if matches!(editor.owned, Owned::Loading | Owned::Loaded(_)) {
            return vec![];
        }
        editor.owned = Owned::Loading;
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::OwnedCollectibles,
        ))]
    }

    /// Wears something owned from the shop, by its SKU; empty for none.
    pub(super) fn choose_collectible(&mut self, kind: Collectible, sku: String) {
        if let Some(editor) = self.state.edited_profile() {
            *editor.chosen.get_mut(kind) = Some(Some(sku).filter(|sku| !sku.is_empty()));
        }
    }

    /// Kairo: changes the board's game lists.
    pub(super) fn edit_board(&mut self, edit: BoardEdit) -> Vec<Effect> {
        let Some(editor) = self.state.edited_profile().filter(|editor| editor.main()) else {
            return vec![];
        };
        if let BoardEdit::Search(query) = edit {
            let query = query.trim().to_owned();
            if query == editor.game_query {
                return vec![];
            }
            editor.game_query.clone_from(&query);
            if query.chars().count() < 2 {
                editor.games_found.clear();
                return vec![];
            }
            return vec![Effect::Backend(Command::Discord(
                DiscordCommand::SearchGames { query },
            ))];
        }
        let board = editor.board.get_or_insert_with(|| {
            editor
                .profile
                .as_ref()
                .map(|own| own.fallback.widgets.clone())
                .unwrap_or_default()
        });
        apply_board_edit(board, edit);
        // Back as the profile has it is no change.
        let saved = editor.profile.as_ref().map(|own| &own.fallback.widgets);
        if editor.board.as_ref() == saved {
            editor.board = None;
        }
        vec![]
    }

    /// Kairo: the games found for a search, if it's still the one asked.
    pub(super) fn games_found(&mut self, query: &str, games: Vec<ProfileGame>) {
        if let Some(editor) = self.state.edited_profile()
            && editor.game_query == query
        {
            editor.games_found = games;
        }
    }

    /// Picks the server whose tag to wear; an empty id for no tag.
    pub(super) fn choose_server_tag(&mut self, server: String) {
        if let Some(editor) = self.state.edited_profile() {
            editor.chosen_tag = Some(Some(server).filter(|server| !server.is_empty()));
        }
    }

    pub(super) fn write_profile(&mut self, field: ProfileText, text: String) {
        if let Some(editor) = self.state.edited_profile() {
            *match field {
                ProfileText::Name => &mut editor.name,
                ProfileText::Pronouns => &mut editor.pronouns,
                ProfileText::Bio => &mut editor.bio,
                ProfileText::Colour => &mut editor.colour,
                ProfileText::ThemeTop => &mut editor.theme_top,
                ProfileText::ThemeBottom => &mut editor.theme_bottom,
            } = text;
        }
    }

    /// Reads a picture chosen for the avatar or banner.
    pub(super) fn pick_profile_picture(
        &mut self,
        kind: ProfilePicture,
        path: PathBuf,
    ) -> Vec<Effect> {
        let Some(editor) = self.state.edited_profile().filter(|editor| {
            editor.may_picture(kind) && editor.profile.is_some() && !editor.saving
        }) else {
            return vec![];
        };
        editor.reading = Some((kind, path.clone()));
        editor.error = None;
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::ProfilePicture { kind, path },
        ))]
    }

    pub(super) fn profile_picture_read(
        &mut self,
        kind: ProfilePicture,
        path: PathBuf,
        result: Result<PickedPicture, String>,
    ) {
        let Some(editor) = self.state.edited_profile().filter(|editor| {
            editor
                .reading
                .as_ref()
                .is_some_and(|reading| *reading == (kind, path.clone()))
        }) else {
            return;
        };
        editor.reading = None;
        match result {
            // Discord's client offers Nitro instead of an animated avatar.
            Ok(picked)
                if kind == ProfilePicture::Avatar
                    && picked.mime == "image/gif"
                    && !editor.animated() =>
            {
                editor.error = Some("An animated avatar takes Nitro.".into());
            }
            Ok(picked) => {
                editor.picture_edits += 1;
                match kind {
                    ProfilePicture::Avatar => editor.avatar = PictureEdit::New(picked),
                    ProfilePicture::Banner => editor.banner = PictureEdit::New(picked),
                }
            }
            Err(error) => editor.error = Some(error),
        }
    }

    /// Goes back to the fallback's avatar or banner, as Discord's Reset
    /// Avatar in a server and Remove Avatar in the main profile do.
    pub(super) fn reset_profile_picture(&mut self, kind: ProfilePicture) {
        let Some(editor) = self
            .state
            .edited_profile()
            .filter(|editor| editor.may_picture(kind))
        else {
            return;
        };
        let kept = editor.profile.as_ref().and_then(|profile| match kind {
            ProfilePicture::Avatar => profile.avatar.as_ref(),
            ProfilePicture::Banner => profile.banner.as_ref(),
        });
        let edit = if kept.is_some() {
            PictureEdit::Reset
        } else {
            PictureEdit::Keep
        };
        editor.picture_edits += 1;
        match kind {
            ProfilePicture::Avatar => editor.avatar = edit,
            ProfilePicture::Banner => editor.banner = edit,
        }
    }

    /// Puts back what Discord has, dropping a picture being read.
    pub(super) fn undo_profile_edits(&mut self) {
        let Some(editor) = self.state.edited_profile().filter(|editor| !editor.saving) else {
            return;
        };
        let Some(profile) = &editor.profile else {
            return;
        };
        editor.name.clone_from(&profile.name);
        editor.pronouns.clone_from(&profile.pronouns);
        editor.bio.clone_from(&profile.bio);
        editor.colour = colour_text(profile.accent);
        editor.reset_look();
        editor.chosen_tag = None;
        editor.chosen = Worn::default();
        editor.board = None;
        editor.avatar = PictureEdit::Keep;
        editor.banner = PictureEdit::Keep;
        editor.picture_edits += 1;
        editor.reading = None;
        editor.error = None;
    }

    pub(super) fn save_profile(&mut self) -> Vec<Effect> {
        let Some(editor) = self
            .state
            .edited_profile()
            .filter(|editor| !editor.saving && editor.reading.is_none())
        else {
            return vec![];
        };
        if editor.too_long().is_some()
            || (editor.may_write(ProfileText::Colour) && editor.accent().is_err())
            || (editor.may_write(ProfileText::ThemeTop) && editor.theme().is_err())
        {
            return vec![];
        }
        let Some(change) = editor.change() else {
            // Nothing to save closes the card's, as nothing changed; the
            // page stays.
            if !editor.page {
                self.state.profile_editor_changed();
                self.state.profile_editor = None;
            }
            return vec![];
        };
        editor.saving = true;
        editor.error = None;
        editor.sent = Some(Sent {
            saved: false,
            name: editor.name.clone(),
            pronouns: editor.pronouns.clone(),
            bio: editor.bio.clone(),
            colour: editor.colour.clone(),
            theme: editor.theme().ok().flatten(),
            name_style: editor.name_style(),
            tag: editor.chosen_tag.clone(),
            worn: editor.chosen.clone(),
            board: editor.board.clone(),
            picture_edits: editor.picture_edits,
        });
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::SaveProfile {
                server: editor.server.clone(),
                change: Box::new(change),
            },
        ))]
    }

    pub(super) fn profile_saved(
        &mut self,
        server: Option<String>,
        result: Result<(), String>,
    ) -> Vec<Effect> {
        let Some(editor) = self
            .state
            .edited_profile()
            .filter(|editor| editor.saving && editor.server == server)
        else {
            return vec![];
        };
        editor.saving = false;
        editor.refreshing = true;
        let sent = editor.sent.get_or_insert_default();
        match result {
            // It stays open, with nothing left to save. A server member's
            // change comes back with GUILD_MEMBER_UPDATE, the main profile's
            // name and avatar with USER_UPDATE; the rest, its tag, name style
            // and theme among them, shows in the profile, fetched again. What
            // was written since the save stays a change.
            Ok(()) => {
                sent.saved = true;
                let sent = sent.clone();
                editor.error = None;
                editor.kept_tag.clone_from(&sent.tag);
                // The profile read back has the board as saved.
                if sent.board.is_some() && editor.board == sent.board {
                    editor.board = None;
                }
                for kind in [
                    Collectible::Decoration,
                    Collectible::Effect,
                    Collectible::Nameplate,
                ] {
                    if sent.worn.get(kind).is_some() {
                        editor.kept.get_mut(kind).clone_from(sent.worn.get(kind));
                        // The profile read back wears it now; what was
                        // chosen since stays chosen.
                        if editor.chosen.get(kind) == sent.worn.get(kind) {
                            *editor.chosen.get_mut(kind) = None;
                        }
                    }
                }
                editor.kept_theme = sent.theme;
                editor.kept_style = sent.name_style;
                if let Some(profile) = editor.profile.as_mut() {
                    sent.name.trim().clone_into(&mut profile.name);
                    sent.pronouns.trim().clone_into(&mut profile.pronouns);
                    sent.bio.trim().clone_into(&mut profile.bio);
                    profile.accent = parse_colour(&sent.colour).ok().flatten();
                }
            }
            // A save is up to three requests, and those before the one that
            // failed went through. What Discord now has is asked for again,
            // as in the kept profiles, which the service dropped; the editor
            // keeps all that's written, so what didn't go through is still a
            // change.
            Err(error) => editor.error = Some(error),
        }
        // The save dropped the profile the service kept. The main profile's
        // answer fills the account's card too, so it shows what was saved,
        // with no second request; Discord's client also asks no more.
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::OwnProfile { server },
        ))]
    }

    /// Opens Discord's Nitro page, from the editor's offer.
    pub(super) fn unlock_nitro(&self) -> Vec<Effect> {
        if self.state.profile_editor.is_none() {
            return vec![];
        }
        vec![Effect::OpenPage(NITRO_PAGE.into())]
    }
}

/// Kairo: a change to the profile board's game lists, each named by its
/// heading, as [`ProfileWidget::title`] has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardEdit {
    /// Puts a game at the end of a list, making the list if it's not there.
    Add(String, ProfileGame),
    /// Takes a game, by id, off a list.
    Remove(String, String),
    /// Moves a game, by id, one place earlier (`true`) or later.
    Move(String, String, bool),
    /// What's said about the favourite game.
    Comment(String),
    /// Adds an empty list.
    AddList(String),
    /// Takes a list away.
    RemoveList(String),
    /// Looks for games to add whose names match.
    Search(String),
}

/// The game lists Discord's board has, in the order its editor offers them.
pub const BOARD_LISTS: [&str; 4] = [
    "Favorite Game",
    "Games in Rotation",
    "Games I Like",
    "Want to Play",
];

/// How many games a list holds, as Discord allows.
pub fn board_most(title: &str) -> usize {
    match title {
        "Favorite Game" => 1,
        "Games in Rotation" => 5,
        _ => 20,
    }
}

fn apply_board_edit(board: &mut Vec<ProfileWidget>, edit: BoardEdit) {
    let list = |board: &mut Vec<ProfileWidget>, title: &str| -> Option<usize> {
        board
            .iter()
            .position(|widget| widget.lists_games && widget.title == title)
    };
    match edit {
        BoardEdit::Add(title, game) => {
            let index = match list(board, &title) {
                Some(index) => index,
                None => {
                    board.push(ProfileWidget {
                        title: title.clone(),
                        application: None,
                        games: Vec::new(),
                        lists_games: true,
                    });
                    board.len() - 1
                }
            };
            let games = &mut board[index].games;
            if games.iter().any(|known| known.id == game.id) {
                return;
            }
            if title == "Favorite Game" {
                // Its one game is swapped, keeping what was said.
                let comment = games.first().and_then(|old| old.comment.clone());
                games.clear();
                games.push(ProfileGame { comment, ..game });
            } else if games.len() < board_most(&title) {
                games.push(game);
            }
        }
        BoardEdit::Remove(title, id) => {
            if let Some(index) = list(board, &title) {
                board[index].games.retain(|game| game.id != id);
            }
        }
        BoardEdit::Move(title, id, earlier) => {
            if let Some(index) = list(board, &title) {
                let games = &mut board[index].games;
                if let Some(at) = games.iter().position(|game| game.id == id) {
                    let to = if earlier {
                        at.checked_sub(1)
                    } else {
                        Some(at + 1)
                    };
                    if let Some(to) = to.filter(|&to| to < games.len()) {
                        games.swap(at, to);
                    }
                }
            }
        }
        BoardEdit::Comment(comment) => {
            if let Some(index) = list(board, "Favorite Game")
                && let Some(game) = board[index].games.first_mut()
            {
                game.comment = Some(comment).filter(|comment| !comment.is_empty());
            }
        }
        BoardEdit::AddList(title) => {
            if list(board, &title).is_none() && BOARD_LISTS.contains(&title.as_str()) {
                board.push(ProfileWidget {
                    title,
                    application: None,
                    games: Vec::new(),
                    lists_games: true,
                });
            }
        }
        BoardEdit::RemoveList(title) => {
            board.retain(|widget| !(widget.lists_games && widget.title == title));
        }
        BoardEdit::Search(_) => {}
    }
}

#[cfg(test)]
mod board_tests {
    use super::*;

    fn game(id: &str) -> ProfileGame {
        ProfileGame {
            id: id.into(),
            ..ProfileGame::default()
        }
    }

    #[test]
    fn board_edits_keep_discords_limits() {
        let mut board = Vec::new();
        for id in 0..25 {
            apply_board_edit(
                &mut board,
                BoardEdit::Add("Games I Like".into(), game(&id.to_string())),
            );
        }
        assert_eq!(board[0].games.len(), 20);
        apply_board_edit(&mut board, BoardEdit::Add("Games I Like".into(), game("3")));
        assert_eq!(board[0].games.len(), 20);
        apply_board_edit(
            &mut board,
            BoardEdit::Move("Games I Like".into(), "1".into(), true),
        );
        assert_eq!(board[0].games[0].id, "1");
        apply_board_edit(
            &mut board,
            BoardEdit::Add("Favorite Game".into(), game("a")),
        );
        apply_board_edit(&mut board, BoardEdit::Comment("so good".into()));
        apply_board_edit(
            &mut board,
            BoardEdit::Add("Favorite Game".into(), game("b")),
        );
        assert_eq!(
            board[1].games,
            vec![ProfileGame {
                comment: Some("so good".into()),
                ..game("b")
            }]
        );
        apply_board_edit(&mut board, BoardEdit::RemoveList("Games I Like".into()));
        assert_eq!(board.len(), 1);
    }
}
