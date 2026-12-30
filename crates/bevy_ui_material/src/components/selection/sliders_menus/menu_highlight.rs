//! Popup-row highlight repaint and menu row-height setters
//! (md-inputs WP-8/T08, T23).
//!
//! Split out of `menu.rs` so the spawn/transition module stays under
//! the workspace LOC limit; the repaint is a separate system because
//! the panel query in `sync_menu_display_system` already owns
//! `BackgroundColor` mutably.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu::Md3Menu;
use super::menu_state::{
    Md3MenuAnchor, Md3MenuItemIndex, Md3MenuKind, Md3MenuState, Md3MenuTransition,
};
use crate::core::interaction::Md3InteractionState;
use crate::effects::ripple::Md3RippleState;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Has;
use bevy::ecs::system::Query;
use bevy::ui::BackgroundColor;

/// Repaints popup-row highlight and state-layer fills (md-inputs
/// WP-8/T08).
///
/// A popup row paints the `onSurface` 12 % fill
/// (`dropdown_menu.dart:943,970-975`) when it is the selected or
/// `initialValue` row, carries its own selected flag, or is the transient
/// search highlight (`Md3MenuState::highlighted_index`, set by
/// `DropdownMenu` search). On top of that fill the row paints its
/// interaction state layer like Flutter's row widgets: pressed
/// (`MenuItemButton` overlay 10 % plus splash, nominal 12 %;
/// `menu_defaults_m3.g.dart:140-151`) wins over the highlight, hover
/// (8 % for `MenuItemButton`, 4 % for a plain-`InkWell` popup item)
/// over the focus layer (10 % / 12 %). Rows carrying the ripple
/// runtime paint those state layers through their stacked channels
/// instead; this system then keeps only the selected-row fill.
///
/// Splitting the row repaint out of `sync_menu_display_system`
/// keeps both queries conflict-free and lets a highlight change on a
/// settled, open panel repaint in the same frame. Disabled rows and inline
/// (non-popup) previews never paint a fill.
pub(crate) fn sync_menu_highlight_system(
    menus: Query<(&Md3MenuState, &Md3MenuTransition, &Children)>,
    mut rows: Query<(
        &Md3MenuItemIndex,
        &mut BackgroundColor,
        Option<&Md3InteractionState>,
        Has<Md3RippleState>,
    )>,
) {
    for (state, transition, children) in &menus {
        let popup_anchor = matches!(
            state.anchor,
            Md3MenuAnchor::Entity(_) | Md3MenuAnchor::Cursor(_)
        );
        let base_highlight = state.selected_index.or(state.initial_selected_index);
        let highlighted_index = state.highlighted_index;
        let highlight_color = transition.highlight_color;
        let hover_color = transition.hover_color;
        let pressed_color = transition.pressed_color;
        let focused_color = transition.focused_color;
        let child_entities: Vec<Entity> = children.iter().copied().collect();
        for child in child_entities {
            let Ok((index_marker, mut background, interaction, has_ripple)) = rows.get_mut(child)
            else {
                continue;
            };
            let index = index_marker.0;
            let highlighted = popup_anchor
                && !interaction.is_some_and(|row_state| row_state.disabled)
                && (interaction.is_some_and(|row_state| row_state.selected)
                    || base_highlight == Some(index)
                    || highlighted_index == Some(index));
            let desired =
                if !popup_anchor || interaction.is_some_and(|row_state| row_state.disabled) {
                    Color::NONE
                } else if has_ripple {
                    // Rows on the ripple runtime paint hover/pressed/focus
                    // through the stacked channels (and the expanding
                    // splash over them); this flat fill keeps only the
                    // selected-row background, exactly like Flutter's
                    // `Ink` under the dropdown entry's InkWell
                    // (`dropdown.dart:234-239`) and the dropdown-menu
                    // focused-entry background (`dropdown_menu.dart:970-975`).
                    // A popup row's transient highlight is the stacked
                    // focus channel's job (a popup item's selected-row
                    // `ColoredBox` stays, `popup_menu.dart:742`); painting
                    // the flat fill under the disc would double-count it.
                    let keep_fill = highlighted
                        && (matches!(
                            transition.kind,
                            Md3MenuKind::Dropdown | Md3MenuKind::DropdownMenu
                        ) || interaction.is_some_and(|row_state| row_state.selected));
                    if keep_fill {
                        highlight_color
                    } else {
                        Color::NONE
                    }
                } else if interaction.is_some_and(|row_state| row_state.pressed) {
                    pressed_color
                } else if highlighted {
                    highlight_color
                } else if interaction.is_some_and(|row_state| row_state.hovered) {
                    hover_color
                } else if transition.kind != Md3MenuKind::PopupMenu
                    && interaction.is_some_and(|row_state| row_state.focused)
                {
                    // Popup rows are plain InkWells whose first row takes
                    // native menu focus on open without painting Flutter's
                    // focus colour; anchored `MenuItemButton` rows paint
                    // their focused overlay.
                    focused_color
                } else {
                    Color::NONE
                };
            if background.0 != desired {
                background.0 = desired;
            }
        }
    }
}

impl Md3Menu {
    /// Sets the row height in logical pixels (md-inputs WP-8/T23).
    ///
    /// `DropdownButton.itemHeight` forwards here, as does the 24 dp dense row
    /// height (`dropdown.dart:37`). A non-positive or non-finite value selects
    /// content-sized rows, like [`Self::item_height_option`] with `None`.
    #[must_use]
    pub const fn item_height(self, height_dp: f32) -> Self {
        self.item_height_option(Some(height_dp))
    }

    /// Sets the row height from an option (md-inputs WP-8/T23).
    ///
    /// `Some(height)` fixes every row's `min_height`, `None` sizes rows to
    /// their content (`itemHeight == null`, `dropdown.dart:1231-1242`). Any
    /// other menu keeps the 48 dp default when neither setter is called.
    #[must_use]
    pub const fn item_height_option(mut self, height_dp: Option<f32>) -> Self {
        match height_dp {
            Some(height) if height.is_finite() && height > 0.0 => {
                self.state.item_height = Some(height);
                self.state.item_height_auto = false;
            }
            _ => {
                self.state.item_height = None;
                self.state.item_height_auto = true;
            }
        }
        self
    }
}
