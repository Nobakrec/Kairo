//! Kairo's sticky notes: small notes the person leaves over the window,
//! typed into, dragged by their bar and closed with ×. A right press that
//! nothing else takes opens a one-row menu at the pointer, New sticky note.
//! The notes and where they sit are kept in `layout.json` under
//! `sticky_notes`; only their text is held, and an editor for each.

use iced::{
    Color, Element, Length, Point, Task, Vector,
    widget::{button, column, container, mouse_area, pin, row, stack, text, text_editor},
};

use crate::{
    app::{App, Message},
    controls::{Check, Item, Light, outside},
    pictures::Icon,
};

/// A note's width, and how tall its writing is.
const WIDTH: f32 = 220.0;
const WRITING: f32 = 140.0;
/// A note's bar, which drags it.
const BAR: f32 = 26.0;
/// The note's paper and its ink, the same in every theme.
const PAPER: Color = Color::from_rgb(1.0, 0.93, 0.55);
const BAR_PAPER: Color = Color::from_rgb(0.98, 0.86, 0.38);
const INK: Color = Color::from_rgb(0.16, 0.14, 0.08);
/// The most notes kept.
const MOST: usize = 30;

/// A note as kept: where its corner sits in the window, and its text.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Note {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// The open menu, the note being dragged, and each note's editor.
#[derive(Default)]
pub struct Sticky {
    /// The menu's corner, while it's open.
    menu: Option<Point>,
    /// The note dragged, and where the pointer took hold of it from its corner.
    drag: Option<(usize, Vector)>,
    /// An editor for each of `layout.sticky_notes`, in order.
    editors: Vec<text_editor::Content>,
}

#[derive(Clone, Debug)]
pub enum Event {
    /// A right press nothing else took.
    Pressed,
    New,
    CloseMenu,
    Edit(usize, text_editor::Action),
    Grab(usize),
    Moved(Point),
    Drop,
    Remove(usize),
}

impl Sticky {
    /// Editors for the kept notes, as the window opens.
    pub fn new(notes: &[Note]) -> Self {
        Self {
            editors: notes
                .iter()
                .map(|note| text_editor::Content::with_text(&note.text))
                .collect(),
            ..Self::default()
        }
    }

    /// Whether a note is being dragged, so the pointer's moves are heard.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

fn keep(app: &App) {
    crate::layout::store(app.client.root(), "sticky_notes", &app.layout.sticky_notes);
}

pub fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Pressed => app.sticky.menu = Some(app.pressed.get()),
        Event::CloseMenu => app.sticky.menu = None,
        Event::New => {
            let at = app.sticky.menu.take().unwrap_or(Point::new(80.0, 80.0));
            if app.layout.sticky_notes.len() >= MOST {
                return Task::none();
            }
            let (x, y) = clamp(app, at.x, at.y);
            app.layout.sticky_notes.push(Note {
                x,
                y,
                text: String::new(),
            });
            app.sticky.editors.push(text_editor::Content::new());
            keep(app);
            return iced::widget::operation::focus(editor_id(app.layout.sticky_notes.len() - 1));
        }
        Event::Edit(index, action) => {
            let edits = action.is_edit();
            if let Some(editor) = app.sticky.editors.get_mut(index) {
                editor.perform(action);
                if edits && let Some(note) = app.layout.sticky_notes.get_mut(index) {
                    note.text = editor.text();
                    keep(app);
                }
            }
        }
        Event::Grab(index) => {
            if let Some(note) = app.layout.sticky_notes.get(index) {
                let at = app.pressed.get();
                app.sticky.drag = Some((index, Vector::new(at.x - note.x, at.y - note.y)));
            }
        }
        Event::Moved(to) => {
            if let Some((index, hold)) = app.sticky.drag {
                let (x, y) = clamp(app, to.x - hold.x, to.y - hold.y);
                if let Some(note) = app.layout.sticky_notes.get_mut(index) {
                    note.x = x;
                    note.y = y;
                }
            }
        }
        Event::Drop => {
            if app.sticky.drag.take().is_some() {
                keep(app);
            }
        }
        Event::Remove(index) => {
            if index < app.layout.sticky_notes.len() {
                app.layout.sticky_notes.remove(index);
                app.sticky.editors.remove(index);
                app.sticky.drag = None;
                keep(app);
            }
        }
    }
    Task::none()
}

/// `(x, y)` kept so the note's bar stays in the window.
fn clamp(app: &App, x: f32, y: f32) -> (f32, f32) {
    let window = app.shell.frame;
    (
        x.clamp(0.0, (window.width - WIDTH).max(0.0)),
        y.clamp(0.0, (window.height - BAR).max(0.0)),
    )
}

fn editor_id(index: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("sticky-note-{index}"))
}

/// The notes, each where it was left, over the window.
pub fn notes_view(app: &App) -> Option<Element<'_, Message>> {
    if app.layout.sticky_notes.is_empty() {
        return None;
    }
    let look = app.look();
    let mut layer = stack![].width(Length::Fill).height(Length::Fill);
    for (index, (note, editor)) in app
        .layout
        .sticky_notes
        .iter()
        .zip(&app.sticky.editors)
        .enumerate()
    {
        let bar = row![
            mouse_area(
                container(text("Note").size(12).color(INK))
                    .width(Length::Fill)
                    .height(BAR)
                    .padding([5, 8]),
            )
            .on_press(Message::Sticky(Event::Grab(index)))
            .interaction(iced::mouse::Interaction::Grab),
            button(look.glyph(Icon::X, 14, INK))
                .padding(6)
                .style(|_, _| button::Style::default())
                .on_press(Message::Sticky(Event::Remove(index))),
        ];
        let writing = text_editor(editor)
            .id(editor_id(index))
            .placeholder("Write a note...")
            .height(WRITING)
            .size(14)
            .padding(8)
            .style(|_, _| text_editor::Style {
                background: PAPER.into(),
                border: iced::Border::default(),
                placeholder: Color { a: 0.45, ..INK },
                value: INK,
                selection: Color { a: 0.3, ..INK },
            })
            .on_action(move |action| Message::Sticky(Event::Edit(index, action)));
        let card = container(column![
            container(bar).style(|_| container::Style::default().background(BAR_PAPER)),
            writing,
        ])
        .width(WIDTH)
        .style(|_| container::Style {
            background: Some(PAPER.into()),
            border: iced::Border::default().rounded(4),
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            ..container::Style::default()
        });
        layer = layer.push(pin(card).x(note.x).y(note.y));
    }
    Some(layer.into())
}

/// The menu a right press opened, with what takes a click outside it.
pub fn menu_view(app: &App) -> Option<Element<'_, Message>> {
    let at = app.sticky.menu?;
    let look = app.look();
    let item = Item {
        label: "New sticky note".into(),
        icon: Some(Icon::Pencil),
        danger: false,
        slot: false,
        disabled: false,
        subtitle: None,
        check: Check::None,
    };
    let menu = container(look.menu_item(item, Light::Pointer, Message::Sticky(Event::New)))
        .width(200)
        .padding(6)
        .style(crate::controls::menu_panel(&app.theme));
    Some(
        stack![
            outside(Message::Sticky(Event::CloseMenu), false),
            pin(menu).x(at.x).y(at.y),
        ]
        .into(),
    )
}
