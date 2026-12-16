//! Kairo's per-friend join and leave sounds: a person's own sound for
//! coming into the call this account is in, or going, chosen from their
//! menu (Join sound..., Leave sound...) and played in place of the usual
//! one when they alone came or went. The sounds are kept decoded on this
//! device, `custom-sounds/people/<id>-join.pcm` and `-leave.pcm`, and read
//! as they're first needed.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use iced::Task;
use yapfast_core::{sounds::Sound, themes::media::SoundSlot};

use crate::app::{App, Message};

thread_local! {
    /// Each sound read, or none, by `<id>-join` or `<id>-leave`.
    static KEPT: RefCell<HashMap<String, Option<Arc<[i16]>>>> = RefCell::new(HashMap::new());
    /// Who else was in the call when its sounds last played.
    static PRESENT: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

fn name(user: &str, join: bool) -> String {
    format!("{user}-{}", if join { "join" } else { "leave" })
}

fn path(root: &Path, key: &str) -> PathBuf {
    root.join("custom-sounds")
        .join("people")
        .join(format!("{key}.pcm"))
}

/// `user`'s sound for coming (`join`) or going, read once.
fn sound(root: &Path, user: &str, join: bool) -> Option<Arc<[i16]>> {
    let key = name(user, join);
    KEPT.with(|kept| {
        kept.borrow_mut()
            .entry(key.clone())
            .or_insert_with(|| {
                let bytes = fs::read(path(root, &key)).ok()?;
                if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
                    return None;
                }
                let (pairs, _) = bytes.as_chunks::<2>();
                Some(pairs.iter().copied().map(i16::from_le_bytes).collect())
            })
            .clone()
    })
}

/// Whether `user` has a sound of their own, for their menu.
pub fn has(root: &Path, user: &str) -> bool {
    sound(root, user, true).is_some() || sound(root, user, false).is_some()
}

/// Asks for a sound file for `user`'s coming or going.
pub fn pick(user: String, join: bool) -> Task<Message> {
    Task::perform(
        async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title(if join {
                    "Choose their join sound"
                } else {
                    "Choose their leave sound"
                })
                .add_filter(
                    "Audio",
                    &["mp3", "wav", "ogg", "flac", "m4a", "aac", "opus"],
                )
                .pick_file()
                .await?;
            let slot = SoundSlot::of_sound(if join { Sound::Join } else { Sound::Leave });
            Some(
                tokio::task::spawn_blocking(move || {
                    crate::custom_sounds::decode(slot, picked.path())
                })
                .await
                .unwrap_or_else(|_| Err("Couldn't read the selected sound.".into())),
            )
        },
        move |result| Message::PersonSound(user.clone(), join, result),
    )
}

/// Keeps a picked sound, and plays it once so it's heard.
pub fn chosen(app: &App, user: &str, join: bool, result: Result<Arc<[i16]>, String>) {
    let samples = match result {
        Ok(samples) => samples,
        Err(error) => {
            tracing::warn!(%error, "could not use a person's sound");
            return;
        }
    };
    let key = name(user, join);
    if let Err(error) = save(&path(app.client.root(), &key), &samples) {
        tracing::warn!(%error, "could not keep a person's sound");
        return;
    }
    let speaker = app.client.state().voice.speaker.clone();
    yapfast_core::sounds::play_decoded(samples.clone(), 1.0, speaker.as_deref());
    KEPT.with(|kept| kept.borrow_mut().insert(key, Some(samples)));
}

/// Takes away `user`'s sounds.
pub fn clear(app: &App, user: &str) {
    for join in [true, false] {
        let key = name(user, join);
        if let Err(error) = fs::remove_file(path(app.client.root(), &key))
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "could not take away a person's sound");
        }
        KEPT.with(|kept| kept.borrow_mut().insert(key, None));
    }
}

fn save(path: &Path, samples: &[i16]) -> io::Result<()> {
    let folder = path.parent().expect("a person's sound has a folder");
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    {
        let mut writer = io::BufWriter::new(file.as_file_mut());
        for sample in samples {
            writer.write_all(&sample.to_le_bytes())?;
        }
        writer.flush()?;
    }
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// Who else came into the call and who went since the last look, noting
/// who's there now. The call's state is looked at each time it changes.
pub fn changes(app: &App) -> (Vec<String>, Vec<String>) {
    let voice = &app.client.state().voice;
    let now: HashSet<String> = if voice.active() {
        voice
            .participants
            .iter()
            .filter(|person| !person.local && person.connected)
            .map(|person| person.person.clone())
            .collect()
    } else {
        HashSet::new()
    };
    let before = PRESENT.with(|present| present.replace(now.clone()));
    (
        now.difference(&before).cloned().collect(),
        before.difference(&now).cloned().collect(),
    )
}

/// The sound to play in place of a Join or Leave the call made: the own
/// sound of the one person who alone came or went, if they have one.
pub fn instead(app: &App, changes: &(Vec<String>, Vec<String>), cue: Sound) -> Option<Arc<[i16]>> {
    let (join, people) = match cue {
        Sound::Join => (true, &changes.0),
        Sound::Leave => (false, &changes.1),
        _ => return None,
    };
    match people.as_slice() {
        [only] => {
            let id = yapfast_core::discord::sender_user(only).unwrap_or(only);
            sound(app.client.root(), id, join)
        }
        _ => None,
    }
}
