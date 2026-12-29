//! Radio state: geometry constants, the `CupertinoRadioChanged` event,
//! `CupertinoRadioState`, and the owned `RadioMember` sync snapshot.

use super::super::shared::{TOGGLEABLE_ANIMATION_SECS, pressed_overlay_color};
use crate::foundation::motion::{EasingCurve, TimedCurve};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::EntityEvent;

/// Edge length of a [`super::CupertinoRadio`] in logical pixels (`_size`).
pub const RADIO_SIZE_DP: f32 = 18.0;

/// Radius of the visible radio circle in logical pixels (`_kOuterRadius`).
///
/// The circle is centred inside the 18 dp widget, like Flutter's paint.
pub const RADIO_OUTER_RADIUS_DP: f32 = 7.0;

/// Diameter of the visible radio circle in logical pixels.
pub const RADIO_OUTER_DIAMETER_DP: f32 = 2.0 * RADIO_OUTER_RADIUS_DP;

/// Stroke width of the focused radio ring in logical pixels
/// (`_kFocusOutlineStrokeWidth`, `radio.dart:53`).
///
/// Flutter strokes the circle at `_kOuterRadius + width / 2`
/// (`radio.dart:600-606`), so the bevy outline band starts at the
/// ring edge (offset 0.0).
pub const RADIO_FOCUS_HALO_STROKE_WIDTH_DP: f32 = 3.0;

/// Border width of the radio ring in logical pixels. Flutter strokes
/// the ring at 0.3 (`_kBorderOutlineStrokeWidth`, `radio.dart:58`);
/// Bevy's inside node border approximates it at 0.5.
pub const RADIO_BORDER_DP: f32 = 0.5;

/// Diameter of the filled radio dot in logical pixels
/// (`2 * _kInnerRadius` = 2 * 2.975, fixed — no growth animation).
pub const RADIO_DOT_DP: f32 = 5.95;

/// Default outer (selected ring) colour (`_kDefaultOuterColor`,
/// `radio.dart:47-50`): active blue light, `(50, 100, 215)` dark.
pub const RADIO_DEFAULT_ACTIVE_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 122, 255, 255),
    Color::srgba_u8(50, 100, 215, 255),
);

/// Default inner (dot) colour (`_kDefaultInnerColor`, `radio.dart:42-45`):
/// white light, `(222, 232, 248)` dark.
pub const RADIO_DEFAULT_FILL_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(255, 255, 255, 255),
    Color::srgba_u8(222, 232, 248, 255),
);

/// Default ring border colour (`_kDefaultBorderColor`, `radio.dart:38-41`):
/// `(209, 209, 214)` light, black at alpha 64 dark.
pub const RADIO_DEFAULT_BORDER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(209, 209, 214, 255),
    Color::srgba_u8(0, 0, 0, 64),
);

/// Disabled ring border colour (`_kDisabledBorderColor`,
/// `radio.dart:34-37`): black at alpha 64 in both appearances.
pub const RADIO_DISABLED_BORDER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(Color::srgba_u8(0, 0, 0, 64), Color::srgba_u8(0, 0, 0, 64));

/// Disabled inner (dot) colour (`_kDisabledInnerColor`,
/// `radio.dart:30-33`): black/white at alpha 64 by appearance.
pub const RADIO_DISABLED_FILL_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 0, 0, 64),
    Color::srgba_u8(255, 255, 255, 64),
);

/// Opacity of the pressed overlay (`_kPressedOverlayOpacity`).
pub const RADIO_PRESSED_OVERLAY_OPACITY: f32 = 0.15;

/// Font size of the `macOS` checkmark-style radio glyph in logical pixels.
pub const RADIO_CHECKMARK_DP: f32 = 13.0;

/// Emitted when a [`super::CupertinoRadio`] becomes selected.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoRadioChanged {
    /// The radio entity.
    pub entity: Entity,
    /// The application-defined option value.
    pub value: u32,
}

// ── CupertinoRadio ────────────────────────────────────────────────────

/// Runtime state of a [`super::CupertinoRadio`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "state flags mirror Flutter's independent radio properties"
)]
pub struct CupertinoRadioState {
    /// Application-defined option value.
    pub value: u32,
    /// Whether this option is selected.
    pub selected: bool,
    /// Whether the radio ignores input.
    pub disabled: bool,
    /// Whether the `macOS` checkmark style replaces the dot.
    pub use_checkmark_style: bool,
    /// Ring (outer circle) colour when selected (Flutter's
    /// `activeColor`).
    pub active_color: CupertinoDynamicColor,
    /// Ring colour when unselected (Flutter's `inactiveColor`).
    pub inactive_color: CupertinoDynamicColor,
    /// Inner dot colour when selected (Flutter's `fillColor`).
    pub fill_color: CupertinoDynamicColor,
    /// Whether activating the already-selected radio clears the group
    /// selection (Flutter's `toggleable`, `radio.dart:183-224`).
    pub toggleable: bool,
    /// Whether the pointer is currently held on the radio (pressed
    /// overlay paints while held, see
    /// [`Self::pressed_overlay_active`]).
    pub pressed: bool,
    /// Concrete pressed-overlay colour for the current theme
    /// brightness (Flutter picks black only for an explicit light
    /// theme brightness, white otherwise — see the shared
    /// `pressed_overlay_color` helper). Captured from the theme at
    /// spawn and refreshed by the step system.
    pub pressed_overlay_color: CupertinoDynamicColor,
    /// Animated selection progress (`0.0` unselected, `1.0` selected),
    /// 200 ms `easeIn` forward / `easeOut` reverse like `ToggleableStateMixin`.
    /// Retained for hosts reading the animation; the paint is binary.
    pub progress: TimedCurve,
}

impl CupertinoRadioState {
    /// Creates an unselected radio for `value`.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self {
            value,
            selected: false,
            disabled: false,
            use_checkmark_style: false,
            active_color: RADIO_DEFAULT_ACTIVE_COLOR,
            inactive_color: CupertinoColors::WHITE,
            fill_color: RADIO_DEFAULT_FILL_COLOR,
            toggleable: false,
            pressed: false,
            pressed_overlay_color: pressed_overlay_color(None),
            progress: TimedCurve {
                from: 0.0,
                to: 0.0,
                elapsed_secs: 0.0,
                duration_secs: TOGGLEABLE_ANIMATION_SECS,
                full_duration_secs: TOGGLEABLE_ANIMATION_SECS,
                curve: EasingCurve::EaseOut,
                completed: true,
            },
        }
    }

    /// Sets the selected state, retargeting the animation, and reports
    /// whether it changed.
    ///
    /// This is a programmatic write: the radio sync system propagates it to
    /// the owning [`super::CupertinoRadioGroupState`] and the sibling members
    /// (deselecting them) on the next frame, without emitting
    /// [`CupertinoRadioChanged`].
    pub fn set_selected(&mut self, selected: bool) -> bool {
        if self.selected == selected {
            return false;
        }
        self.selected = selected;
        let target = f32::from(u8::from(selected));
        self.progress.set_target(target);
        self.progress.curve = if selected {
            EasingCurve::EaseIn
        } else {
            EasingCurve::EaseOut
        };
        true
    }

    /// Whether the pressed overlay paints.
    ///
    /// Flutter's lone tap recognizer wins its arena by default as
    /// soon as the arena closes on pointer down
    /// (`gestures/arena.dart` `_tryToResolveArena` schedules
    /// `_resolveByDefault` for a single-member arena), so
    /// `onTapDown` sets `downPosition` immediately — no
    /// `kPressTimeout` wait (that deadline only gates recognizers
    /// competing with others, like the switch's tap/drag trio).
    #[must_use]
    pub const fn pressed_overlay_active(&self) -> bool {
        self.pressed
    }

    /// Advances the 200 ms selection animation and reports whether
    /// it changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.progress.step(dt_secs, reduced_motion)
    }

    /// Builds the semantic change event.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity) -> CupertinoRadioChanged {
        CupertinoRadioChanged {
            entity,
            value: self.value,
        }
    }
}

impl Default for CupertinoRadioState {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Owned snapshot of one group member for a sync pass.
#[derive(Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "snapshot of independent Bevy component presence flags read in one pass"
)]
pub(in crate::components::selection) struct RadioMember {
    pub(super) entity: Entity,
    pub(super) value: u32,
    pub(super) selected: bool,
    pub(super) disabled: bool,
    pub(super) checked: bool,
    pub(super) ui_radio_button: bool,
    pub(super) tab_index: Option<TabIndex>,
    /// Ring colour when selected, kept for the runtime halo basis refresh.
    pub(super) active_color: CupertinoDynamicColor,
    /// The `RadioRing` part carrying the focus halo (CUP-21), when
    /// the member was spawned with its visual parts.
    pub(super) ring: Option<Entity>,
    /// Whether the ring currently carries the halo marker.
    pub(super) has_halo: bool,
    /// The ring's current halo basis, for the runtime refresh.
    pub(super) halo_basis: Option<crate::foundations::theme::CupertinoFocusHaloColor>,
    pub(super) has_interaction_disabled: bool,
    pub(super) opacity: Option<f32>,
}
