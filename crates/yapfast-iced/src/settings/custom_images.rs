//! Appearance's Custom images: the person's own pictures for the home
//! button, Read All and any icon, over whichever theme shows. The pictures
//! are `crate::kairo_images`'; this holds the section's buttons and the
//! icon grid. Backgrounds for the chat, channel list and server list are
//! the theme creator's (Create → a picture per area).

use std::{collections::BTreeSet, path::PathBuf};

use iced::{
    Alignment, Element, Length, Task,
    widget::{button, column, container, row, text, tooltip},
};

use super::{Event, Page, Settings};
use crate::{
    app::Message,
    controls::{self, Kind, action},
    ctx::{Cx, Request},
    form,
    kairo_images::{self, HOME, READ_ALL},
};

/// What Custom images' buttons do.
#[derive(Clone, Debug)]
pub enum ImagesEvent {
    /// Opens the system's file dialog for `name`'s picture.
    Choose(String),
    /// The file it gave, if any.
    Chosen(String, Option<PathBuf>),
    /// The picture kept, or why it couldn't be.
    Kept(String, Result<(), String>),
    /// Takes `name`'s picture away.
    Reset(String),
    /// Takes every picture away.
    ResetAll,
    /// Shows or hides every icon.
    Icons,
}

fn images_message(event: ImagesEvent) -> Message {
    crate::app::settings(Event::Images(event))
}

/// What the section keeps while Settings is open.
#[derive(Default)]
pub struct Images {
    /// The names with a picture, read as the page opens and after a change.
    pub chosen: BTreeSet<String>,
    /// Every icon shows, to choose one.
    pub icons_open: bool,
    /// What went wrong with the last picture, until the next change.
    pub note: Option<String>,
}

impl Images {
    pub fn read(root: &std::path::Path) -> Self {
        Self {
            chosen: kairo_images::chosen(root),
            ..Self::default()
        }
    }
}

impl Settings {
    pub(super) fn images_event(&mut self, event: ImagesEvent, cx: &mut Cx<'_>) -> Task<Message> {
        let root = cx.client.root().to_path_buf();
        match event {
            ImagesEvent::Choose(name) => return choose(name),
            ImagesEvent::Chosen(_, None) => {}
            ImagesEvent::Chosen(name, Some(path)) => {
                // Cropped first; what the frame keeps comes back as bytes.
                return super::crop::open(super::crop::Target::Custom(name), path);
            }
            ImagesEvent::Kept(_, outcome) => {
                self.images.note = outcome.err();
                self.changed_images(cx);
            }
            ImagesEvent::Reset(name) => {
                kairo_images::remove(&root, &name);
                self.images.note = None;
                self.changed_images(cx);
            }
            ImagesEvent::ResetAll => {
                kairo_images::remove_all(&root);
                self.images.note = None;
                self.changed_images(cx);
            }
            ImagesEvent::Icons => {
                self.images.icons_open = !self.images.icons_open;
                cx.touch();
            }
        }
        Task::none()
    }

    /// A picture cropped for `name`, kept off the window's thread, or why it
    /// couldn't be read.
    pub(super) fn custom_image_cropped(
        &mut self,
        name: String,
        bytes: Result<Vec<u8>, String>,
        cx: &mut Cx<'_>,
    ) -> Task<Message> {
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(reason) => {
                self.images.note = Some(reason);
                cx.touch();
                return Task::none();
            }
        };
        let root = cx.client.root().to_path_buf();
        Task::perform(
            async move {
                let kept = name.clone();
                let stored =
                    tokio::task::spawn_blocking(move || kairo_images::store(&root, &kept, &bytes))
                        .await
                        .unwrap_or_else(|_| Err("That picture couldn't be read".to_owned()));
                (name, stored)
            },
            |(name, stored)| images_message(ImagesEvent::Kept(name, stored)),
        )
    }

    /// The pictures changed on disk: the section and the window's icons read
    /// them again.
    fn changed_images(&mut self, cx: &mut Cx<'_>) {
        self.images.chosen = kairo_images::chosen(cx.client.root());
        cx.request(Request::KairoImages);
        cx.touch();
    }
}

fn choose(name: String) -> Task<Message> {
    Task::perform(
        async {
            rfd::AsyncFileDialog::new()
                .set_title("Choose a picture")
                .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                .pick_file()
                .await
                .map(|file| file.path().to_owned())
        },
        move |path| images_message(ImagesEvent::Chosen(name, path)),
    )
}

/// The most icons in a row of the grid.
const PER_ROW: usize = 10;

/// An icon's cell in the grid.
const CELL: f32 = 40.0;

impl<'a> Page<'a> {
    /// Appearance's Custom images card: the home button's and Read All's
    /// pictures, then every icon's behind Change any icon.
    pub(super) fn images_section(self) -> Option<Element<'a, Message>> {
        let theme = self.cx.look.theme;
        let images = &self.s.images;
        let mut card = form::section("Custom images")
            .push(form::padded(form::note(
                theme,
                "Your own pictures for the home button, Read All and any icon, over whichever theme you use. PNG, JPEG or WebP; Kairo keeps a copy. For pictures behind the chat, channel list or server list, use Create.",
            )))
            .push(form::padded(self.image_row(
                "Home button",
                "The button at the top of the server list.",
                HOME,
            )))
            .push(form::padded(self.image_row(
                "Read All button",
                "The pill under the home button.",
                READ_ALL,
            )));
        let icons_label = if images.icons_open {
            "Hide icons"
        } else {
            "Change any icon"
        };
        let mut buttons = row![
            action(
                theme,
                icons_label,
                Kind::Plain,
                Some(images_message(ImagesEvent::Icons))
            )
            .small()
        ]
        .spacing(8);
        if !images.chosen.is_empty() {
            buttons = buttons.push(
                action(
                    theme,
                    "Reset all",
                    Kind::Plain,
                    Some(images_message(ImagesEvent::ResetAll)),
                )
                .small(),
            );
        }
        card = card.push(form::padded(buttons));
        if images.icons_open {
            card = card.push(form::padded(
                column![
                    form::note(
                        theme,
                        "Click an icon to choose its picture. Changed ones show yours; click one again for another, or use Reset all.",
                    ),
                    self.icon_grid(),
                ]
                .spacing(form::TIGHT),
            ));
        }
        if let Some(note) = &images.note {
            card = card.push(form::padded(
                text(note.clone()).size(13).color(theme.danger),
            ));
        }
        card.view(self.cx.look)
    }

    /// One picture's row: its name and what it is, then Choose and Reset.
    fn image_row(
        self,
        label: &'static str,
        description: &'static str,
        name: &'static str,
    ) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut buttons = row![
            action(
                theme,
                "Choose picture",
                Kind::Plain,
                Some(images_message(ImagesEvent::Choose(name.to_owned()))),
            )
            .small()
        ]
        .spacing(8);
        if self.s.images.chosen.contains(name) {
            buttons = buttons.push(
                action(
                    theme,
                    "Reset",
                    Kind::Plain,
                    Some(images_message(ImagesEvent::Reset(name.to_owned()))),
                )
                .small(),
            );
        }
        form::beside(
            column![
                text(label).size(15).color(theme.text),
                text(description).size(12).color(theme.muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            buttons,
        )
    }

    /// Every icon as it draws now, a click choosing its picture.
    fn icon_grid(self) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let mut grid = column![].spacing(4);
        let icons = kairo_images::icons();
        for line in icons.chunks(PER_ROW) {
            let mut cells = row![].spacing(4);
            for (name, icon) in line {
                let chosen = self.s.images.chosen.contains(name);
                let accent = theme.accent;
                let hover = theme.hover;
                let face = button(
                    container(self.cx.look.glyph(*icon, 20, theme.text))
                        .center_x(CELL)
                        .center_y(CELL),
                )
                .padding(0)
                .width(CELL)
                .height(CELL)
                .on_press(images_message(ImagesEvent::Choose(name.clone())))
                .style(move |_, status| iced::widget::button::Style {
                    background: controls::lights(status).then(|| hover.into()),
                    border: iced::Border {
                        color: accent,
                        width: if chosen { 1.5 } else { 0.0 },
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                });
                cells = cells.push(tooltip(
                    face,
                    controls::tip(theme, name.clone()),
                    tooltip::Position::Top,
                ));
            }
            grid = grid.push(cells.align_y(Alignment::Center));
        }
        grid.into()
    }
}
