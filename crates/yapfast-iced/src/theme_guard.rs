//! A theme that crashes, hangs or breaks while it loads must never lock
//! Yapfast out. This mirrors the GPU guard in [`crate::graphics`]: a themed
//! start writes a marker ([`arm`]); the window clears it once it is up
//! (`App::opened`, [`healthy`]) and `run` clears it whenever the window
//! returns. A marker still there at the next start means the last themed
//! start never drew, so [`guard`] shows the default look this run and turns
//! the theme off — the same escape `--default-theme` gives by hand — so
//! Yapfast always opens.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::layout::Layout;

/// The data folder, kept once [`guard`] has it so [`healthy`] can clear the
/// marker from the window's thread without the path being threaded there.
static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The file written while a themed start is under way.
const MARKER: &str = "theme-start.lock";

fn marker(root: &Path) -> PathBuf {
    root.join(MARKER)
}

/// Decides this start's theme safety. When the last themed start left its
/// marker, it crashed or hung before drawing, so this shows the default look
/// this run (`themes::default_this_run`) and turns the theme off, so this
/// start opens and the next one does too. Otherwise, when a theme is chosen
/// and not already bypassed, it arms the marker for this start. Returns
/// whether it turned a theme off.
///
/// `gpu_recovered` says this start is already falling back from a GPU that
/// failed ([`crate::graphics::Plan::failed`]). A crash the GPU guard is
/// already answering for is the GPU's, not the theme's: the theme is kept
/// and tried again now on the CPU, with the marker left armed, so that only
/// a theme that still fails without the GPU is turned off (by the next
/// start, where the GPU didn't fail).
pub fn guard(root: &Path, bypassing: bool, gpu_recovered: bool) -> bool {
    ROOT.set(root.to_path_buf()).ok();
    // `--default-theme` already skips the theme, so there is nothing to
    // guard, and arming now would turn the theme off for the next start.
    if bypassing {
        return false;
    }
    // No theme is chosen: the default look can't crash, so nothing to guard.
    if Layout::read(root).theme.is_none() {
        return false;
    }
    if marker(root).exists() {
        if gpu_recovered {
            // The GPU failed too, so blame it, not the theme: keep the theme
            // and try it on the CPU, leaving the marker for the next start.
            tracing::info!(
                "the last start didn't finish, but the GPU failed too; keeping the theme and trying it on the CPU"
            );
            return false;
        }
        tracing::warn!(
            "the last themed start did not finish; showing the default look and turning the theme off"
        );
        crate::themes::default_this_run();
        crate::layout::store(root, "theme", Option::<String>::None);
        disarm(root);
        return true;
    }
    arm(root);
    false
}

/// Marks a themed start under way.
pub fn arm(root: &Path) {
    if let Err(error) = std::fs::write(marker(root), b"") {
        tracing::warn!(%error, "could not write the theme start marker");
    }
}

/// The window is up, so the theme loaded: clears the marker this start armed.
pub fn healthy() {
    if let Some(root) = ROOT.get() {
        disarm(root);
    }
}

/// Removes the theme start marker, ignoring its absence.
pub fn disarm(root: &Path) {
    match std::fs::remove_file(marker(root)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "could not clear the theme start marker"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_themed_start_that_left_its_marker_turns_the_theme_off() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "theme", "some-package");
        crate::layout::flush(folder.path());
        // A themed start arms the marker and never clears it: a crash or hang.
        arm(folder.path());
        assert!(guard(folder.path(), false, false), "it recovers");
        assert!(
            Layout::read(folder.path()).theme.is_none(),
            "the theme is turned off"
        );
        assert!(!marker(folder.path()).exists(), "the marker is consumed");
    }

    #[test]
    fn a_crash_the_gpu_already_answers_for_keeps_the_theme() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "theme", "some-package");
        crate::layout::flush(folder.path());
        arm(folder.path());
        // The GPU guard is already falling back this start, so the crash is
        // the GPU's: keep the theme and try it on the CPU, marker left armed.
        assert!(
            !guard(folder.path(), false, true),
            "it does not turn the theme off"
        );
        assert!(
            Layout::read(folder.path()).theme.is_some(),
            "the theme is kept"
        );
        assert!(
            marker(folder.path()).exists(),
            "the marker is left for next time"
        );
        // If it then fails on the CPU too (no GPU failure now), the theme goes.
        assert!(
            guard(folder.path(), false, false),
            "the CPU retry failed too"
        );
        assert!(
            Layout::read(folder.path()).theme.is_none(),
            "now the theme is off"
        );
    }

    #[test]
    fn a_healthy_themed_start_keeps_the_theme() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "theme", "some-package");
        crate::layout::flush(folder.path());
        assert!(
            !guard(folder.path(), false, false),
            "it arms, it does not recover"
        );
        assert!(marker(folder.path()).exists(), "the marker is armed");
        // The window came up and cleared it.
        disarm(folder.path());
        assert!(
            !guard(folder.path(), false, false),
            "the next start arms again"
        );
        assert!(
            Layout::read(folder.path()).theme.is_some(),
            "the theme is kept"
        );
    }

    #[test]
    fn the_default_look_and_a_bypass_guard_nothing() {
        let folder = tempfile::tempdir().expect("a folder");
        assert!(!guard(folder.path(), false, false));
        assert!(
            !marker(folder.path()).exists(),
            "the default look arms no marker"
        );
        crate::layout::store(folder.path(), "theme", "some-package");
        crate::layout::flush(folder.path());
        assert!(
            !guard(folder.path(), true, false),
            "--default-theme guards nothing"
        );
        assert!(!marker(folder.path()).exists(), "and arms no marker");
    }
}
