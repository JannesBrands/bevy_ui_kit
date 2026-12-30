//! External-controller surface of the dropdown menu (md-inputs
//! WP-26-9/MAT-18, split out of `dropdown.rs` for the LOC limit):
//! the close-behaviour/selection/open-request events, the
//! host-facing state methods (`set_text`/`select_index`), the
//! shared arrow-key navigation helper, and the frame sync that
//! bridges the dropdown state with its inner text field.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::dropdown::{Md3DropdownArrow, Md3DropdownMenuState, Md3DropdownSupportingLine};
use super::menu_state::{Md3MenuItem, Md3MenuState, Md3MenuTransition};
use crate::components::text_inputs::Md3TextFieldState;
use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::assets::{Md3IconId, material_symbol_glyph};
use crate::core::events::Md3TextChanged;
use crate::core::interaction::Md3TouchGestureState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{StateLayerTokens, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::prelude::Text;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::{
    AlignItems, ComputedNode, FlexDirection, InteractionDisabled, Node, PositionType, UiRect,
    UiTransform, Val,
};
use bevy_ui_foundation::scaled_menu_padding_dp;

/// What selecting an entry does to open menus (md-inputs
/// WP-26-9/MAT-18; Flutter `DropdownMenuCloseBehavior`,
/// `dropdown_menu.dart:137-147`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DropdownCloseBehavior {
    /// Closes every open menu (the default, `dropdown_menu.dart:225`).
    #[default]
    All,
    /// Closes only this dropdown menu.
    SelfOnly,
    /// Leaves menus open after a selection.
    None,
}

/// Emitted when a [`Md3DropdownMenu`](super::dropdown::Md3DropdownMenu)
/// selection is committed (pointer, keyboard Enter, or programmatic via
/// the selection pipeline).
///
/// Mirrors Flutter's `onSelected` (`dropdown_menu.dart:452`): `index`
/// is `None` (and `value` empty) when Enter submits with no highlight,
/// which Flutter reports as `onSelected(null)`.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3DropdownMenuSelected {
    /// The dropdown menu root.
    pub entity: Entity,
    /// Selected entry index in the full item list, if any.
    pub index: Option<usize>,
    /// Label written into the field.
    pub text: String,
    /// Committed entry value (the entry id, falling back to the label).
    pub value: String,
}

/// External-controller request to open a [`Md3DropdownMenu`](super::dropdown::Md3DropdownMenu)
/// (md-inputs WP-26-9/MAT-18; Flutter's `MenuController.open`).
///
/// Trigger it on the dropdown root:
/// `commands.trigger(Md3DropdownOpenRequested::new(root))`.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DropdownOpenRequested {
    /// The dropdown menu root.
    pub entity: Entity,
}

impl Md3DropdownOpenRequested {
    /// Creates an open request for `entity`.
    #[must_use]
    pub const fn new(entity: Entity) -> Self {
        Self { entity }
    }
}

/// External-controller request to close a [`Md3DropdownMenu`](super::dropdown::Md3DropdownMenu)
/// (md-inputs WP-26-9/MAT-18; Flutter's `MenuController.close`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DropdownCloseRequested {
    /// The dropdown menu root.
    pub entity: Entity,
}

impl Md3DropdownCloseRequested {
    /// Creates a close request for `entity`.
    #[must_use]
    pub const fn new(entity: Entity) -> Self {
        Self { entity }
    }
}

/// Marks a dropdown menu's inner text field (md-inputs WP-26-9/
/// MAT-18): the native-mode keyboard dispatch reads it to delegate
/// ArrowUp/ArrowDown to the menu navigation helper, exactly like
/// the autocomplete owner marker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3DropdownFieldOwner {
    /// The owning dropdown menu root.
    pub(crate) root: Entity,
}

/// Marks the host-supplied focus-node entity of a dropdown menu
/// (md-inputs WP-27-1/MAT-18; Flutter `focusNode`,
/// `dropdown_menu.dart:502`): the crate-internal equivalent of
/// Flutter's long-lived `FocusNode` object.
///
/// The spawn registers the tab stop (and focus ring) on this entity
/// instead of the inner text field, and the frame sync hands
/// `InputFocus` from this entity to the editable field in the same
/// pass that observes it there, so programmatic or tab focus on the
/// host node reaches the field's text editing.
///
/// Bevy's single `InputFocus` resource cannot hold both entities at
/// once.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3DropdownFocusNode {
    /// The owning dropdown menu root.
    pub(crate) dropdown: Entity,
}

/// Returns the committed value of a dropdown entry: its stable id
/// when set, else its label (WP-26-9/MAT-18; Flutter's
/// `DropdownMenuEntry.value` with a `String` value type).
#[must_use]
pub(super) fn dropdown_entry_value(item: &Md3MenuItem) -> &str {
    if item.id.is_empty() {
        &item.label
    } else {
        &item.id
    }
}
impl Md3DropdownMenuState {
    /// Sets the field text from the host (external controller,
    /// WP-26-9/MAT-18; Flutter's `TextEditingController` text).
    ///
    /// The frame sync pushes the text into the inner field (which
    /// then emits its usual `Md3TextChanged`). A selection whose
    /// label no longer matches the text is cleared. Returns `None`
    /// when the text is unchanged.
    #[must_use]
    pub fn set_text(&mut self, text: impl Into<String>) -> Option<Md3TextChanged> {
        let text = text.into();
        if text == self.text {
            return None;
        }
        let still_selected = self
            .selected_index
            .is_some_and(|index| self.items.get(index).is_some_and(|item| item.label == text));
        if !still_selected {
            self.selected_index = None;
        }
        self.text = text;
        self.suppress_filter = true;
        Some(Md3TextChanged {
            entity: self.field,
            value: self.text.clone(),
        })
    }

    /// Selects entry `index` programmatically (external controller).
    ///
    /// Disabled and out-of-range entries are rejected; the frame
    /// sync writes the label into the field. Returns whether the
    /// selection was accepted.
    pub fn select_index(&mut self, index: usize) -> bool {
        if self.disabled || self.items.get(index).is_none_or(|item| item.disabled) {
            return false;
        }
        self.selected_index = Some(index);
        self.text.clone_from(&self.items[index].label);
        true
    }

    /// Clears the selection and the field text.
    pub fn clear_selection(&mut self) {
        self.selected_index = None;
        self.text.clear();
    }

    /// Returns the committed value of the selected entry (its stable
    /// id, falling back to the label), or `None` without a selection.
    #[must_use]
    pub fn selected_value(&self) -> Option<String> {
        let item = self.items.get(self.selected_index?)?;
        Some(dropdown_entry_value(item).to_owned())
    }
}
/// Cycles the menu highlight with `ArrowDown`/`ArrowUp` (WP-26-9/
/// MAT-18; Flutter `handleDownKey`/`handleUpKey`,
/// `dropdown_menu.dart:1053-1100`).
///
/// Only an open, enabled menu with at least one enabled entry
/// navigates. The highlight steps through the filtered positions,
/// skipping disabled entries and wrapping at both ends. From no
/// highlight, Down starts at the first enabled entry and Up at the
/// last, matching Flutter's `??= -1` / `??= 0` seeds.
///
/// The field text follows the highlighted label; selection itself is
/// committed by Enter or pointer activation, like Flutter. Shared by
/// the field's `FocusedInput` observer (headless/bubbled keys) and the
/// native-mode delegation in the text keyboard dispatch.
///
/// Returns whether the key was consumed.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each parameter mirrors one dropdown facet"
)]
pub(crate) fn handle_dropdown_menu_nav_key(
    field_entity: Entity,
    down: bool,
    dropdown: &mut Md3DropdownMenuState,
    field_state: &mut Md3TextFieldState,
    menu: &mut Md3MenuState,
    commands: &mut Commands,
) -> bool {
    if dropdown.disabled || !menu.is_open() {
        return false;
    }
    let len = dropdown.filtered_indices.len();
    if len == 0 {
        return false;
    }
    let enabled = |position: usize| {
        dropdown
            .filtered_indices
            .get(position)
            .and_then(|index| dropdown.items.get(*index))
            .is_some_and(|item| !item.disabled)
    };
    if !(0..len).any(enabled) {
        return false;
    }
    let next_position = if down {
        let start = menu.highlighted_index.map_or(0, |current| current + 1);
        (0..len)
            .map(|step| (start + step) % len)
            .find(|position| enabled(*position))
    } else {
        let start = menu
            .highlighted_index
            .map_or(len - 1, |current| (current + len - 1) % len);
        (0..len)
            .map(|step| (start + len - step) % len)
            .find(|position| enabled(*position))
    };
    let Some(position) = next_position else {
        return false;
    };
    let Some(&full_index) = dropdown.filtered_indices.get(position) else {
        return false;
    };
    let Some(item) = dropdown.items.get(full_index) else {
        return false;
    };
    let label = item.label.clone();
    menu.highlighted_index = Some(position);
    dropdown.text.clone_from(&label);
    if let Some(changed) = field_state.set_value(field_entity, label) {
        dropdown.suppress_filter = true;
        commands.trigger(changed);
    }
    true
}

/// Focus target for a pointer-opened dropdown menu: Flutter's
/// `MenuAnchor` moves focus into the menu scope when the menu opens
/// from a tap (`menu_anchor.dart:677-703`), so the trigger field
/// paints unfocused (outline border, no caret) while the panel is up.
/// The highlighted row wins, then the selected row, then the first
/// enabled row; a menu with no enabled row keeps focus on the panel.
pub(super) fn dropdown_focus_target(
    rows: &Query<(Entity, &super::menu_state::Md3MenuItemIndex, &ChildOf)>,
    menu_entity: Entity,
    menu: &Md3MenuState,
) -> Entity {
    let first_enabled = menu.items.iter().position(|item| !item.disabled);
    let target = menu
        .highlighted_index
        .or(menu.selected_index)
        .or(first_enabled);
    let enabled_row = |filter: &dyn Fn(usize) -> bool| {
        rows.iter()
            .find(|(_, index, parent)| {
                parent.0 == menu_entity
                    && filter(index.0)
                    && menu.items.get(index.0).is_some_and(|item| !item.disabled)
            })
            .map(|(entity, _, _)| entity)
    };
    target
        .and_then(|index| enabled_row(&|candidate| candidate == index))
        .or_else(|| enabled_row(&|_| true))
        .unwrap_or(menu_entity)
}

/// One measurement-strip row for `item`: the menu row's own padding
/// and text metrics around its label (and icons/shortcut when present).
fn spawn_strip_row(
    commands: &mut Commands,
    strip: Entity,
    theme: &Md3Theme,
    item: &Md3MenuItem,
    row_style: &crate::foundations::typography::TypeStyle,
    density_horizontal: f32,
    effective_text_scale: f32,
    strip_text_color: bevy::color::Color,
) {
    let row = commands
        .spawn((
            Pickable::IGNORE,
            ChildOf(strip),
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                padding: UiRect {
                    left: Val::Px(scaled_menu_padding_dp(
                        if item.leading_icon.is_none() {
                            16.0
                        } else {
                            12.0
                        },
                        density_horizontal,
                        effective_text_scale,
                    )),
                    right: Val::Px(scaled_menu_padding_dp(
                        12.0,
                        density_horizontal,
                        effective_text_scale,
                    )),
                    ..UiRect::default()
                },
                ..Node::default()
            },
        ))
        .id();
    if let Some(icon_name) = &item.leading_icon {
        commands.spawn((
            Text::new(material_symbol_glyph(&Md3IconId::Custom(icon_name.clone()))),
            TextFont {
                font_size: FontSize::Px(24.0),
                ..TextFont::default()
            },
            TextColor(strip_text_color),
            ThemeTextColor::new(SemanticToken::OnSurface),
            Pickable::IGNORE,
            ChildOf(row),
        ));
    }
    commands.spawn((
        Text::new(item.label.clone()),
        TextFont {
            font_size: FontSize::Px(row_style.size_sp),
            weight: row_style.font_weight(),
            ..TextFont::default()
        },
        bevy::text::LetterSpacing::Px(row_style.tracking_sp),
        bevy::text::LineHeight::Px(row_style.line_height_sp),
        TextColor(strip_text_color),
        ThemeTextColor::new(SemanticToken::OnSurface),
        Pickable::IGNORE,
        ChildOf(row),
    ));
    if let Some(shortcut) = &item.shortcut {
        commands.spawn((
            Text::new(shortcut.clone()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(12.0)),
                ..TextFont::default()
            },
            TextColor(strip_text_color),
            ThemeTextColor::new(SemanticToken::OnSurface),
            Pickable::IGNORE,
            ChildOf(row),
        ));
    }
    if let Some(trailing) = &item.trailing_icon {
        commands.spawn((
            Text::new(material_symbol_glyph(&Md3IconId::Custom(trailing.clone()))),
            TextFont {
                font_size: FontSize::Px(24.0),
                ..TextFont::default()
            },
            TextColor(strip_text_color),
            ThemeTextColor::new(SemanticToken::OnSurface),
            Pickable::IGNORE,
            ChildOf(row),
        ));
    }
}

/// Spawns the hidden intrinsic-width measurement strip, mirroring
/// Flutter's `_initialMenu` sizing children (`dropdown_menu.dart:1410-1449`):
/// one hidden row per entry at the menu row's own padding/text metrics,
/// plus the floating label at the field text style. The width sync in
/// [`sync_intrinsic_width`] reads the widest child. Texts carry a
/// `ThemeTextColor` binding so a theme switch repaints them like every
/// other spawned label.
pub(super) fn spawn_measure_strip(
    commands: &mut Commands,
    root: Entity,
    theme: &Md3Theme,
    items: &[Md3MenuItem],
    floating_label: &str,
) -> Entity {
    let scheme = theme.color_scheme();
    let density_horizontal = theme.visual_density.horizontal();
    let effective_text_scale = theme.effective_text_scale();
    let row_style =
        theme.resolved_text_style(crate::foundations::typography::TypeScaleToken::LabelLarge);
    let body_style =
        theme.resolved_text_style(crate::foundations::typography::TypeScaleToken::BodyLarge);
    let strip_text_color = scheme.color(SemanticToken::OnSurface);
    let strip = commands
        .spawn((
            Pickable::IGNORE,
            bevy::prelude::Visibility::Hidden,
            ChildOf(root),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
        ))
        .id();
    for item in items {
        spawn_strip_row(
            commands,
            strip,
            theme,
            item,
            &row_style,
            density_horizontal,
            effective_text_scale,
            strip_text_color,
        );
    }
    let label_row = commands
        .spawn((
            Pickable::IGNORE,
            ChildOf(strip),
            Node {
                padding: UiRect::horizontal(Val::Px(4.0)),
                ..Node::default()
            },
        ))
        .id();
    commands.spawn((
        Text::new(floating_label.to_owned()),
        TextFont {
            font_size: FontSize::Px(body_style.size_sp),
            weight: body_style.font_weight(),
            ..TextFont::default()
        },
        bevy::text::LetterSpacing::Px(body_style.tracking_sp),
        bevy::text::LineHeight::Px(body_style.line_height_sp),
        TextColor(strip_text_color),
        ThemeTextColor::new(SemanticToken::OnSurface),
        Pickable::IGNORE,
        ChildOf(label_row),
    ));
    strip
}

/// Mirrors the attached [`Md3MenuState::open`] into a dropdown's own state,
/// rotates the trigger caret with the menu's open progress, and keeps the
/// caret's accessibility `expanded` flag in step (md-inputs WP-8/T24).
///
/// This catches dismissals that bypass the trigger (Escape, outside click, or
/// programmatic menu closes). The caret turns a half revolution over the
/// menu's 500 ms opening controller instead of swapping glyphs at the ends.
///
/// The same pass mirrors runtime `disabled` flips onto the trigger entity
/// recorded at spawn: an enabled trigger is a tab stop carrying a focus
/// ring, a disabled one carries neither (and regains the spawn-time
/// `InteractionDisabled`/`Md3Disabled` markers), matching the other toggles'
/// `Changed` syncs.
///
/// Writes are presence-checked, so steady frames stay write-free.
/// Pins an intrinsic-width dropdown root (Flutter `width: null`) to
/// its measured strip: the widest entry row or the label (plus its
/// 8 dp of label padding), the 56 dp trailing-icon box (48 dp padded
/// tap target + 2x4 dp wrapper padding, `dropdown_menu.dart:1515-1552`),
/// and the leading box, floored at Flutter's 112 dp minimum
/// (`_RenderDropdownMenuBody`, `dropdown_menu.dart:1623-1745`).
/// Presence-checked: once the measured width stops changing, the
/// root node is left untouched.
fn sync_intrinsic_width(
    entity: Entity,
    dropdown: &Md3DropdownMenuState,
    computed: &Query<&ComputedNode>,
    root_nodes: &mut Query<&mut Node>,
) {
    if dropdown.intrinsic_width
        && let Some(strip) = dropdown.measure_strip
        && let Ok(strip_computed) = computed.get(strip)
    {
        let content = strip_computed.size().x * strip_computed.inverse_scale_factor;
        if content > 0.0 {
            let width = (content + 56.0 + dropdown.intrinsic_leading_dp).max(112.0);
            if let Ok(mut node) = root_nodes.get_mut(entity)
                && node.width != Val::Px(width)
            {
                node.width = Val::Px(width);
            }
        }
    }
}

/// Drops the focus a held press on the closed field took: Flutter
/// focuses its field on tap, not on pointer-down, so while the press
/// is held the field paints the hovered border with no caret. The
/// trailing tap either opens the menu (focus moves to a row) or,
/// with the menu already open, refocuses the field for typing.
/// Guarded on the closed menu: with the panel open a press on the
/// anchor is inside the menu scope and must not let the focus watch
/// read it as focus leaving. The field's own `focused` flag drops
/// too: the visual sync keeps a held press painted focused while
/// that flag stands. Unconditional about which entity holds focus:
/// the press handler may focus an inner native editable entity
/// rather than the trigger root. The gesture state (not the
/// interaction pressed flag, which picking writes on the hit
/// descendant) is the held-press signal on the trigger root.
fn drop_press_focus(
    trigger: Entity,
    open: bool,
    gestures: &Query<&Md3TouchGestureState>,
    text_fields: &mut Query<&mut Md3TextFieldState>,
    focus: &mut Option<bevy::ecs::system::ResMut<InputFocus>>,
) {
    if !open
        && gestures.get(trigger).is_ok_and(|gesture| gesture.active)
        && let Some(focus) = focus.as_deref_mut()
        && focus.get().is_some()
    {
        focus.clear();
        if let Ok(mut field_state) = text_fields.get_mut(trigger) {
            field_state.focused = false;
        }
    }
}

pub(crate) fn sync_dropdown_menu_state_system(
    mut commands: Commands,
    mut focus: Option<bevy::ecs::system::ResMut<InputFocus>>,
    theme: Option<Res<Md3Theme>>,
    mut dropdowns: Query<(Entity, &mut Md3DropdownMenuState)>,
    menus: Query<(&Md3MenuState, Option<&Md3MenuTransition>)>,
    mut arrows: Query<
        (
            &Md3DropdownArrow,
            &mut UiTransform,
            &mut Md3A11yMeta,
            &mut TextColor,
            Option<&ThemeTextColor>,
        ),
        With<Md3DropdownArrow>,
    >,
    mut supporting_lines: Query<
        (
            &Md3DropdownSupportingLine,
            &mut TextColor,
            Option<&ThemeTextColor>,
        ),
        bevy::ecs::query::Without<Md3DropdownArrow>,
    >,
    trigger_tabs: Query<(), With<TabIndex>>,
    trigger_disabled: Query<(), With<Md3Disabled>>,
    mut text_fields: Query<&mut Md3TextFieldState>,
    mut root_nodes: Query<&mut Node>,
    computed: Query<&ComputedNode>,
    gestures: Query<&Md3TouchGestureState>,
) {
    let theme_changed = theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    for (entity, mut dropdown) in &mut dropdowns {
        sync_intrinsic_width(entity, &dropdown, &computed, &mut root_nodes);
        let trigger = dropdown.trigger;
        // WP-8/DD2: runtime disabled flips also reach the inner field.
        if let Ok(mut field_state) = text_fields.get_mut(trigger)
            && field_state.enabled == dropdown.disabled
        {
            field_state.enabled = !dropdown.disabled;
        }
        // WP-26-9/MAT-18: external-controller text bridge. Whichever
        // side moved away from the last synced text wins: dropdown
        // writes (`set_text`/`select_index`/direct field writes)
        // push into the field, field writes adopt into the dropdown
        // text. Steady frames (both sides equal) stay write-free.
        if let Ok(mut field_state) = text_fields.get_mut(trigger) {
            if dropdown.text != dropdown.last_synced_text {
                let text = dropdown.text.clone();
                if let Some(changed) = field_state.set_value(trigger, text.clone()) {
                    // Only a real write needs the filter observer
                    // silenced; a no-op write must not leave a stale
                    // suppression that eats the next typing event.
                    dropdown.suppress_filter = true;
                    commands.trigger(changed);
                }
                dropdown.last_synced_text.clone_from(&text);
            } else if field_state.value != dropdown.last_synced_text {
                dropdown.text.clone_from(&field_state.value);
                dropdown.last_synced_text.clone_from(&field_state.value);
            }
        }
        // WP-27-1/MAT-18: with a host focus node the tab stop (and
        // its disabled mirroring) lives on that entity instead of
        // the inner field, like Flutter's single `FocusNode`.
        let tab_target = dropdown.focus_node.unwrap_or(trigger);
        if dropdown.disabled {
            if trigger_tabs.contains(tab_target) {
                commands
                    .entity(tab_target)
                    .remove::<(TabIndex, Md3FocusRing)>();
            }
            if !trigger_disabled.contains(tab_target) {
                commands
                    .entity(tab_target)
                    .insert((InteractionDisabled, Md3Disabled));
            }
        } else {
            if trigger_disabled.contains(tab_target) {
                commands
                    .entity(tab_target)
                    .remove::<(InteractionDisabled, Md3Disabled)>();
            }
            if !trigger_tabs.contains(tab_target) {
                commands
                    .entity(tab_target)
                    .insert((TabIndex(0), Md3FocusRing::new()));
            }
        }
        // WP-27-1/MAT-18: the inner field's own enabled sync (in
        // `Update`, this pass runs in `PostUpdate`) re-derives a tab
        // stop on the field every frame; with a host node present
        // the single stop lives on the node, so strip the field's
        // copy here (presence-checked: steady frames stay
        // write-free apart from that sync's own re-insert).
        if dropdown.focus_node.is_some() && trigger_tabs.contains(trigger) {
            commands
                .entity(trigger)
                .remove::<(TabIndex, Md3FocusRing)>();
        }
        // WP-27-1/MAT-18: focus landing on the host node (tab or
        // programmatic `InputFocus.set`) hands off to the editable
        // field in this pass, so typing and arrow navigation work
        // exactly as when the field itself was focused.
        if !dropdown.disabled
            && let Some(node_entity) = dropdown.focus_node
            && let Some(focus) = focus.as_deref_mut()
            && focus.get() == Some(node_entity)
        {
            focus.set(trigger, FocusCause::Navigated);
        }
        // The disabled caret and supporting line paint concrete
        // snapshot colours (themed `disabledColor` or the solved
        // 38 % tint); re-solve them for the new scheme on a theme
        // change so they do not keep the old scheme's alphas.
        if dropdown.disabled
            && theme_changed
            && let Some(scheme) = theme.as_deref().map(Md3Theme::color_scheme)
        {
            let disabled_paint = dropdown
                .disabled_color
                .unwrap_or_else(|| disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT));
            for (line, mut color, binding) in &mut supporting_lines {
                if line.dropdown == entity && binding.is_none() && color.0 != disabled_paint {
                    color.0 = disabled_paint;
                }
            }
            for (arrow, _, _, mut color, binding) in &mut arrows {
                if arrow.dropdown == entity && binding.is_none() && color.0 != disabled_paint {
                    color.0 = disabled_paint;
                }
            }
        }
        let Ok((menu, transition)) = menus.get(dropdown.menu) else {
            continue;
        };
        let open = menu.is_open();
        if dropdown.open != open {
            dropdown.open = open;
        }
        drop_press_focus(trigger, open, &gestures, &mut text_fields, &mut focus);
        let raw = transition.map_or_else(|| f32::from(u8::from(open)), |transition| transition.raw);
        let rotation = Rot2::radians(core::f32::consts::PI * raw);
        for (arrow, mut transform, mut meta, _, _) in &mut arrows {
            if arrow.dropdown != entity {
                continue;
            }
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
            // WP-8/T24: the caret's expanded flag mirrors the menu, so
            // assistive technology announces open dropdowns as expanded
            // (and offers Collapse instead of Expand) — including
            // Escape/outside-click/programmatic closes that bypass the
            // caret observer.
            if meta.expanded != Some(open) {
                meta.expanded = Some(open);
            }
        }
    }
}
