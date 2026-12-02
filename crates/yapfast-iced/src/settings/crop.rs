//! Kairo's crop and zoom, shown in place of the page when a picture is
//! chosen for Custom images or the theme creator: the picture in a frame
//! of the shape it's for, dragged to move it, zoomed with the slider or
//! the wheel, then Apply hands on just what the frame shows. Nothing else
//! of a photo editor: no rotation, filters or drawing.

use std::sync::Arc;

use iced::{
    Element, Length, Point, Task,
    advanced::image::Handle,
    mouse,
    widget::{container, image, mouse_area, row},
};
use yapfast_core::themes::creator::Area;

use super::{Event as SettingsEvent, Page, Settings};
use crate::{
    app::Message,
    controls::{Kind, action, slider},
    ctx::Cx,
    form,
};

/// What the cropped picture is for, which decides the frame's shape and
/// where Apply sends it.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A Custom image, by its name (`crate::kairo_images`).
    Custom(String),
    /// The picture behind the creator's theme.
    CreatorPicture(u64),
    /// An area's own picture in the creator.
    CreatorArea(u64, Area),
}

impl Target {
    /// The frame's width over its height.
    fn aspect(&self) -> f32 {
        match self {
            Self::Custom(name) if name == crate::kairo_images::READ_ALL => 1.5,
            Self::Custom(_) => 1.0,
            Self::CreatorPicture(_) => 16.0 / 10.0,
            Self::CreatorArea(_, Area::Rail) => 0.25,
            Self::CreatorArea(_, Area::Sidebar) => 0.45,
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::Custom(name) if name == crate::kairo_images::HOME => {
                "Crop the home button's picture"
            }
            Self::Custom(name) if name == crate::kairo_images::READ_ALL => {
                "Crop Read All's picture"
            }
            Self::Custom(_) => "Crop the icon's picture",
            Self::CreatorPicture(_) => "Crop the theme's picture",
            Self::CreatorArea(_, Area::Rail) => "Crop the server list's picture",
            Self::CreatorArea(_, Area::Sidebar) => "Crop the channel list's picture",
        }
    }
}

#[derive(Clone, Debug)]
pub enum CropEvent {
    /// The picture read, ready to crop, or why it couldn't be.
    Ready(Target, Result<Arc<::image::RgbaImage>, String>),
    /// The zoom, in percent.
    Zoom(u32),
    /// The wheel turned over the picture.
    Wheel(mouse::ScrollDelta),
    Press,
    Move(Point),
    Release,
    Reset,
    Apply,
    Cancel,
}

pub fn crop_message(event: CropEvent) -> Message {
    crate::app::settings(SettingsEvent::Crop(event))
}

/// The most the picture is zoomed, in percent.
const MOST_ZOOM: u32 = 400;

/// The longest side kept to crop from: plenty for any icon or background.
const SOURCE_SIDE: u32 = 2048;

/// The frame's room on the page.
const FRAME_WIDTH: f32 = 420.0;
const FRAME_HEIGHT: f32 = 340.0;

/// A picture being cropped.
pub struct Crop {
    pub target: Target,
    source: Arc<::image::RgbaImage>,
    /// 100 shows the most of the picture the frame's shape allows.
    zoom: u32,
    /// The middle of what the frame shows, in the source's pixels.
    centre: (f32, f32),
    /// Where the pointer was as the drag last moved, while it's held.
    drag: Option<Option<Point>>,
    /// The frame's view, made again as it changes.
    preview: Handle,
}

/// Reads a chosen file as a picture to crop, off the window's thread.
pub fn open(target: Target, path: std::path::PathBuf) -> Task<Message> {
    Task::perform(
        async move {
            let read = tokio::task::spawn_blocking(move || {
                // Before reading it whole: a wrong file chosen (a video, a
                // disk image) mustn't fill the memory first.
                let size = std::fs::metadata(&path)
                    .map_err(|_| "That file couldn't be read".to_owned())?
                    .len();
                if size > crate::kairo_images::MOST_BYTES {
                    return Err("That picture is over 40 MB".to_owned());
                }
                let bytes =
                    std::fs::read(path).map_err(|_| "That file couldn't be read".to_owned())?;
                let picture = ::image::load_from_memory(&bytes).map_err(|_| {
                    "That file isn't a picture Kairo can use (PNG, JPEG or WebP)".to_owned()
                })?;
                let picture = if picture.width() > SOURCE_SIDE || picture.height() > SOURCE_SIDE {
                    picture.resize(
                        SOURCE_SIDE,
                        SOURCE_SIDE,
                        ::image::imageops::FilterType::Triangle,
                    )
                } else {
                    picture
                };
                Ok(Arc::new(picture.into_rgba8()))
            })
            .await
            .unwrap_or_else(|_| Err("That picture couldn't be read".to_owned()));
            (target, read)
        },
        |(target, read)| crop_message(CropEvent::Ready(target, read)),
    )
}

impl Crop {
    fn new(target: Target, source: Arc<::image::RgbaImage>) -> Self {
        let centre = (source.width() as f32 / 2.0, source.height() as f32 / 2.0);
        let mut crop = Self {
            target,
            source,
            zoom: 100,
            centre,
            drag: None,
            preview: Handle::from_rgba(1, 1, vec![0; 4]),
        };
        crop.redraw();
        crop
    }

    /// The frame's size on the page, the target's shape at most
    /// [`FRAME_WIDTH`] by [`FRAME_HEIGHT`].
    fn frame(&self) -> (f32, f32) {
        let aspect = self.target.aspect();
        if FRAME_WIDTH / aspect <= FRAME_HEIGHT {
            (FRAME_WIDTH, FRAME_WIDTH / aspect)
        } else {
            (FRAME_HEIGHT * aspect, FRAME_HEIGHT)
        }
    }

    /// What the frame shows, in the source's pixels: the target's shape,
    /// as big as fits at 100%, smaller as it zooms, kept inside the picture.
    fn region(&self) -> (u32, u32, u32, u32) {
        let (width, height) = (self.source.width() as f32, self.source.height() as f32);
        let aspect = self.target.aspect();
        let (mut w, mut h) = if width / height > aspect {
            (height * aspect, height)
        } else {
            (width, width / aspect)
        };
        let zoom = self.zoom as f32 / 100.0;
        w = (w / zoom).max(1.0);
        h = (h / zoom).max(1.0);
        let x = (self.centre.0 - w / 2.0).clamp(0.0, (width - w).max(0.0));
        let y = (self.centre.1 - h / 2.0).clamp(0.0, (height - h).max(0.0));
        (x as u32, y as u32, w.round() as u32, h.round() as u32)
    }

    /// Keeps the middle where the frame can reach.
    fn settle(&mut self) {
        let (x, y, w, h) = self.region();
        self.centre = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    }

    fn redraw(&mut self) {
        self.settle();
        let (x, y, w, h) = self.region();
        let (frame_w, frame_h) = self.frame();
        let cut =
            ::image::imageops::crop_imm(self.source.as_ref(), x, y, w.max(1), h.max(1)).to_image();
        let shown = ::image::imageops::resize(
            &cut,
            frame_w as u32,
            frame_h as u32,
            ::image::imageops::FilterType::Triangle,
        );
        self.preview = Handle::from_rgba(shown.width(), shown.height(), shown.into_raw());
    }

    /// What the frame shows, whole, as a PNG, for Apply.
    fn cropped(&self) -> Result<Vec<u8>, String> {
        let (x, y, w, h) = self.region();
        let cut =
            ::image::imageops::crop_imm(self.source.as_ref(), x, y, w.max(1), h.max(1)).to_image();
        let mut bytes = Vec::new();
        ::image::DynamicImage::ImageRgba8(cut)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                ::image::ImageFormat::Png,
            )
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }
}

impl Settings {
    pub(super) fn crop_event(&mut self, event: CropEvent, cx: &mut Cx<'_>) -> Task<Message> {
        cx.touch();
        match event {
            CropEvent::Ready(target, Ok(source)) => self.crop = Some(Crop::new(target, source)),
            CropEvent::Ready(target, Err(reason)) => return self.cropped(target, Err(reason), cx),
            CropEvent::Cancel => self.crop = None,
            CropEvent::Apply => {
                let Some(crop) = self.crop.take() else {
                    return Task::none();
                };
                let bytes = crop.cropped();
                return self.cropped(crop.target, bytes, cx);
            }
            event => {
                let Some(crop) = self.crop.as_mut() else {
                    return Task::none();
                };
                match event {
                    CropEvent::Zoom(zoom) => crop.zoom = zoom.clamp(100, MOST_ZOOM),
                    CropEvent::Wheel(delta) => {
                        let lines = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => y,
                            mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                        };
                        let zoom = crop.zoom as f32 * (1.0 + 0.1 * lines);
                        crop.zoom = (zoom.round() as u32).clamp(100, MOST_ZOOM);
                    }
                    CropEvent::Press => crop.drag = Some(None),
                    CropEvent::Move(at) => {
                        if let Some(drag) = crop.drag.as_mut() {
                            if let Some(from) = drag.replace(at) {
                                // The picture follows the pointer: the middle
                                // moves the other way, in the source's pixels.
                                let (_, _, w, _) = crop.region();
                                let scale = w as f32 / crop.frame().0;
                                crop.centre.0 -= (at.x - from.x) * scale;
                                crop.centre.1 -= (at.y - from.y) * scale;
                            } else {
                                return Task::none();
                            }
                        } else {
                            return Task::none();
                        }
                    }
                    CropEvent::Release => {
                        crop.drag = None;
                        return Task::none();
                    }
                    CropEvent::Reset => {
                        crop.zoom = 100;
                        crop.centre = (
                            crop.source.width() as f32 / 2.0,
                            crop.source.height() as f32 / 2.0,
                        );
                    }
                    _ => {}
                }
                crop.redraw();
            }
        }
        Task::none()
    }

    /// The cropped picture, or why there's none, goes on to what it's for.
    fn cropped(
        &mut self,
        target: Target,
        bytes: Result<Vec<u8>, String>,
        cx: &mut Cx<'_>,
    ) -> Task<Message> {
        match target {
            Target::Custom(name) => self.custom_image_cropped(name, bytes, cx),
            Target::CreatorPicture(generation) => self.creator_picture_cropped(generation, bytes),
            Target::CreatorArea(generation, area) => {
                self.creator_area_cropped(generation, area, bytes)
            }
        }
    }
}

impl<'a> Page<'a> {
    pub(super) fn crop_view(self, crop: &'a Crop) -> Element<'a, Message> {
        let theme = self.cx.look.theme;
        let (width, height) = crop.frame();
        let outline = theme.accent;
        let picture = mouse_area(
            container(image(crop.preview.clone()).width(width).height(height))
                .style(move |_| iced::widget::container::Style {
                    border: iced::Border {
                        color: outline,
                        width: 2.0,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                })
                .padding(2),
        )
        .interaction(mouse::Interaction::Grab)
        .on_press(crop_message(CropEvent::Press))
        .on_release(crop_message(CropEvent::Release))
        .on_move(|at| crop_message(CropEvent::Move(at)))
        .on_scroll(|delta| crop_message(CropEvent::Wheel(delta)));
        let zoom = slider("Zoom", crop.zoom, MOST_ZOOM, |value| {
            crop_message(CropEvent::Zoom(value.max(100)))
        })
        .step(5)
        .shown(format!("{}%", crop.zoom))
        .mark(false)
        .view(theme);
        let buttons = row![
            action(
                theme,
                "Reset",
                Kind::Plain,
                Some(crop_message(CropEvent::Reset))
            ),
            action(
                theme,
                "Cancel",
                Kind::Plain,
                Some(crop_message(CropEvent::Cancel))
            ),
            action(
                theme,
                "Apply",
                Kind::Primary,
                Some(crop_message(CropEvent::Apply))
            ),
        ]
        .spacing(8);
        form::page(vec![
            form::title(theme, crop.target.title()),
            form::note(
                theme,
                "Drag the picture to move it, and zoom with the slider or the mouse wheel. Apply keeps what's in the frame.",
            ),
            container(picture).center_x(Length::Fill).into(),
            container(zoom)
                .max_width(width.max(280.0))
                .center_x(Length::Fill)
                .into(),
            container(buttons).center_x(Length::Fill).into(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crop(target: Target, width: u32, height: u32) -> Crop {
        let source = ::image::RgbaImage::from_fn(width, height, |x, _| {
            ::image::Rgba([(x % 256) as u8, 0, 0, 255])
        });
        Crop::new(target, Arc::new(source))
    }

    #[test]
    fn the_frame_shows_the_most_of_the_picture_its_shape_allows() {
        let square = crop(Target::Custom("logo".into()), 800, 400);
        assert_eq!(square.region(), (200, 0, 400, 400), "the middle square");
        let wide = crop(Target::CreatorPicture(1), 800, 800);
        assert_eq!(wide.region(), (0, 150, 800, 500), "16 by 10 across");
    }

    #[test]
    fn zooming_and_dragging_stay_inside_the_picture() {
        let mut crop = crop(Target::Custom("logo".into()), 800, 400);
        crop.zoom = 200;
        crop.redraw();
        assert_eq!(
            crop.region(),
            (300, 100, 200, 200),
            "half as much, in the middle"
        );
        crop.centre = (-500.0, -500.0);
        crop.redraw();
        assert_eq!(crop.region(), (0, 0, 200, 200), "kept at the corner");
        let png = crop.cropped().expect("encodes");
        let back = ::image::load_from_memory(&png).unwrap();
        assert_eq!((back.width(), back.height()), (200, 200));
    }
}
