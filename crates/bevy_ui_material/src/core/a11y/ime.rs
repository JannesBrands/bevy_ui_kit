//! IME preedit/commit/cancel edit routing.
//!
//! This module is the deprecated host-shim adapter for
//! [`Md3ImeState`](crate::core::interaction::Md3ImeState)
//! (found-text-input WP-5/T17): hosts that maintain their own IME
//! model keep routing through [`apply_ime_edit`] until the shim's
//! planned 0.2.0 removal; Bevy `Ime` messages are the supported path.

#![allow(
    deprecated,
    reason = "this module is itself the deprecated Md3ImeState host-shim adapter (found-text-input WP-5/T17)"
)]

use crate::core::interaction::Md3ImeState;

/// One platform input-method update for a text field.
///
/// Hosts translate the platform `IME` callbacks into this value and pass it to
/// [`apply_ime_edit`], which keeps [`Md3ImeState`] and the routed result in
/// sync. Preedit and commit may arrive together; the commit wins.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Md3ImeEdit {
    /// Text being composed and not yet committed.
    pub preedit: Option<String>,
    /// Text committed by the platform.
    pub commit: Option<String>,
    /// Cursor range inside the preedit string as byte offsets.
    pub cursor_range: Option<(usize, usize)>,
    /// Set when the platform aborted the composition.
    pub cancelled: bool,
}

impl Md3ImeEdit {
    /// Creates a preedit update.
    #[must_use]
    pub fn preedit(text: impl Into<String>, cursor_range: Option<(usize, usize)>) -> Self {
        Self {
            preedit: Some(text.into()),
            cursor_range,
            ..Self::default()
        }
    }

    /// Creates a commit update.
    #[must_use]
    pub fn commit(text: impl Into<String>) -> Self {
        Self {
            commit: Some(text.into()),
            ..Self::default()
        }
    }

    /// Creates a cancellation update.
    #[must_use]
    pub const fn cancel() -> Self {
        Self {
            preedit: None,
            commit: None,
            cursor_range: None,
            cancelled: true,
        }
    }

    /// Returns `true` when the update carries no platform change.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.preedit.is_none() && self.commit.is_none() && !self.cancelled
    }
}

/// How an [`Md3ImeEdit`] was routed into [`Md3ImeState`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ImeRoute {
    /// Nothing to apply.
    #[default]
    Ignore,
    /// The update only changed the preedit string.
    Preedit,
    /// The update committed text and cleared the preedit.
    Commit,
    /// The platform cancelled the composition.
    Cancel,
}

/// Classifies an IME update without applying it.
///
/// Cancellation outranks a commit, a non-empty commit outranks a preedit, and
/// an empty commit is not routable because it only clears the composition.
#[must_use]
pub fn route_ime_edit(edit: &Md3ImeEdit) -> Md3ImeRoute {
    if edit.cancelled {
        return Md3ImeRoute::Cancel;
    }
    if edit
        .commit
        .as_deref()
        .is_some_and(|commit| !commit.is_empty())
    {
        return Md3ImeRoute::Commit;
    }
    if edit
        .preedit
        .as_deref()
        .is_some_and(|preedit| !preedit.is_empty())
    {
        return Md3ImeRoute::Preedit;
    }
    Md3ImeRoute::Ignore
}

/// Routes an IME update into `ime` and returns what was applied.
///
/// A preedit is stored first so a simultaneous commit replaces it atomically,
/// which is what platforms that report composition and commit in the same
/// callback expect. Cursor ranges are validated against the stored preedit
/// by [`Md3ImeState::set_preedit`] (clamped to char boundaries,
/// `start <= end`).
///
/// An empty commit carries no text: it clears the preedit and ends the
/// session without overwriting the last real commit, so a platform that
/// reports "composition finished, nothing committed" cannot erase the
/// previous commit (matching [`route_ime_edit`]'s `Ignore` classification
/// for the commit payload itself).
#[must_use]
#[deprecated(
    since = "0.1.0",
    note = "host IME shim; forward Bevy Ime messages instead (found-text-input WP-5/T17), removal planned for 0.2.0"
)]
pub fn apply_ime_edit(ime: &mut Md3ImeState, edit: &Md3ImeEdit) -> Md3ImeRoute {
    let route = route_ime_edit(edit);

    if edit.cancelled {
        ime.clear_preedit();
        ime.active = false;
        return route;
    }

    if let Some(preedit) = edit.preedit.as_deref() {
        if preedit.is_empty() {
            ime.clear_preedit();
        } else {
            ime.set_preedit(preedit, edit.cursor_range);
        }
    }

    if let Some(commit) = edit.commit.as_deref() {
        if commit.is_empty() {
            ime.clear_preedit();
            ime.active = false;
        } else {
            ime.commit(commit);
        }
    }

    route
}
