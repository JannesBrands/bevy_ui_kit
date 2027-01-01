//! `CupertinoRadio` builder and spawn: the widget subtree, its Bevy
//! projections (`Checked`, roving tab stop), and observer attachment.

use super::super::shared::{
    CupertinoControlPart, selection_semantics_properties, settled_toggleable,
};
use super::group::{CupertinoRadioGroup, ensure_cupertino_radio_group};
use super::observers::{
    on_radio_activate, on_radio_focused_input, on_radio_focused_key_toggle,
    on_radio_pointer_cancel, on_radio_pointer_click_toggle, on_radio_pointer_press,
    on_radio_pointer_release,
};
use super::paint::radio_paint;
use super::state::{
    CupertinoRadioState, RADIO_CHECKMARK_DP, RADIO_DEFAULT_ACTIVE_COLOR, RADIO_DEFAULT_FILL_COLOR,
    RADIO_DOT_DP, RADIO_FOCUS_HALO_STROKE_WIDTH_DP, RADIO_OUTER_DIAMETER_DP, RADIO_OUTER_RADIUS_DP,
    RADIO_SIZE_DP,
};
use crate::components::shared::spawn_text;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoFocusHalo, CupertinoFocusHaloColor,
    CupertinoFocusHaloGeometry, CupertinoTextColor, CupertinoThemeData,
};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, BorderColor, TextColor};
use bevy::text::{FontWeight, Justify, TextLayout};
use bevy::ui::{
    AlignItems, BorderRadius, Checked, InteractionDisabled, JustifyContent, Node, PositionType,
    UiRect, Val,
};
use bevy::ui_widgets::RadioButton as UiRadioButton;

/// Builder for a [`CupertinoRadio`].
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder flags mirror Flutter's independent CupertinoRadio properties"
)]
pub struct CupertinoRadio {
    value: u32,
    selected: bool,
    disabled: bool,
    use_checkmark_style: bool,
    active_color: CupertinoDynamicColor,
    inactive_color: CupertinoDynamicColor,
    fill_color: CupertinoDynamicColor,
    toggleable: bool,
    group: Option<Entity>,
    label: Option<String>,
}

impl CupertinoRadio {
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
            group: None,
            label: None,
        }
    }

    /// Sets the selected state.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Disables the radio.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Uses the `macOS` checkmark instead of the filled dot.
    #[must_use]
    pub const fn use_checkmark_style(mut self) -> Self {
        self.use_checkmark_style = true;
        self
    }

    /// Overrides the ring colour when selected (Flutter's
    /// `activeColor`).
    #[must_use]
    pub const fn active_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.active_color = color;
        self
    }

    /// Overrides the ring colour when unselected (Flutter's
    /// `inactiveColor`, default white).
    #[must_use]
    pub const fn inactive_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.inactive_color = color;
        self
    }

    /// Overrides the inner dot colour when selected (Flutter's
    /// `fillColor`).
    #[must_use]
    pub const fn fill_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.fill_color = color;
        self
    }

    /// Allows activating the selected radio to clear the group
    /// selection (Flutter's `toggleable`). Deselecting emits no
    /// [`super::CupertinoRadioChanged`] (the event carries a value;
    /// hosts observe the group state instead).
    #[must_use]
    pub const fn toggleable(mut self, toggleable: bool) -> Self {
        self.toggleable = toggleable;
        self
    }

    /// Sets the accessibility label announced by assistive technology.
    ///
    /// Written onto the radio's `AccessibilityNode` (the one Bevy's
    /// `UiRadioButton` widget requires, role `RadioButton`) at spawn;
    /// without it the node carries no label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Places the radio in the group owned by `group`.
    ///
    /// Without this call the spawn parent is the group owner. A radio inside
    /// a list-tile row whose group lives on an ancestor container needs the
    /// container here (the tile-row analogue of MD3's radio group marker).
    #[must_use]
    pub const fn group(mut self, group: Entity) -> Self {
        self.group = Some(group);
        self
    }

    /// Spawns the radio as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let owner = self.group.unwrap_or(parent);
        let state = CupertinoRadioState {
            value: self.value,
            selected: self.selected,
            disabled: self.disabled,
            use_checkmark_style: self.use_checkmark_style,
            active_color: self.active_color,
            inactive_color: self.inactive_color,
            fill_color: self.fill_color,
            toggleable: self.toggleable,
            pressed: false,
            pressed_overlay_color: super::super::shared::pressed_overlay_color(theme.brightness),
            progress: settled_toggleable(f32::from(u8::from(self.selected))),
        };
        let (ring_fill, ring_border, ring_border_width_seed, dot, dot_size, glyph_color) =
            radio_paint(&state);

        // Explicit node (instead of relying on `UiRadioButton`'s
        // required default) so the builder label lands on it at spawn.
        let mut a11y_node = selection_semantics_properties(
            accesskit::Role::RadioButton,
            self.label.as_deref(),
            self.disabled,
        );
        a11y_node.checked = Some(accesskit::Toggled::from(self.selected));
        let root = commands
            .spawn((
                state,
                CupertinoRadioGroup(owner),
                bevy_ui_foundation::TapSlopGuard,
                UiRadioButton,
                a11y_node,
                PickingInteraction::default(),
                Pickable::default(),
                Node {
                    width: Val::Px(RADIO_SIZE_DP),
                    height: Val::Px(RADIO_SIZE_DP),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        // Bevy projection of the spawn value: the selected member carries
        // `Checked` (Bevy's accessibility observers map it to the radio's
        // toggled state). The roving tab stop lives on the member
        // (Flutter's `_SkipUnselectedRadioPolicy`): a spawned-selected
        // member starts as the `TabIndex(0)` stop, every other enabled
        // member carries `TabIndex(-1)`, and the sync system re-resolves
        // exactly one stop (selected enabled, else first enabled) once
        // the whole group exists. The group owner carries no tab stop.
        if self.selected {
            commands.entity(root).insert(Checked);
        }
        // Disabled colours paint explicitly (`radio_paint`), so only
        // the interaction gate is inserted here. The focus halo lives
        // on the ring part below (CUP-21).
        if self.disabled {
            commands.entity(root).insert(InteractionDisabled);
        } else if self.selected {
            commands.entity(root).insert(TabIndex(0));
        } else {
            commands.entity(root).insert(TabIndex(-1));
        }

        let ring_inset = (RADIO_SIZE_DP - RADIO_OUTER_DIAMETER_DP) * 0.5;
        let ring_border_width = ring_border_width_seed;
        let mut ring_commands = commands.spawn((
            CupertinoControlPart::RadioRing,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(ring_inset),
                top: Val::Px(ring_inset),
                width: Val::Px(RADIO_OUTER_DIAMETER_DP),
                height: Val::Px(RADIO_OUTER_DIAMETER_DP),
                border: UiRect::all(Val::Px(ring_border_width)),
                border_radius: BorderRadius::all(Val::Px(RADIO_OUTER_RADIUS_DP)),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&ring_fill)),
            CupertinoBgColor(ring_fill),
            BorderColor::all(theme.resolved_color(&ring_border)),
            CupertinoBorderColor(ring_border),
            // CUP-21 halo geometry/basis on the visual part: stroke
            // 3.0 centred at r+1.5 (band offset 0.0 at the outer
            // radius); basis is the effective active colour
            // (`radio.dart:404-412`), refreshed by the sync system
            // on runtime `active_color` writes.
            CupertinoFocusHaloGeometry::new(RADIO_FOCUS_HALO_STROKE_WIDTH_DP, 0.0),
            CupertinoFocusHaloColor(state.active_color),
            Pickable::IGNORE,
            ChildOf(root),
        ));
        if !self.disabled {
            ring_commands.insert(CupertinoFocusHalo);
        }

        let inset = (RADIO_SIZE_DP - RADIO_DOT_DP) * 0.5;
        commands.spawn((
            CupertinoControlPart::RadioDot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(inset),
                top: Val::Px(inset),
                width: Val::Px(dot_size),
                height: Val::Px(dot_size),
                border_radius: BorderRadius::all(Val::Px(RADIO_DOT_DP * 0.5)),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&dot)),
            CupertinoBgColor(dot),
            Pickable::IGNORE,
            ChildOf(root),
        ));

        let glyph = spawn_text(
            commands,
            root,
            if self.selected && self.use_checkmark_style {
                "\u{2713}"
            } else {
                ""
            },
            RADIO_CHECKMARK_DP,
            FontWeight::NORMAL,
            glyph_color,
            theme,
        );
        commands.entity(glyph).insert((
            CupertinoControlPart::RadioGlyph,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(RADIO_SIZE_DP),
                height: Val::Px(RADIO_SIZE_DP),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme.resolved_color(&glyph_color)),
            CupertinoTextColor(glyph_color),
        ));

        commands
            .entity(root)
            .observe(on_radio_activate)
            .observe(on_radio_focused_input)
            .observe(on_radio_focused_key_toggle)
            .observe(on_radio_pointer_click_toggle)
            .observe(on_radio_pointer_press)
            .observe(on_radio_pointer_release)
            .observe(on_radio_pointer_cancel);
        // Promote the owner to a Bevy radio group (lazily, exactly once).
        let (value, selected) = (self.value, self.selected);
        commands.queue(move |world: &mut World| {
            ensure_cupertino_radio_group(world, owner, root, value, selected);
        });
        root
    }
}

impl Default for CupertinoRadio {
    fn default() -> Self {
        Self::new(0)
    }
}
