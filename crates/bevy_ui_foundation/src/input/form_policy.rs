//! Central text-selection and clipboard policy (found-text-input WP-3).
//!
//! One flag-level policy source for the foundation form state and the
//! Md3/Cupertino keyboard and toolbar code, mirroring Flutter's
//! `EditableText` defaults (`widgets/editable_text.dart`):
//!
//! * `copySelection` refuses only obscured fields (and a collapsed
//!   selection); `readOnly` fields may copy (:2819-2823, :2710-2715).
//! * `cutSelection` refuses `readOnly` and obscured fields
//!   (:2854-2857, :2701-2707).
//! * Paste refuses `readOnly` fields; obscured fields may paste
//!   (`_allowPaste`, :2891-2893).
//! * Interactive selection (and with it select-all) is disabled only
//!   when the field is both `readOnly` and obscured:
//!   `enableInteractiveSelection` defaults to `!readOnly || !obscureText`
//!   (:960) and `_userSelectionEnabled` repeats the same guard (:2164);
//!   the default `ToolbarOptions` for a read-only obscured field are
//!   empty for exactly this reason (:965-981).
//!
//! `disabled` is not an `EditableText` property: in this workspace it
//! is the crate-level "no user edits" flag (Flutter's `TextField` /
//! `FormField` `enabled: false` layer above `EditableText`). It blocks
//! the mutating actions (cut, paste) but not copy or selection, matching
//! [`FormFieldState`](super::FormFieldState)'s contract that movement
//! and selection stay available while user edits are refused. Design
//! crates whose disabled fields receive no keyboard dispatch at all
//! (the `Md3Disabled` component, Cupertino's disabled gate) keep that
//! stronger gate at their system entry point.
//!
//! The policy is purely flag-level: whether a selection is currently
//! non-empty (Flutter's collapsed checks) stays with the caller, which
//! asks the state for its selected text.

/// Flag-level copy/cut/paste/select permissions for one text field.
///
/// See the module documentation for the Flutter derivation of every
/// field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors Flutter ToolbarOptions/TextSelectionControls 5-flag capability matrix"
)]
pub struct TextSelectionPolicy {
    /// Copying the selection is allowed (`!masked`).
    pub can_copy: bool,
    /// Cutting the selection is allowed (`!masked && !read_only && !disabled`).
    pub can_cut: bool,
    /// Pasting into the field is allowed (`!read_only && !disabled`).
    pub can_paste: bool,
    /// Select-all is allowed (`!read_only || !masked`).
    pub can_select_all: bool,
    /// Interactive selection in general (`!read_only || !masked`, the
    /// same guard as [`Self::can_select_all`]).
    pub can_select: bool,
}

impl TextSelectionPolicy {
    /// Derives the policy from the three field flags; see the module
    /// documentation for the per-action derivation.
    #[must_use]
    pub const fn new(masked: bool, read_only: bool, disabled: bool) -> Self {
        let selectable = !read_only || !masked;
        Self {
            can_copy: !masked,
            can_cut: !masked && !read_only && !disabled,
            can_paste: !read_only && !disabled,
            can_select_all: selectable,
            can_select: selectable,
        }
    }

    /// The unrestricted policy of a plain editable, unmasked field.
    #[must_use]
    pub const fn unrestricted() -> Self {
        Self::new(false, false, false)
    }
}

/// Derives the [`TextSelectionPolicy`] for the flag triple; the free
/// function form of [`TextSelectionPolicy::new`] for call sites that
/// read better as `selection_policy(masked, read_only, disabled)`.
#[must_use]
pub const fn selection_policy(
    masked: bool,
    read_only: bool,
    disabled: bool,
) -> TextSelectionPolicy {
    TextSelectionPolicy::new(masked, read_only, disabled)
}

#[cfg(test)]
mod tests {
    use super::{TextSelectionPolicy, selection_policy};

    // Flutter `widgets/editable_text.dart:960-981` (default
    // `ToolbarOptions` matrix) and `:2819-2893` (copy/cut/paste guards):
    // read-only may copy and select-all, obscured writable may
    // select-all and paste, read-only + obscured gets nothing.
    #[test]
    fn policy_matrix_matches_flutter_toolbar_defaults() {
        // (masked, read_only, disabled) -> (copy, cut, paste, select_all, select)
        let cases = [
            ((false, false, false), (true, true, true, true, true)),
            ((false, true, false), (true, false, false, true, true)),
            ((true, false, false), (false, false, true, true, true)),
            ((true, true, false), (false, false, false, false, false)),
            ((false, false, true), (true, false, false, true, true)),
            ((false, true, true), (true, false, false, true, true)),
            ((true, false, true), (false, false, false, true, true)),
            ((true, true, true), (false, false, false, false, false)),
        ];
        for ((masked, read_only, disabled), expected) in cases {
            let policy = selection_policy(masked, read_only, disabled);
            assert_eq!(
                (
                    policy.can_copy,
                    policy.can_cut,
                    policy.can_paste,
                    policy.can_select_all,
                    policy.can_select
                ),
                expected,
                "masked={masked} read_only={read_only} disabled={disabled}"
            );
            assert_eq!(
                policy,
                TextSelectionPolicy::new(masked, read_only, disabled)
            );
        }
        assert_eq!(
            TextSelectionPolicy::unrestricted(),
            selection_policy(false, false, false)
        );
    }
}
