//! Kairo's Custom images (Settings → Appearance): pictures the person
//! chose for the home button, any other icon and the Read All button, over
//! whichever theme shows. Each is a PNG in `<data>/kairo-images/`, named
//! for what it replaces: an icon's theme name (`logo` is the home
//! button's) or `read-all`. The folder is the whole record, so removing a
//! file there takes its picture away too. Pictures are made at most
//! [`SIDE`] pixels across when chosen, in their own colours.

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::pictures::Icon;
use yapfast_iced_kit::icons::Picture;

/// The folder in the data directory.
pub const FOLDER: &str = "kairo-images";

/// The home button's icon, Kairo's logo.
pub const HOME: &str = "logo";

/// Read All's picture, which isn't an icon.
pub const READ_ALL: &str = "read-all";

/// The most pixels a picture keeps across, enough for an icon at any zoom
/// and Read All's pill.
pub const SIDE: u32 = 256;

/// The biggest file read as a picture.
pub const MOST_BYTES: u64 = 40 << 20;

/// Each icon that can be replaced, by its name, once (two of Kairo's icons
/// can share a drawing and so a name), in the order the kit lists them.
pub fn icons() -> Vec<(String, Icon)> {
    let mut seen = BTreeSet::new();
    Icon::ALL
        .iter()
        .filter_map(|icon| {
            let name = icon.name()?.into_owned();
            seen.insert(name.clone()).then_some((name, *icon))
        })
        .collect()
}

/// Whether `name` is something a picture can replace.
pub fn known(name: &str) -> bool {
    name == READ_ALL || icons().iter().any(|(icon, _)| icon == name)
}

fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER)
}

fn file(root: &Path, name: &str) -> PathBuf {
    folder(root).join(format!("{name}.png"))
}

/// The pictures chosen, decoded, by name. A file that isn't a known name
/// or a picture is left alone.
pub fn load(root: &Path) -> HashMap<String, Arc<Picture>> {
    let Ok(entries) = std::fs::read_dir(folder(root)) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            let png = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
            if !png || !known(&name) {
                return None;
            }
            let picture = image::open(&path).ok()?.into_rgba8();
            let (width, height) = picture.dimensions();
            Some((
                name,
                Arc::new(Picture {
                    width,
                    height,
                    rgba: picture.into_raw(),
                }),
            ))
        })
        .collect()
}

/// Which names have a picture, for Settings.
pub fn chosen(root: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            known(&name).then_some(name)
        })
        .collect()
}

/// Keeps the picture in `bytes` (as Settings' crop hands it on) as
/// `name`'s: made at most [`SIDE`] across, and written as a PNG, through a
/// file beside it so a read meanwhile sees the old picture or the new one.
pub fn store(root: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    if !known(name) {
        return Err("Kairo has nothing by that name to change".into());
    }
    if bytes.len() as u64 > MOST_BYTES {
        return Err("That picture is over 40 MB".into());
    }
    let picture = image::load_from_memory(bytes)
        .map_err(|_| "That file isn't a picture Kairo can use (PNG, JPEG or WebP)".to_owned())?;
    let picture = if picture.width() > SIDE || picture.height() > SIDE {
        picture.resize(SIDE, SIDE, image::imageops::FilterType::Lanczos3)
    } else {
        picture
    };
    let folder = folder(root);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let partial = folder.join(format!("{name}.partial"));
    picture
        .to_rgba8()
        .save_with_format(&partial, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    std::fs::rename(&partial, file(root, name)).map_err(|error| error.to_string())
}

/// Takes `name`'s picture away, which shows the theme's again.
pub fn remove(root: &Path, name: &str) {
    // Already gone is as good as taken away.
    if known(name)
        && let Err(error) = std::fs::remove_file(file(root, name))
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, name, "could not take a custom image away");
    }
}

/// Takes every picture away.
pub fn remove_all(root: &Path) {
    for name in chosen(root) {
        remove(root, &name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_picture_is_kept_small_and_read_back_by_its_name() {
        let root = tempfile::tempdir().unwrap();
        let mut from = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            600,
            300,
            image::Rgba([200, 30, 30, 255]),
        ))
        .write_to(
            &mut std::io::Cursor::new(&mut from),
            image::ImageFormat::Png,
        )
        .unwrap();
        store(root.path(), HOME, &from).unwrap();
        store(root.path(), READ_ALL, &from).unwrap();
        assert!(store(root.path(), "not-an-icon", &from).is_err());
        assert!(store(root.path(), HOME, b"not a picture").is_err());
        let pictures = load(root.path());
        assert_eq!(pictures[HOME].width, SIDE);
        assert_eq!(pictures[HOME].height, SIDE / 2);
        assert!(pictures.contains_key(READ_ALL));
        assert_eq!(chosen(root.path()).len(), 2);
        remove(root.path(), HOME);
        assert!(!load(root.path()).contains_key(HOME));
        remove_all(root.path());
        assert!(load(root.path()).is_empty());
    }

    #[test]
    fn the_home_button_is_one_of_the_icons_listed() {
        let icons = icons();
        assert!(
            icons
                .iter()
                .any(|(name, icon)| name == HOME && *icon == Icon::Logo)
        );
        let names: BTreeSet<_> = icons.iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), icons.len(), "each once");
    }
}
