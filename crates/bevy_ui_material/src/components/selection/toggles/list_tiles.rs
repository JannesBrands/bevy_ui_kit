//! List tiles embedding a selection control.

use super::checkbox::Md3Checkbox;
use super::common::{
    LIST_TILE_CONTROL_SLOT_DP, LIST_TILE_SWITCH_SLOT_DP, bool_toggled, checkbox_toggled,
    disabled_content_color,
};
use super::radio::Md3RadioButton;
use super::switch::Md3Switch;
use crate::components::containment::directional_padding;
use crate::components::containment::lists::{
    LIST_ITEM_END_PADDING_DP, LIST_ITEM_MIN_LEADING_WIDTH_DP, LIST_ITEM_MIN_TRAILING_RESERVE_DP,
    LIST_ITEM_SLOT_GAP_DP, LIST_ITEM_START_PADDING_DP, Md3ListItemLines,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3A11yToggled, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::core::events::{Activate, Md3CheckboxValue};
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, Justify, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, FlexDirection, InteractionDisabled, JustifyContent, Node, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;

/// Placement of a selection control inside a Material Design 3 list tile.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ListTileControlAffinity {
    /// The Flutter platform default: a checkbox or switch trails its text, a
    /// radio button leads it (`checkbox_list_tile.dart:594-597`,
    /// `radio_list_tile.dart:718-722`).
    #[default]
    Platform,
    /// The control is placed before the title.
    Leading,
    /// The control is placed after the title.
    Trailing,
}

/// Control entity of an interactive selection list tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3ListTileControl {
    pub(super) control: Entity,
}

/// Spawns the shared interactive row of a Material Design 3 selection list
/// tile.
///
/// The title/subtitle column is spawned separately so the caller can place the
/// control before or after it, matching Flutter's `ListTile.leading` and
/// `ListTile.trailing` slots.
pub(super) fn spawn_selection_list_tile_row(
    commands: &mut Commands,
    parent: Entity,
    title: &str,
    subtitle: Option<&str>,
    role: Md3A11yRole,
    toggled: Option<Md3A11yToggled>,
    selected: bool,
    disabled: bool,
    dense: bool,
    theme: &Md3Theme,
) -> Entity {
    let mut a11y = Md3A11yMeta::new(role).with_label(title);
    if let Some(toggled) = toggled {
        a11y = a11y.with_toggled(toggled);
    }
    if selected {
        a11y = a11y.with_selected();
    }
    if disabled {
        a11y = a11y.with_disabled();
    }

    // Heights come from the shared list-tile tier table (Flutter:
    // 56/72 dp, dense 48/64 dp for one/two lines, `list_tile.dart:1497-1499`);
    // the tier is a minimum so taller content can still grow the row.
    let lines = if subtitle.is_some() {
        Md3ListItemLines::TwoLine
    } else {
        Md3ListItemLines::OneLine
    };
    let min_height_dp = if dense {
        lines.dense_height_dp()
    } else {
        lines.height_dp()
    };
    // Directional padding (start 16 / end 24, `list_tile.dart:1819`) and a
    // reversed row in RTL so leading/trailing mirror (`list_tile.dart:1668-1685`).
    let flex_direction = if theme.direction.is_rtl() {
        FlexDirection::RowReverse
    } else {
        FlexDirection::Row
    };

    let row = commands
        .spawn((
            bevy_ui_foundation::TapSlopGuard,
            UiWidgetButton,
            PickingInteraction::default(),
            Md3TouchGestureState::default(),
            Md3InteractionState {
                disabled,
                selected,
                ..Md3InteractionState::new()
            },
            a11y,
            ChildOf(parent),
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(min_height_dp),
                flex_direction,
                padding: directional_padding(
                    theme.direction,
                    LIST_ITEM_START_PADDING_DP,
                    0.0,
                    LIST_ITEM_END_PADDING_DP,
                    0.0,
                ),
                column_gap: Val::Px(LIST_ITEM_SLOT_GAP_DP),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
        ))
        .id();
    // Disabled rows are not tab stops and carry no focus ring (the row is the
    // tile's single tab stop; the embedded control excludes focus).
    if !disabled {
        commands
            .entity(row)
            .insert((TabIndex(0), Md3FocusRing::new()));
    }
    commands.entity(row).observe(track_md3_pointer_press);
    commands.entity(row).observe(track_md3_pointer_move);
    if disabled {
        commands
            .entity(row)
            .insert((InteractionDisabled, Md3Disabled));
    }
    row
}

/// Spawns the leading/trailing slot that holds an embedded selection control.
///
/// Flutter's `ListTile` reserves `max(minLeadingWidth, leading.size.width)`
/// (`list_tile.dart:1597-1599`). A checkbox or radio tile uses
/// `MaterialTapTargetSize.shrinkWrap` and therefore reserves the 40 dp
/// minimum, while `SwitchListTile` keeps the 60 x 48 dp switch box
/// (`switch_list_tile.dart:608-612`).
///
/// Reserving the same slot here keeps the title at Flutter's x position and
/// centres the control inside the slot.
pub(super) fn spawn_list_tile_control_slot(
    commands: &mut Commands,
    row: Entity,
    width_dp: f32,
) -> Entity {
    commands
        .spawn((
            Pickable::IGNORE,
            ChildOf(row),
            Node {
                width: Val::Px(width_dp),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
        ))
        .id()
}

/// Spawns the title/subtitle column of a selection list tile.
pub(super) fn spawn_selection_list_tile_text(
    commands: &mut Commands,
    row: Entity,
    theme: &Md3Theme,
    title: &str,
    subtitle: Option<&str>,
    selected: bool,
    disabled: bool,
) -> Entity {
    let scheme = theme.color_scheme();
    // Selected text uses the list tile's `selectedColor`, which the Flutter
    // selection tiles resolve to `colorScheme.secondary`
    // (`checkbox_list_tile.dart:602-606`, `switch_list_tile.dart:647-651`).
    let title_token = if selected {
        SemanticToken::Secondary
    } else {
        SemanticToken::OnSurface
    };
    let subtitle_token = if selected {
        SemanticToken::Secondary
    } else {
        SemanticToken::OnSurfaceVariant
    };
    let title_color = if disabled {
        disabled_content_color(&scheme)
    } else {
        scheme.color(title_token)
    };
    let subtitle_color = if disabled {
        disabled_content_color(&scheme)
    } else {
        scheme.color(subtitle_token)
    };

    let text_column = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(row),
        ))
        .id();

    let title_entity = commands
        .spawn((
            Text::new(title),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(16.0)),
                ..TextFont::default()
            },
            TextColor(title_color),
            Pickable::IGNORE,
            ChildOf(text_column),
        ))
        .id();
    if !disabled {
        commands
            .entity(title_entity)
            .insert(ThemeTextColor::new(title_token));
    }
    if let Some(subtitle) = subtitle {
        let subtitle_entity = commands
            .spawn((
                Text::new(subtitle),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(14.0)),
                    ..TextFont::default()
                },
                TextColor(subtitle_color),
                Pickable::IGNORE,
                ChildOf(text_column),
            ))
            .id();
        if !disabled {
            commands
                .entity(subtitle_entity)
                .insert(ThemeTextColor::new(subtitle_token));
        }
    }

    text_column
}

/// Resolves the control side for a tile kind whose Flutter default may lead.
pub(super) const fn list_tile_control_is_leading(
    affinity: Md3ListTileControlAffinity,
    platform_leads: bool,
) -> bool {
    match affinity {
        Md3ListTileControlAffinity::Platform => platform_leads,
        Md3ListTileControlAffinity::Leading => true,
        Md3ListTileControlAffinity::Trailing => false,
    }
}

/// Re-emits a list tile activation on its embedded selection control.
pub(super) fn on_list_tile_activated(
    activate: On<Activate>,
    tiles: Query<&Md3ListTileControl>,
    mut commands: Commands,
) {
    let Ok(tile) = tiles.get(activate.entity) else {
        return;
    };
    commands.trigger(Activate {
        entity: tile.control,
    });
}

/// Resolved `secondary` slot content of a selection list tile.
///
/// Flutter places the `secondary` widget on the opposite side of the
/// control (`checkbox_list_tile.dart:595-596`, `switch_list_tile.dart:640-641`,
/// `radio_list_tile.dart:720-721`); the builder mirrors that with one
/// source per tile, resolved entity first, then icon glyph, then text.
enum Md3ListTileSecondary {
    /// Pre-spawned host subtree, reparented into the slot at spawn.
    Entity(Entity),
    /// Material Symbols icon glyph.
    Icon(Md3IconId),
    /// Plain slot text in `labelSmall`.
    Text(String),
}

/// Resolves a tile's single secondary source: entity over icon over text.
fn resolve_list_tile_secondary(
    entity: Option<Entity>,
    icon: Option<Md3IconId>,
    text: Option<String>,
) -> Option<Md3ListTileSecondary> {
    entity
        .map(Md3ListTileSecondary::Entity)
        .or_else(|| icon.map(Md3ListTileSecondary::Icon))
        .or_else(|| text.map(Md3ListTileSecondary::Text))
}

/// Spawns the `secondary` slot opposite the control.
///
/// `leading_side` names the slot's side in reading order. A leading secondary
/// reserves the 24 dp `minLeadingWidth` floor (`list_tile.dart:1820,1597-1599`);
/// a trailing one reserves the 32 dp trailing floor minus the row gap
/// (`list_tile.dart:1601-1603`).
///
/// Text paints in `labelSmall` and icons as 24 dp glyphs, both in
/// `onSurfaceVariant` (the M3 slot defaults, `list_tile.dart:1840,1846`),
/// dimmed to the disabled content colour on disabled tiles.
fn spawn_list_tile_secondary(
    commands: &mut Commands,
    row: Entity,
    theme: &Md3Theme,
    secondary: Md3ListTileSecondary,
    leading_side: bool,
    disabled: bool,
) {
    let min_width_dp = if leading_side {
        LIST_ITEM_MIN_LEADING_WIDTH_DP
    } else {
        (LIST_ITEM_MIN_TRAILING_RESERVE_DP - LIST_ITEM_SLOT_GAP_DP).max(0.0)
    };
    let slot = commands
        .spawn((
            Pickable::IGNORE,
            ChildOf(row),
            Node {
                min_width: Val::Px(min_width_dp),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
        ))
        .id();

    let scheme = theme.color_scheme();
    let color = if disabled {
        disabled_content_color(&scheme)
    } else {
        scheme.color(SemanticToken::OnSurfaceVariant)
    };
    match secondary {
        Md3ListTileSecondary::Text(text) => {
            let entity = commands
                .spawn((
                    Text::new(text),
                    TextFont {
                        font_size: FontSize::Px(
                            theme.scaled_sp(TypeScaleToken::LabelSmall.style().size_sp),
                        ),
                        ..TextFont::default()
                    },
                    TextColor(color),
                    Pickable::IGNORE,
                    ChildOf(slot),
                ))
                .id();
            if !disabled {
                commands
                    .entity(entity)
                    .insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
            }
        }
        Md3ListTileSecondary::Icon(icon) => {
            let entity = commands
                .spawn((
                    Md3ButtonIcon { icon: icon.clone() },
                    Text::new(material_symbol_glyph(&icon)),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                        ..TextFont::default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(color),
                    Pickable::IGNORE,
                    ChildOf(slot),
                ))
                .id();
            if !disabled {
                commands
                    .entity(entity)
                    .insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
            }
        }
        Md3ListTileSecondary::Entity(entity) => {
            commands.entity(entity).insert(ChildOf(slot));
        }
    }
}

/// Spawns the embedded control and title text of a list tile in affinity
/// order, then wires the row as the single interactive tab stop.
///
/// `spawn_control` receives the reserved slot entity; the spawn order (control
/// before text when leading, text before control when trailing) and the final
/// `ExcludeFocus` wiring match the three Flutter list tiles.
fn spawn_list_tile_control(
    commands: &mut Commands,
    row: Entity,
    theme: &Md3Theme,
    title: &str,
    subtitle: Option<&str>,
    selected: bool,
    disabled: bool,
    slot_dp: f32,
    leading: bool,
    secondary: Option<Md3ListTileSecondary>,
    spawn_control: impl FnOnce(&mut Commands, Entity, &Md3Theme) -> Entity,
) {
    let control = if leading {
        let slot = spawn_list_tile_control_slot(commands, row, slot_dp);
        let control = spawn_control(commands, slot, theme);
        spawn_selection_list_tile_text(commands, row, theme, title, subtitle, selected, disabled);
        if let Some(secondary) = secondary {
            spawn_list_tile_secondary(commands, row, theme, secondary, false, disabled);
        }
        control
    } else {
        if let Some(secondary) = secondary {
            spawn_list_tile_secondary(commands, row, theme, secondary, true, disabled);
        }
        spawn_selection_list_tile_text(commands, row, theme, title, subtitle, selected, disabled);
        let slot = spawn_list_tile_control_slot(commands, row, slot_dp);
        spawn_control(commands, slot, theme)
    };
    // Flutter wraps the embedded control in `ExcludeFocus`; the whole row
    // is the single tab stop (`checkbox_list_tile.dart:545-564`).
    commands.entity(control).remove::<TabIndex>();
    // WP-3/SE1: let toggle observers refresh the row's a11y meta.
    commands
        .entity(control)
        .insert(super::common::Md3ListTileControlRow(row));
    commands
        .entity(row)
        .insert(Md3ListTileControl { control })
        .observe(on_list_tile_activated);
}

/// Builder for a `CheckboxListTile` equivalent.
///
/// The whole row is interactive: clicking the title toggles the checkbox, just
/// like Flutter's `CheckboxListTile` (`checkbox_list_tile.dart:527-537`).
#[derive(Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3CheckboxListTile {
    pub(super) title: String,
    pub(super) subtitle: Option<String>,
    pub(super) value: Md3CheckboxValue,
    pub(super) tristate: bool,
    pub(super) error: bool,
    pub(super) disabled: bool,
    pub(super) selected: bool,
    pub(super) dense: bool,
    pub(super) secondary: Option<String>,
    pub(super) secondary_icon: Option<Md3IconId>,
    pub(super) secondary_entity: Option<Entity>,
    pub(super) affinity: Md3ListTileControlAffinity,
}

impl Md3CheckboxListTile {
    /// Creates an unchecked list tile with `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Adds a supporting subtitle line.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets the checkbox value.
    #[must_use]
    pub const fn value(mut self, value: Md3CheckboxValue) -> Self {
        self.value = value;
        self
    }

    /// Enables the `null -> false -> true -> null` cycle.
    #[must_use]
    pub const fn tristate(mut self, tristate: bool) -> Self {
        self.tristate = tristate;
        self
    }

    /// Enables validation error styling on the checkbox.
    #[must_use]
    pub const fn error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Disables the row and the checkbox.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Marks the row as selected independent of the checkbox value.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the control placement.
    #[must_use]
    pub const fn control_affinity(mut self, affinity: Md3ListTileControlAffinity) -> Self {
        self.affinity = affinity;
        self
    }

    /// Uses Flutter's dense height tier (`48/64 dp` instead of `56/72 dp`
    /// for one/two lines, `list_tile.dart:1497-1499`).
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Sets the `secondary` slot text, placed opposite the control
    /// (Flutter `CheckboxListTile.secondary`, `checkbox_list_tile.dart:412`).
    #[must_use]
    pub fn secondary(mut self, secondary: impl Into<String>) -> Self {
        self.secondary = Some(secondary.into());
        self
    }

    /// Sets the `secondary` slot to a Material Symbols icon glyph.
    ///
    /// Accepts an [`Md3IconId`] or an icon name. Wins over
    /// [`Self::secondary`] text but loses to [`Self::secondary_entity`].
    #[must_use]
    pub fn secondary_icon(mut self, icon: impl Into<Md3IconId>) -> Self {
        self.secondary_icon = Some(icon.into());
        self
    }

    /// Places a pre-spawned entity subtree into the `secondary` slot,
    /// opposite the control. The entity is reparented under the slot at
    /// spawn and wins over [`Self::secondary_icon`] and
    /// [`Self::secondary`].
    #[must_use]
    pub const fn secondary_entity(mut self, entity: Entity) -> Self {
        self.secondary_entity = Some(entity);
        self
    }

    /// Spawns the tile as a child of `parent`.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let selected = self.selected;
        let disabled = self.disabled;
        let dense = self.dense;
        let secondary = resolve_list_tile_secondary(
            self.secondary_entity,
            self.secondary_icon.clone(),
            self.secondary.clone(),
        );
        let row = spawn_selection_list_tile_row(
            commands,
            parent,
            &self.title,
            self.subtitle.as_deref(),
            Md3A11yRole::Checkbox,
            Some(checkbox_toggled(self.value)),
            selected,
            disabled,
            dense,
            theme,
        );

        let mut checkbox = Md3Checkbox::new()
            .with_value(self.value)
            .tristate(self.tristate)
            // WP-3/X2: list-tile controls shrink-wrap to the 40 dp slot.
            .tap_target_size(super::common::Md3TapTargetSize::ShrinkWrap);
        if self.error {
            checkbox = checkbox.error();
        }
        if disabled {
            checkbox = checkbox.disabled();
        }
        spawn_list_tile_control(
            commands,
            row,
            theme,
            &self.title,
            self.subtitle.as_deref(),
            selected,
            disabled,
            LIST_TILE_CONTROL_SLOT_DP,
            list_tile_control_is_leading(self.affinity, false),
            secondary,
            |commands, slot, theme| checkbox.spawn(commands, slot, theme),
        );
        row
    }
}

/// Builder for a `SwitchListTile` equivalent.
#[derive(Debug, Clone, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3SwitchListTile {
    pub(super) title: String,
    pub(super) subtitle: Option<String>,
    pub(super) checked: bool,
    pub(super) show_icons: bool,
    pub(super) error: bool,
    pub(super) disabled: bool,
    pub(super) selected: bool,
    pub(super) dense: bool,
    pub(super) secondary: Option<String>,
    pub(super) secondary_icon: Option<Md3IconId>,
    pub(super) secondary_entity: Option<Entity>,
    pub(super) affinity: Md3ListTileControlAffinity,
}

impl Md3SwitchListTile {
    /// Creates an off list tile with `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Adds a supporting subtitle line.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets the switch value.
    #[must_use]
    pub const fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Enables the on/off thumb icons.
    #[must_use]
    pub const fn show_icons(mut self) -> Self {
        self.show_icons = true;
        self
    }

    /// Enables validation error styling.
    #[must_use]
    pub const fn error(mut self) -> Self {
        self.error = true;
        self
    }

    /// Disables the row and the switch.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Marks the row as selected independent of the switch value.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the control placement.
    #[must_use]
    pub const fn control_affinity(mut self, affinity: Md3ListTileControlAffinity) -> Self {
        self.affinity = affinity;
        self
    }

    /// Uses Flutter's dense height tier (`48/64 dp` instead of `56/72 dp`
    /// for one/two lines, `list_tile.dart:1497-1499`).
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Sets the `secondary` slot text, placed opposite the control
    /// (Flutter `SwitchListTile.secondary`, `switch_list_tile.dart:490`).
    #[must_use]
    pub fn secondary(mut self, secondary: impl Into<String>) -> Self {
        self.secondary = Some(secondary.into());
        self
    }

    /// Sets the `secondary` slot to a Material Symbols icon glyph.
    ///
    /// Accepts an [`Md3IconId`] or an icon name. Wins over
    /// [`Self::secondary`] text but loses to [`Self::secondary_entity`].
    #[must_use]
    pub fn secondary_icon(mut self, icon: impl Into<Md3IconId>) -> Self {
        self.secondary_icon = Some(icon.into());
        self
    }

    /// Places a pre-spawned entity subtree into the `secondary` slot,
    /// opposite the control. The entity is reparented under the slot at
    /// spawn and wins over [`Self::secondary_icon`] and
    /// [`Self::secondary`].
    #[must_use]
    pub const fn secondary_entity(mut self, entity: Entity) -> Self {
        self.secondary_entity = Some(entity);
        self
    }

    /// Spawns the tile as a child of `parent`.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let selected = self.selected;
        let disabled = self.disabled;
        let dense = self.dense;
        let secondary = resolve_list_tile_secondary(
            self.secondary_entity,
            self.secondary_icon.clone(),
            self.secondary.clone(),
        );
        let row = spawn_selection_list_tile_row(
            commands,
            parent,
            &self.title,
            self.subtitle.as_deref(),
            Md3A11yRole::Switch,
            Some(bool_toggled(self.checked)),
            selected,
            disabled,
            dense,
            theme,
        );

        let mut switch = Md3Switch::new(self.checked);
        if self.show_icons {
            switch = switch.with_icons();
        }
        if self.error {
            // Direct field set: the builder `error()` method is
            // deprecated (WP-3/S4) and internal callers must not warn.
            switch.error = true;
        }
        if disabled {
            switch = switch.disabled();
        }
        spawn_list_tile_control(
            commands,
            row,
            theme,
            &self.title,
            self.subtitle.as_deref(),
            selected,
            disabled,
            LIST_TILE_SWITCH_SLOT_DP,
            list_tile_control_is_leading(self.affinity, false),
            secondary,
            |commands, slot, theme| switch.spawn(commands, slot, theme),
        );
        row
    }
}

/// Builder for a `RadioListTile` equivalent.
///
/// Flutter's radio tile leads its text by default
/// (`radio_list_tile.dart:718-722`). Because the control lives inside the row,
/// the owning [`Md3RadioGroupState`](super::radio::Md3RadioGroupState) must
/// be passed explicitly so sibling tiles form one group.
#[derive(Debug, Clone)]
pub struct Md3RadioListTile {
    pub(super) title: String,
    pub(super) subtitle: Option<String>,
    pub(super) index: usize,
    pub(super) group: Entity,
    pub(super) selected: bool,
    pub(super) disabled: bool,
    pub(super) dense: bool,
    pub(super) secondary: Option<String>,
    pub(super) secondary_icon: Option<Md3IconId>,
    pub(super) secondary_entity: Option<Entity>,
    pub(super) affinity: Md3ListTileControlAffinity,
}

impl Md3RadioListTile {
    /// Creates a radio tile for `index` in the `group` owner entity.
    #[must_use]
    pub fn new(title: impl Into<String>, index: usize, group: Entity) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            index,
            group,
            selected: false,
            disabled: false,
            dense: false,
            secondary: None,
            secondary_icon: None,
            secondary_entity: None,
            affinity: Md3ListTileControlAffinity::default(),
        }
    }

    /// Adds a supporting subtitle line.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Marks this option as the selected radio.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Disables the row and the radio button.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the control placement.
    #[must_use]
    pub const fn control_affinity(mut self, affinity: Md3ListTileControlAffinity) -> Self {
        self.affinity = affinity;
        self
    }

    /// Uses Flutter's dense height tier (`48/64 dp` instead of `56/72 dp`
    /// for one/two lines, `list_tile.dart:1497-1499`).
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Sets the `secondary` slot text, placed opposite the control
    /// (Flutter `RadioListTile.secondary`, `radio_list_tile.dart:419`).
    #[must_use]
    pub fn secondary(mut self, secondary: impl Into<String>) -> Self {
        self.secondary = Some(secondary.into());
        self
    }

    /// Sets the `secondary` slot to a Material Symbols icon glyph.
    ///
    /// Accepts an [`Md3IconId`] or an icon name. Wins over
    /// [`Self::secondary`] text but loses to [`Self::secondary_entity`].
    #[must_use]
    pub fn secondary_icon(mut self, icon: impl Into<Md3IconId>) -> Self {
        self.secondary_icon = Some(icon.into());
        self
    }

    /// Places a pre-spawned entity subtree into the `secondary` slot,
    /// opposite the control. The entity is reparented under the slot at
    /// spawn and wins over [`Self::secondary_icon`] and
    /// [`Self::secondary`].
    #[must_use]
    pub const fn secondary_entity(mut self, entity: Entity) -> Self {
        self.secondary_entity = Some(entity);
        self
    }

    /// Spawns the tile as a child of `parent`.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let selected = self.selected;
        let disabled = self.disabled;
        let dense = self.dense;
        let secondary = resolve_list_tile_secondary(
            self.secondary_entity,
            self.secondary_icon.clone(),
            self.secondary.clone(),
        );
        let row = spawn_selection_list_tile_row(
            commands,
            parent,
            &self.title,
            self.subtitle.as_deref(),
            Md3A11yRole::RadioButton,
            Some(bool_toggled(selected)),
            selected,
            disabled,
            dense,
            theme,
        );

        let mut radio = Md3RadioButton::new(self.index)
            .selected(selected)
            .group(self.group)
            // WP-3/X2: list-tile controls shrink-wrap to the 40 dp slot.
            .tap_target_size(super::common::Md3TapTargetSize::ShrinkWrap);
        if disabled {
            radio = radio.disabled();
        }
        spawn_list_tile_control(
            commands,
            row,
            theme,
            &self.title,
            self.subtitle.as_deref(),
            selected,
            disabled,
            LIST_TILE_CONTROL_SLOT_DP,
            list_tile_control_is_leading(self.affinity, true),
            secondary,
            |commands, slot, theme| radio.spawn(commands, slot, theme),
        );
        row
    }
}
