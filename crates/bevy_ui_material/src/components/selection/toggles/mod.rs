//! Material Design 3 selection toggles.
//!
//! This module contains the tri-state checkbox, the radio button and radio
//! group, the on/off switch, and the four chip kinds. Every builder follows the
//! same shape: a value type describes the component state, a builder collects
//! configuration, and [`spawn`](Md3Checkbox::spawn) wires the entity into the
//! [`Md3Theme`](crate::foundations::theme::Md3Theme) without requiring a
//! renderer.
//!
//! The semantic events
//! ([`Md3CheckboxChanged`](crate::core::events::Md3CheckboxChanged),
//! [`Md3SelectionChanged`](crate::core::events::Md3SelectionChanged), and
//! [`Md3Toggled`](crate::core::events::Md3Toggled)) are owned by the core
//! event layer. The state types expose
//! small constructors for those events so observers and tests can emit exactly
//! the same payload a backend would emit.

mod checkbox;
mod chip;
mod common;
mod list_tiles;
mod radio;
mod reaction;
mod switch;
pub(crate) mod switch_drag;
mod transition;

pub use checkbox::{Md3Checkbox, Md3CheckboxState, md_checkbox, sync_checkbox_value};
pub use chip::{
    ChipLeading, Md3Chip, Md3ChipBorderOverlay, Md3ChipDeleted, Md3ChipKind, Md3ChipState, md_chip,
};
pub use common::{
    Md3TapTargetSize, RADIO_BORDER_DP, RADIO_DOT_DP, RADIO_DOT_GAP_DP, RADIO_INNER_DP,
    RADIO_OUTER_DP, SELECTION_INDICATOR_DP, SELECTION_TOUCH_TARGET_DP,
};
pub use list_tiles::{
    Md3CheckboxListTile, Md3ListTileControlAffinity, Md3RadioListTile, Md3SwitchListTile,
};
pub use radio::{
    Md3RadioActivation, Md3RadioButton, Md3RadioButtonGroup, Md3RadioButtonState,
    Md3RadioDeselected, Md3RadioGroupState, md_radio_button,
};
pub use switch::{Md3Switch, Md3SwitchState, md_switch};

pub(in crate::components::selection) use checkbox::sync_checkbox_state_system;
pub(in crate::components::selection) use chip::advance_chip_border_transition_system;
pub(in crate::components::selection) use chip::advance_chip_selection_system;
pub(in crate::components::selection) use chip::advance_chip_shadow_suppression_system;
pub(in crate::components::selection) use chip::sync_chip_keyboard_elevation_system;
pub(in crate::components::selection) use chip::sync_chip_state_system;
pub(in crate::components::selection) use radio::sync_radio_group_state_system;
pub(in crate::components::selection) use reaction::advance_toggle_reactions_system;
pub(in crate::components::selection) use switch::sync_switch_state_system;
pub(in crate::components::selection) use transition::advance_selection_transitions_system;
