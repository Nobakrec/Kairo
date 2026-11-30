//! Which renderer draws, chosen once as Yapfast starts. Kairo overrides the
//! choice to the CPU in `run`, so the GPU paths below are Yapfast's, kept
//! to merge cleanly. Yapfast's: the GPU setting,
//! unless `--renderer` says otherwise for this start. A GPU that fails to
//! start ends the window (`Exit::UseSoftware`); `main` starts Yapfast again
//! on the CPU with the reason, and that start says so and turns the setting
//! off. The window system allows one renderer per process, so a changed
//! setting applies from the next start (Settings' Restart Yapfast).
//!
//! A GPU can also hang or crash before the window is ever up — a driver that
//! wedges under a heavy stream, say — so there is no clean error to fall back
//! on and the next start would only try the same wedged GPU again. [`arm`]
//! writes a marker when a GPU start begins; [`healthy`] clears it once the
//! window is up (`App::opened`), and `run` clears it whenever the window
//! returns control. A marker still there at the next start therefore means
//! the last GPU start never drew: [`plan`] draws on the CPU, as a failed
//! start does, so Yapfast always opens.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::layout::Layout;

/// The renderer for this start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub gpu: bool,
    /// This start replaced one whose GPU failed: it tells of it.
    pub failed: bool,
}

/// What a start after a failed GPU says. The technical reason stays in the
/// log.
pub const NOTICE: &str = "GPU rendering failed to start, so Kairo is using software rendering.";

/// The data folder, kept once [`plan`] has it so [`healthy`] can clear the
/// marker from the window's thread without the path being threaded there.
static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The file written while a GPU start is under way: left behind, it means
/// that start hung or crashed before it drew.
const MARKER: &str = "gpu-start.lock";

fn marker(root: &Path) -> PathBuf {
    root.join(MARKER)
}

/// The renderer `requested` (`--renderer`) or kept in `layout.json`; after a
/// GPU failure (`failure`), or a GPU start that left its marker behind, the
/// CPU, with the setting turned off.
pub fn plan(root: &Path, requested: Option<bool>, failure: Option<String>) -> Plan {
    ROOT.set(root.to_path_buf()).ok();
    let saved = Layout::read(root).prefs.gpu_rendering;
    // A marker still here means the last GPU start never cleared it, so it
    // hung or crashed before its window: fall back as a failed start does.
    let crashed = failure.is_none() && marker(root).exists();
    let plan = choose(requested, saved, failure.is_some() || crashed);
    if failure.is_some() || crashed {
        let reason = failure.unwrap_or_else(|| "a previous GPU start did not finish".to_owned());
        tracing::warn!(%reason, "started on the CPU after the GPU failed");
        if saved {
            crate::layout::store(root, "gpu_rendering", false);
        }
    }
    // Consume a crash marker so a later start may try the GPU again once the
    // person turns it back on.
    if crashed {
        disarm(root);
    }
    plan
}

/// Marks a GPU start under way, so one that hangs or crashes before its
/// window is caught by the next start. Only a GPU start arms it.
pub fn arm(root: &Path) {
    if let Err(error) = std::fs::write(marker(root), b"") {
        tracing::warn!(%error, "could not write the GPU start marker");
    }
}

/// The window is up, so the GPU started: clears the marker this start armed.
/// Called from the window's thread, where only [`ROOT`] names the folder.
pub fn healthy() {
    if let Some(root) = ROOT.get() {
        disarm(root);
    }
}

/// Removes the GPU start marker, ignoring its absence.
pub fn disarm(root: &Path) {
    match std::fs::remove_file(marker(root)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "could not clear the GPU start marker"),
    }
}

fn choose(requested: Option<bool>, saved: bool, failed: bool) -> Plan {
    let gpu = requested.unwrap_or(saved) && !failed;
    Plan {
        gpu,
        failed: failed && !gpu,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_chooses_unless_the_flag_does() {
        assert!(!choose(None, false, false).gpu);
        assert!(choose(None, true, false).gpu);
        assert!(!choose(Some(false), true, false).gpu);
        assert!(choose(Some(true), false, false).gpu);
    }

    #[test]
    fn a_start_after_a_gpu_failure_draws_on_the_cpu_and_says_so() {
        let plan = choose(Some(false), true, true);
        assert_eq!(
            plan,
            Plan {
                gpu: false,
                failed: true
            }
        );
        assert!(!choose(None, false, false).failed);
    }

    #[test]
    fn the_failure_turns_the_setting_off() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "gpu_rendering", true);
        crate::layout::flush(folder.path());
        assert!(plan(folder.path(), None, None).gpu);
        let after = plan(folder.path(), Some(false), Some("no adapter".into()));
        assert!(after.failed && !after.gpu);
        assert!(!Layout::read(folder.path()).prefs.gpu_rendering);
    }

    #[test]
    fn a_gpu_start_that_left_its_marker_draws_on_the_cpu_next_time() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "gpu_rendering", true);
        crate::layout::flush(folder.path());
        // A GPU start arms the marker and never clears it: a hang or crash.
        arm(folder.path());
        let after = plan(folder.path(), None, None);
        assert!(
            after.failed && !after.gpu,
            "a leftover marker forces the CPU"
        );
        assert!(
            !Layout::read(folder.path()).prefs.gpu_rendering,
            "and turns the GPU setting off"
        );
        // The marker is consumed, so a later start may try the GPU again.
        assert!(!marker(folder.path()).exists());
    }

    #[test]
    fn a_cleared_marker_leaves_the_next_gpu_start_alone() {
        let folder = tempfile::tempdir().expect("a folder");
        crate::layout::store(folder.path(), "gpu_rendering", true);
        crate::layout::flush(folder.path());
        arm(folder.path());
        // The window came up and cleared it.
        disarm(folder.path());
        assert!(
            plan(folder.path(), None, None).gpu,
            "a healthy start keeps the GPU"
        );
    }
}
