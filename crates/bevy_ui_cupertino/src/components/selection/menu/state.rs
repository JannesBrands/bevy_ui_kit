//! Menu anchor state: geometry/spring constants, the
//! `CupertinoMenuSelected` event, owner/check-glyph markers, and
//! `CupertinoMenuAnchorState`.

use crate::foundation::motion::SpringScalar;
use crate::foundations::colors::CupertinoDynamicColor;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::prelude::EntityEvent;

// ── Menu anchor geometry ──────────────────────────────────────────────

/// Height of a [`super::CupertinoMenuAnchor`] trigger in logical pixels.
pub const MENU_TRIGGER_HEIGHT_DP: f32 = 44.0;

/// Height of one menu item in logical pixels.
pub const MENU_ITEM_HEIGHT_DP: f32 = 44.0;

/// Line height of a menu item relative to its font size
/// (`_DynamicTypeStyle.body`, `cupertino/menu_anchor.dart:161`).
pub(super) const MENU_ITEM_LINE_HEIGHT: f32 = 22.0 / 17.0;

/// Corner radius of the menu panel (`CupertinoMenuAnchor._kRadius`).
pub const MENU_PANEL_RADIUS_DP: f32 = 13.0;

/// Inner padding of the menu panel in logical pixels.
pub const MENU_PANEL_PADDING_DP: f32 = 4.0;

/// Width of a [`super::CupertinoMenuAnchor`] panel on a phone-width
/// viewport at regular text sizes, in logical pixels.
///
/// Flutter's `_CupertinoMenuWidth.iOS` (`cupertino/menu_anchor.dart:
/// 116-144`, measured on iPhone 16 Pro / iOS 18.5).
pub const MENU_DEFAULT_WIDTH_DP: f32 = 250.0;

/// Width of a menu panel on a tablet-width viewport at regular text
/// sizes, in logical pixels (`_CupertinoMenuWidth.iPadOS`, 262 pt,
/// `cupertino/menu_anchor.dart:116-144`).
pub const MENU_WIDTH_IPAD_DP: f32 = 262.0;

/// Width of a menu panel on a phone-width viewport in large-text mode,
/// in logical pixels (`_CupertinoMenuWidth.iOSAccessible`, 370 pt,
/// `cupertino/menu_anchor.dart:116-144`).
pub const MENU_WIDTH_IOS_ACCESSIBLE_DP: f32 = 370.0;

/// Width of a menu panel on a tablet-width viewport in large-text mode,
/// in logical pixels (`_CupertinoMenuWidth.iPadOSAccessible`, 343 pt,
/// `cupertino/menu_anchor.dart:116-144`).
pub const MENU_WIDTH_IPAD_ACCESSIBLE_DP: f32 = 343.0;

/// Screen width in logical pixels at and above which a viewport counts
/// as tablet-width for menu sizing (`_kTabletWidthThreshold`, 768 pt,
/// `cupertino/menu_anchor.dart:116-144`).
pub const MENU_TABLET_WIDTH_THRESHOLD_DP: f32 = 768.0;

/// Minimum normalized text scale (in units of 1/17 of the 17 pt base)
/// that switches menus to their large-text widths
/// (`_kMinimumNormalizedLargeTextScale`, 11,
/// `cupertino/menu_anchor.dart:90-105`).
pub const MENU_LARGE_TEXT_MIN_NORMALIZED: f32 = 11.0;

/// Padding kept between a menu panel and every viewport edge, in
/// logical pixels (Flutter's `overlayPadding` default `EdgeInsets.all(8)`,
/// `cupertino/menu_anchor.dart`).
pub const MENU_OVERLAY_PADDING_DP: f32 = 8.0;

/// Gap kept between a menu panel and its anchor along the attachment
/// direction, in logical pixels (Flutter's `_kAttachmentOffset`,
/// `Offset(0, 8)`, `cupertino/menu_anchor.dart:1402-1416`).
pub const MENU_ATTACHMENT_OFFSET_DP: f32 = 8.0;

/// Whether `text_scale_factor` reaches Flutter's large-text menu mode.
///
/// The scale normalized against the 17 pt base
/// (`textScaler.scale(17) - 17`, `cupertino/menu_anchor.dart:66-105`)
/// must reach [`MENU_LARGE_TEXT_MIN_NORMALIZED`].
///
/// A non-finite or negative factor sanitises to `1.0` (no large-text
/// mode), mirroring the foundation text-scaler sanitiser and Flutter's
/// `TextScaler.noScaling` normalized `0`.
#[must_use]
pub fn cupertino_menu_large_text_enabled(text_scale_factor: f32) -> bool {
    let factor = if text_scale_factor.is_finite() && text_scale_factor >= 0.0 {
        text_scale_factor
    } else {
        1.0
    };
    factor.mul_add(MENU_FONT_DP, -MENU_FONT_DP) >= MENU_LARGE_TEXT_MIN_NORMALIZED
}

/// Resolves the Flutter menu panel width for a viewport width and
/// text scale.
///
/// Mirrors `_CupertinoMenuWidth.fromScreenWidth`
/// (`cupertino/menu_anchor.dart:116-144`): phone widths (`< 768`) use
/// the iOS widths, tablet widths the iPadOS widths, and large-text
/// mode (see [`cupertino_menu_large_text_enabled`]) the accessible
/// widths.
///
/// An unknown screen width (zero or non-finite, e.g. before the first
/// window/media sync) counts as phone-width, so a menu spawned before
/// its inputs land starts at the iOS width and the size sync corrects it
/// once they arrive.
#[must_use]
pub fn cupertino_menu_width_dp(screen_width_dp: f32, text_scale_factor: f32) -> f32 {
    let large_text = cupertino_menu_large_text_enabled(text_scale_factor);
    let phone = !(screen_width_dp.is_finite() && screen_width_dp >= MENU_TABLET_WIDTH_THRESHOLD_DP);
    match (phone, large_text) {
        (false, false) => MENU_WIDTH_IPAD_DP,
        (false, true) => MENU_WIDTH_IPAD_ACCESSIBLE_DP,
        (true, false) => MENU_DEFAULT_WIDTH_DP,
        (true, true) => MENU_WIDTH_IOS_ACCESSIBLE_DP,
    }
}

/// Font size of menu labels in logical pixels.
///
/// Flutter's menu items force 17 pt
/// (`cupertino/menu_anchor.dart:1963`, `_resolveDefaultTextStyle`), and the
/// ambient trigger style defaults to the same size
/// (`cupertino/text_theme.dart:22`).
pub const MENU_FONT_DP: f32 = 17.0;

/// Letter spacing of menu item labels in logical pixels.
///
/// Item labels are *not* theme-bound in Flutter: they resolve from the
/// fixed `_DynamicTypeStyle.body` table
/// (`cupertino/menu_anchor.dart:157-161,1959-1965`), whose scale-1.0 entry
/// (17 pt) carries `-0.43` tracking. `_resolveDefaultTextStyle` then forces
/// the size to 17 pt but keeps the resolved tracking.
///
/// The trigger, by contrast, inherits the ambient `DefaultTextStyle`
/// (`textTheme.text`, `-0.41`, `cupertino/text_theme.dart:19-26`), so it
/// binds to `theme.text_theme.text` at spawn instead.
pub const MENU_ITEM_LETTER_SPACING_DP: f32 = -0.43;

/// Default menu item text colour.
///
/// Mirrors Flutter's `_kDefaultTextColor`
/// (`cupertino/menu_anchor.dart:1898-1901`): 96 %-alpha black in light
/// appearance and 96 %-alpha white in dark. Items of a disabled menu use
/// `CupertinoColors::SYSTEM_GREY` instead
/// (`cupertino/menu_anchor.dart:1951-1952`, `onPressed == null`).
pub const MENU_ITEM_TEXT_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba(0.0, 0.0, 0.0, 0.96),
    Color::srgba(1.0, 1.0, 1.0, 0.96),
);

/// Idle time after the last type-ahead keystroke before the buffered
/// prefix is discarded, in seconds.
pub const MENU_TYPE_AHEAD_TIMEOUT_SECS: f32 = 0.500;

/// Forward `CupertinoMenuAnchor` spring duration (337 ms, bounce 0.2,
/// iOS 18.5). Converted to mass-1 spring parameters below.
pub const MENU_ANCHOR_FORWARD_DURATION_SECS: f32 = 0.337;

/// Reverse `CupertinoMenuAnchor` spring duration (409 ms, bounce 0).
pub const MENU_ANCHOR_REVERSE_DURATION_SECS: f32 = 0.409;

/// Forward menu-anchor spring stiffness: `4π² / 0.337²` (mass 1).
pub const MENU_ANCHOR_FORWARD_STIFFNESS: f32 = 347.6161;

/// Forward menu-anchor spring damping: `0.8 · 2√347.6161` (bounce 0.2).
pub const MENU_ANCHOR_FORWARD_DAMPING: f32 = 29.8311;

/// Reverse menu-anchor spring stiffness: `4π² / 0.409²` (mass 1).
pub const MENU_ANCHOR_REVERSE_STIFFNESS: f32 = 236.0006;

/// Reverse menu-anchor spring damping: `2√236.0006` (critically damped).
pub const MENU_ANCHOR_REVERSE_DAMPING: f32 = 30.7246;

/// Emitted when a [`super::CupertinoMenuAnchor`] item is selected.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoMenuSelected {
    /// The activated menu item entity.
    pub entity: Entity,
    /// Zero-based index of the item inside the menu.
    pub index: usize,
}

// ── Shared part markers ────────────────────────────────────────────────

// ── CupertinoMenuAnchor ──────────────────────────────────────────────

/// Owner of a menu trigger or item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoMenuOwner(pub Entity);

/// Checkmark glyph of a menu item.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoMenuCheckGlyph(pub usize);

/// Runtime state of a [`super::CupertinoMenuAnchor`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "open/disabled/closing plus the consume-outside-taps gate are independent public state flags mirroring Flutter's controller surface"
)]
pub struct CupertinoMenuAnchorState {
    /// Whether the popover is open (or opening). `false` while the reverse
    /// spring runs means "closing": the portal stays mounted until the
    /// spring settles at zero.
    pub open: bool,
    /// Index of the last selected item.
    pub selected_index: Option<usize>,
    /// Whether the anchor ignores input.
    pub disabled: bool,
    /// Index of the active menu item: the row holding keyboard focus
    /// (mirrored from native focus changes by the anchor sync since
    /// WP-25-7/F-11) or the last row pressed/swiped/type-aheaded to;
    /// `None` until the menu first opens or an item is interacted with.
    pub active_index: Option<usize>,
    /// Number of items.
    pub item_count: usize,
    /// Lower-cased type-ahead prefix typed on the focused item, cleared
    /// after [`MENU_TYPE_AHEAD_TIMEOUT_SECS`] without a character key.
    pub type_ahead_buffer: String,
    /// Seconds since the last type-ahead character keystroke.
    pub type_ahead_secs: f32,
    /// The overlay portal (inset-0 scrim) entity, mounted under `host`.
    pub portal: Option<Entity>,
    /// The overlay host entity the scrim portal is mounted under
    /// (Flutter's overlay; the viewport the panel placement and the
    /// panel max-height clamp resolve against).
    pub host: Option<Entity>,
    /// The menu panel entity scaled/faded by the spring.
    pub panel: Option<Entity>,
    /// Authored panel width from the builder's `width(...)` call, when
    /// it was a finite positive extent. `None` means the width resolves
    /// dynamically from the viewport width and text scale
    /// ([`cupertino_menu_width_dp`], Flutter's
    /// `_CupertinoMenuWidth.fromScreenWidth`); the size sync re-resolves
    /// it whenever those inputs change.
    pub authored_width_dp: Option<f32>,
    /// Whether a tap outside the panel that dismisses the menu is
    /// consumed instead of also reaching the widgets underneath
    /// (Flutter's `consumeOutsideTaps`, default `false`,
    /// `cupertino/menu_anchor.dart:384-393`).
    pub consume_outside_taps: bool,
    /// Viewport padding kept around the panel in logical pixels
    /// (Flutter's `overlayPadding`); feeds both the panel placement
    /// and its viewport-derived max height.
    pub overlay_padding_dp: f32,
    /// Spring driving the open progress (`0.0` closed, `1.0` open).
    ///
    /// Forward (337 ms, bounce 0.2): stiffness
    /// [`MENU_ANCHOR_FORWARD_STIFFNESS`], damping
    /// [`MENU_ANCHOR_FORWARD_DAMPING`]. Reverse (409 ms, critically
    /// damped): [`MENU_ANCHOR_REVERSE_STIFFNESS`] /
    /// [`MENU_ANCHOR_REVERSE_DAMPING`]. Parameters are swapped on every
    /// direction change, value and velocity carried over.
    pub progress: SpringScalar,
    /// `true` while the reverse spring is closing the menu (portal still
    /// mounted).
    pub closing: bool,
}

impl CupertinoMenuAnchorState {
    /// Creates a closed anchor state.
    #[must_use]
    pub fn new(item_count: usize, selected_index: Option<usize>) -> Self {
        Self {
            open: false,
            selected_index,
            disabled: false,
            active_index: None,
            item_count,
            type_ahead_buffer: String::new(),
            type_ahead_secs: 0.0,
            portal: None,
            host: None,
            panel: None,
            authored_width_dp: None,
            consume_outside_taps: false,
            overlay_padding_dp: MENU_OVERLAY_PADDING_DP,
            progress: SpringScalar::new(0.0)
                .with_params(MENU_ANCHOR_REVERSE_STIFFNESS, MENU_ANCHOR_REVERSE_DAMPING),
            closing: false,
        }
    }

    /// Sets the open state and reports whether it changed.
    ///
    /// Opening swaps in the forward spring (with Flutter's initial
    /// velocity `0.5` from rest) and targets `1.0`; closing swaps in the
    /// reverse spring and targets `0.0`, leaving the portal mounted until
    /// the step system sees the spring settled.
    #[must_use]
    pub fn set_open(&mut self, open: bool) -> bool {
        if self.open == open && (open || !self.closing) {
            return false;
        }
        let was_settled_closed = self.progress.value == 0.0 && self.progress.velocity == 0.0;
        self.open = open;
        if open {
            self.closing = false;
            self.progress.stiffness = MENU_ANCHOR_FORWARD_STIFFNESS;
            self.progress.damping = MENU_ANCHOR_FORWARD_DAMPING;
            if was_settled_closed {
                self.progress.velocity = 0.5;
            }
            self.progress.set_target(1.0);
        } else {
            self.closing = self.progress.value > 0.0;
            self.progress.stiffness = MENU_ANCHOR_REVERSE_STIFFNESS;
            self.progress.damping = MENU_ANCHOR_REVERSE_DAMPING;
            self.progress.set_target(0.0);
            self.clear_type_ahead();
        }
        true
    }

    /// Toggles the popover and returns the new state.
    #[must_use]
    pub fn toggle(&mut self) -> bool {
        let _ = self.set_open(!self.open);
        self.open
    }

    /// Returns `true` when the close spring finished and the portal may be
    /// hidden.
    #[must_use]
    pub fn is_close_settled(&self) -> bool {
        !self.open && !self.closing && self.progress.value <= 0.0
    }

    /// Advances the open/close spring and reports whether it changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        // The analytic stepper is exact for any dt, so the reverse
        // spring (stiffness 236) settles cleanly instead of ringing
        // around zero.
        let changed = self.progress.step(dt_secs, reduced_motion);
        if !self.open && self.closing && self.progress.is_settled() {
            self.progress.value = 0.0;
            self.progress.velocity = 0.0;
            self.closing = false;
            return true;
        }
        changed
    }

    /// Clears the type-ahead buffer and its idle clock.
    pub fn clear_type_ahead(&mut self) {
        self.type_ahead_buffer.clear();
        self.type_ahead_secs = 0.0;
    }

    /// Advances the type-ahead idle clock by `dt_secs`, discarding the
    /// buffered prefix once it reaches
    /// [`MENU_TYPE_AHEAD_TIMEOUT_SECS`] without a character key.
    pub fn expire_type_ahead(&mut self, dt_secs: f32) {
        if self.type_ahead_buffer.is_empty() {
            self.type_ahead_secs = 0.0;
            return;
        }
        if dt_secs.is_finite() && dt_secs > 0.0 {
            self.type_ahead_secs += dt_secs;
        }
        if self.type_ahead_secs >= MENU_TYPE_AHEAD_TIMEOUT_SECS {
            self.clear_type_ahead();
        }
    }

    /// Snaps the spring to a settled end state (used when the portal is
    /// hidden externally, bypassing the animated close).
    pub fn snap_to(&mut self, open: bool) {
        self.open = open;
        if !open {
            self.clear_type_ahead();
        }
        self.closing = false;
        self.progress.value = f32::from(u8::from(open));
        self.progress.target = self.progress.value;
        self.progress.velocity = 0.0;
    }
}

impl Default for CupertinoMenuAnchorState {
    fn default() -> Self {
        Self::new(0, None)
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        clippy::float_cmp_const,
        reason = "the width table selects exact Flutter constants per input quadrant"
    )]
    use super::{
        MENU_DEFAULT_WIDTH_DP, MENU_WIDTH_IOS_ACCESSIBLE_DP, MENU_WIDTH_IPAD_ACCESSIBLE_DP,
        MENU_WIDTH_IPAD_DP, cupertino_menu_large_text_enabled, cupertino_menu_width_dp,
    };

    #[test]
    fn menu_width_matches_flutter_screen_and_large_text_table() {
        // `_CupertinoMenuWidth.fromScreenWidth` (`menu_anchor.dart:116-144`):
        // 768pt splits phone/tablet; large text starts at normalized 11
        // (factor 28/17).
        assert_eq!(cupertino_menu_width_dp(390.0, 1.0), MENU_DEFAULT_WIDTH_DP);
        assert_eq!(
            cupertino_menu_width_dp(390.0, 28.0 / 17.0),
            MENU_WIDTH_IOS_ACCESSIBLE_DP
        );
        assert_eq!(cupertino_menu_width_dp(390.0, 1.6), MENU_DEFAULT_WIDTH_DP);
        assert_eq!(cupertino_menu_width_dp(768.0, 1.0), MENU_WIDTH_IPAD_DP);
        assert_eq!(cupertino_menu_width_dp(1024.0, 1.0), MENU_WIDTH_IPAD_DP);
        assert_eq!(
            cupertino_menu_width_dp(1024.0, 2.0),
            MENU_WIDTH_IPAD_ACCESSIBLE_DP
        );
        // Unknown inputs fall back to the phone/regular quadrant.
        assert_eq!(cupertino_menu_width_dp(0.0, 1.0), MENU_DEFAULT_WIDTH_DP);
        assert_eq!(
            cupertino_menu_width_dp(f32::NAN, f32::NAN),
            MENU_DEFAULT_WIDTH_DP
        );
    }

    #[test]
    fn menu_large_text_threshold_is_normalized_scale_11() {
        assert!(!cupertino_menu_large_text_enabled(1.0));
        assert!(!cupertino_menu_large_text_enabled(1.6));
        assert!(cupertino_menu_large_text_enabled(28.0 / 17.0));
        assert!(cupertino_menu_large_text_enabled(2.0));
        assert!(!cupertino_menu_large_text_enabled(f32::NAN));
        assert!(!cupertino_menu_large_text_enabled(-3.0));
    }
}
