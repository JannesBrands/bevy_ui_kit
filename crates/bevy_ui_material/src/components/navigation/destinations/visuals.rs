//! Repainting of navigation item visuals and drawer drag observers.

use super::animation::{Md3DestinationSelectionAnimation, Md3NavigationDrawerTransition};
use super::model::{
    Md3NavigationDrawerBarrier, Md3NavigationDrawerEdgeStrip, Md3NavigationDrawerPlacement,
    Md3NavigationIcon, Md3NavigationIndicator, Md3NavigationIndicatorStyle, Md3NavigationItem,
    Md3NavigationLabel, Md3NavigationLabelBehavior, Md3NavigationRailIndicator, Md3NavigationScrim,
    Md3NavigationState, NAVIGATION_BAR_LABEL_GAP_DP,
};
use super::spawn::{
    Md3DestinationOverlayKind, Md3DestinationOverlayStyle, Md3NavigationIconSelection,
};
use super::tooltip::Md3NavigationBarTooltip;
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::containment::{axis_dominant, drag_axes};
use crate::core::a11y::Md3A11yMeta;
use crate::core::assets::Md3ButtonIcon;
use crate::core::events::{DismissReason, Md3Dismissed, Md3SelectionChanged};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::{disabled_color, srgb_matched_alpha};
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeIconColor, ThemeTextColor,
};
use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, ComputedNode, Display, InteractionDisabled, Node, UiTransform, Val,
    widget::Text,
};
use bevy::ui_widgets::{Activate, RequestClose};
use bevy_ui_foundation::PointerSpace;

/// The text role of a rendered navigation item or tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NavigationTextRole {
    /// The Material Symbols icon of a destination.
    Icon,
    /// The visible destination or tab label.
    Label,
}

/// Collects the direct children of `entity`, or an empty vec when it has none.
pub(super) fn collect_children(
    children: &Query<'_, '_, &'static Children>,
    entity: Entity,
) -> Vec<Entity> {
    children.get(entity).map_or_else(
        |_| Vec::new(),
        |children| children.iter().copied().collect(),
    )
}

/// Collects a strip's tab slots in logical child order: direct
/// children that are slots, plus slots nested one level below a
/// content wrapper (the scrollable strip's inner row, #368).
/// `is_slot` is the caller's item-query probe.
pub(super) fn collect_tab_slots(
    children: &Query<'_, '_, &'static Children>,
    owner: Entity,
    is_slot: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let mut slots = Vec::new();
    for child in collect_children(children, owner) {
        if is_slot(child) {
            slots.push(child);
        } else {
            slots.extend(
                collect_children(children, child)
                    .into_iter()
                    .filter(|grandchild| is_slot(*grandchild)),
            );
        }
    }
    slots
}

/// Collects every descendant of `entity` (WP-4: items may nest below a
/// scroll wrapper, so activation repaint must not stop at direct children).
pub(super) fn collect_descendants(
    children: &Query<'_, '_, &'static Children>,
    entity: Entity,
) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = collect_children(children, entity);
    while let Some(child) = stack.pop() {
        out.push(child);
        stack.extend(collect_children(children, child));
    }
    out
}

/// Queries used to repaint every rendered navigation item of one owner.
#[derive(SystemParam)]
pub(super) struct NavigationVisuals<'w, 's> {
    pub(super) items: Query<'w, 's, &'static Md3NavigationItem>,
    pub(super) metas: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) children: Query<'w, 's, &'static Children>,
    pub(super) backgrounds: Query<
        'w,
        's,
        (
            &'static mut BackgroundColor,
            Option<&'static mut Md3NavigationIndicator>,
            Option<&'static mut Md3NavigationRailIndicator>,
            Option<&'static Md3NavigationIndicatorStyle>,
        ),
    >,
    pub(super) texts: Query<
        'w,
        's,
        (
            &'static mut TextColor,
            &'static mut ThemeTextColor,
            Option<&'static Md3NavigationIcon>,
            Option<&'static Md3NavigationLabel>,
            Option<&'static mut Node>,
            Option<&'static Md3NavigationIconSelection>,
            Option<&'static mut Md3ButtonIcon>,
            Option<&'static mut Text>,
            Option<&'static mut bevy::text::TextFont>,
        ),
    >,
    pub(super) label_behaviors: Query<'w, 's, &'static Md3NavigationLabelBehavior>,
    pub(super) overlay_styles: Query<'w, 's, &'static Md3DestinationOverlayStyle>,
    /// Disabled destination roots (`Md3Disabled` or `InteractionDisabled`);
    /// their bound content keeps its 38 % disabled role (WP-29-1, NAV-12).
    pub(super) disabled_items:
        Query<'w, 's, (), Or<(With<Md3Disabled>, With<InteractionDisabled>)>>,
}

impl NavigationVisuals<'_, '_> {
    /// Returns the label behaviour of `owner`, if it is a navigation bar.
    ///
    /// Rails and drawers spawn every label and control visibility through their
    /// own layout, so they carry no [`Md3NavigationLabelBehavior`].
    pub(super) fn label_behavior(&self, owner: Entity) -> Option<Md3NavigationLabelBehavior> {
        self.label_behaviors.get(owner).copied().ok()
    }

    /// Repaints one destination item and its icon, label, and active pill.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive repaint of item root, direct-child pills and grandchild drawer pills in one traversal"
    )]
    pub(super) fn sync_item(
        &mut self,
        item_entity: Entity,
        active_index: usize,
        scheme: Option<&Md3ColorScheme>,
        label_behavior: Option<Md3NavigationLabelBehavior>,
        commands: &mut Commands,
    ) {
        let Ok(item) = self.items.get(item_entity) else {
            return;
        };
        let disabled = self.disabled_items.contains(item_entity);
        let selected = item.index == active_index;
        if selected {
            commands.entity(item_entity).insert(Md3Selected);
        } else {
            commands.entity(item_entity).remove::<Md3Selected>();
        }
        // Core reads `Md3A11yMeta::selected` for the accessibility tree, so
        // the runtime selection must rewrite it (spawn only seeds it).
        if let Ok(mut meta) = self.metas.get_mut(item_entity)
            && meta.selected != selected
        {
            meta.selected = selected;
        }

        // Drawer destinations paint their selected label with
        // `onSecondaryContainer` (see `sync_text`); the overlay style
        // carried by every item names the layout.
        let is_drawer = self
            .overlay_styles
            .get(item_entity)
            .is_ok_and(|style| style.kind == Md3DestinationOverlayKind::Drawer);
        if let Ok((mut background, mut indicator, mut rail_indicator, indicator_style)) =
            self.backgrounds.get_mut(item_entity)
            && (indicator.is_some() || rail_indicator.is_some())
        {
            sync_navigation_indicator(
                &mut background,
                indicator.as_deref_mut(),
                rail_indicator.as_deref_mut(),
                indicator_style,
                selected,
                scheme,
                item_entity,
                commands,
            );
        }

        // Index-based traversal copies each child entity out of the
        // `Children` slice without allocating a `Vec` per item.
        let child_count = self
            .children
            .get(item_entity)
            .map_or(0, |children| children.len());
        for child_index in 0..child_count {
            let Some(child) = self
                .children
                .get(item_entity)
                .ok()
                .and_then(|children| children.get(child_index).copied())
            else {
                continue;
            };
            if let Ok((mut background, mut indicator, mut rail_indicator, indicator_style)) =
                self.backgrounds.get_mut(child)
                && (indicator.is_some() || rail_indicator.is_some())
            {
                sync_navigation_indicator(
                    &mut background,
                    indicator.as_deref_mut(),
                    rail_indicator.as_deref_mut(),
                    indicator_style,
                    selected,
                    scheme,
                    child,
                    commands,
                );
            }
            self.sync_text(child, selected, is_drawer, label_behavior, scheme, disabled);
            let grandchild_count = self
                .children
                .get(child)
                .map_or(0, |children| children.len());
            for grandchild_index in 0..grandchild_count {
                let Some(grandchild) = self
                    .children
                    .get(child)
                    .ok()
                    .and_then(|children| children.get(grandchild_index).copied())
                else {
                    continue;
                };
                // Drawer pills sit behind a clip wrapper (grandchildren):
                // repaint their indicator marker like direct-child pills.
                if let Ok((mut background, mut indicator, mut rail_indicator, indicator_style)) =
                    self.backgrounds.get_mut(grandchild)
                    && (indicator.is_some() || rail_indicator.is_some())
                {
                    sync_navigation_indicator(
                        &mut background,
                        indicator.as_deref_mut(),
                        rail_indicator.as_deref_mut(),
                        indicator_style,
                        selected,
                        scheme,
                        grandchild,
                        commands,
                    );
                }
                self.sync_text(
                    grandchild,
                    selected,
                    is_drawer,
                    label_behavior,
                    scheme,
                    disabled,
                );
            }
        }
    }

    /// Repaints one icon or label node.
    pub(super) fn sync_text(
        &mut self,
        entity: Entity,
        selected: bool,
        is_drawer: bool,
        label_behavior: Option<Md3NavigationLabelBehavior>,
        scheme: Option<&Md3ColorScheme>,
        disabled: bool,
    ) {
        let Ok((
            mut color,
            mut theme_color,
            icon,
            label,
            node,
            icon_selection,
            button_icon,
            text,
            font,
        )) = self.texts.get_mut(entity)
        else {
            return;
        };
        // `NavigationDestinationLabelBehavior.onlyShowSelected` fades the label
        // in and out with the 500 ms selection animation. The label always
        // stays laid out (`FadeTransition`, `navigation_bar.dart:934,971`);
        // its opacity is driven by `ThemeColorAlpha` from the surface
        // system, so the icon never jumps when the label appears.
        if label.is_some()
            && label_behavior.is_some()
            && let Some(mut node) = node
            && node.display != Display::Flex
        {
            node.display = Display::Flex;
        }
        // Swap the glyph of a destination that declares a distinct
        // `selectedIcon` (`NavigationDestination.selectedIcon`), together
        // with its fill: Flutter's selected codepoint is the filled
        // design, which Material Symbols paints at `FILL 1` of the same
        // codepoint (the `IconButton.selectedIcon` rule). The fill must
        // follow the swap even when both glyphs share one codepoint
        // (e.g. `Home` → `Home`), so the comparison covers the
        // variations as well as the marker.
        if let (Some(selection), Some(mut marker), Some(mut text)) =
            (icon_selection, button_icon, text)
        {
            let icon = if selected {
                selection.selected.as_ref().unwrap_or(&selection.unselected)
            } else {
                &selection.unselected
            };
            let filled = selected && selection.selected.is_some();
            let variations =
                crate::components::actions::buttons::surface::icon_font_variations(filled);
            let fill_stale = font
                .as_deref()
                .is_some_and(|font| font.font_variations != variations);
            if &marker.icon != icon || fill_stale {
                marker.icon = icon.clone();
                md3_icon_glyph(icon).clone_into(&mut text.0);
                if let Some(mut font) = font {
                    font.font_variations = variations;
                }
            }
        }
        // WP-29-1 (NAV-12): disabled content keeps its bound disabled role
        // and 38 % `ThemeColorAlpha`; selection repaints must not replace it.
        if disabled {
            return;
        }
        let role = if icon.is_some() {
            NavigationTextRole::Icon
        } else if label.is_some() {
            NavigationTextRole::Label
        } else {
            // Badge labels and the content entity of a custom destination
            // (md-nav WP-13, NAV-F4) carry neither marker: their colours
            // do not depend on the selection.
            return;
        };
        let token = match (selected, role) {
            (true, NavigationTextRole::Icon) => SemanticToken::OnSecondaryContainer,
            // Flutter paints drawer labels with `onSecondaryContainer`, while
            // bar and rail labels stay on `onSurface`.
            (true, NavigationTextRole::Label) if is_drawer => SemanticToken::OnSecondaryContainer,
            (true, NavigationTextRole::Label) => SemanticToken::OnSurface,
            (false, NavigationTextRole::Icon | NavigationTextRole::Label) => {
                SemanticToken::OnSurfaceVariant
            }
        };
        theme_color.0 = token;
        if let Some(scheme) = scheme {
            color.0 = scheme.color(token);
        }
    }
}

/// Re-solves a disabled destination's concrete paints on a theme
/// change: the label/icon `ThemeColorAlpha` bindings carry the
/// solved 38 % alpha (scheme-dependent), and a selected disabled
/// indicator paints the solved 12 % tint directly. Both are spawn
/// snapshots the activation-time `sync_text` deliberately keeps.
/// Gated on the theme change; writes land only on difference.
pub(crate) fn sync_navigation_disabled_system(
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    disabled_items: Query<(), With<Md3Disabled>>,
    mut texts: Query<
        (
            Entity,
            &mut TextColor,
            &mut ThemeColorAlpha,
            Option<&ThemeTextColor>,
            Option<&ThemeIconColor>,
        ),
        Or<(With<ThemeTextColor>, With<ThemeIconColor>)>,
    >,
    mut indicators: Query<
        (
            Entity,
            &mut BackgroundColor,
            Option<&Md3NavigationIndicator>,
            Option<&Md3NavigationRailIndicator>,
            Option<&ThemeBackgroundColor>,
        ),
        Or<(
            With<Md3NavigationIndicator>,
            With<Md3NavigationRailIndicator>,
        )>,
    >,
) {
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    let under_disabled = |mut entity: Entity| {
        for _ in 0..8 {
            if disabled_items.contains(entity) {
                return true;
            }
            let Ok(parent) = parents.get(entity) else {
                return false;
            };
            entity = parent.parent();
        }
        false
    };
    for (entity, mut color, mut alpha, text_binding, icon_binding) in &mut texts {
        // A zero alpha is a hidden (only-show-selected, unselected)
        // label: fresh spawns keep it at zero in both schemes.
        if alpha.0 == 0.0 || !under_disabled(entity) {
            continue;
        }
        let token = match (text_binding, icon_binding) {
            (Some(binding), _) => binding.0,
            (None, Some(binding)) => binding.0,
            (None, None) => continue,
        };
        let solved = srgb_matched_alpha(scheme.color(token), scheme.surface, 0.38);
        if alpha.0.to_bits() != solved.to_bits() {
            alpha.0 = solved;
            color.0 = scheme.color(token).with_alpha(solved);
        }
    }
    let disabled_container = disabled_color(&scheme, 0.12);
    for (entity, mut background, indicator, rail_indicator, binding) in &mut indicators {
        let selected = indicator.is_some_and(|marker| marker.selected)
            || rail_indicator.is_some_and(|marker| marker.selected);
        if selected
            && binding.is_none()
            && under_disabled(entity)
            && background.0 != disabled_container
        {
            background.0 = disabled_container;
        }
    }
}

/// Repaints the active pill of one destination item.
pub(super) fn sync_navigation_indicator(
    background: &mut BackgroundColor,
    indicator: Option<&mut Md3NavigationIndicator>,
    rail_indicator: Option<&mut Md3NavigationRailIndicator>,
    style: Option<&Md3NavigationIndicatorStyle>,
    selected: bool,
    scheme: Option<&Md3ColorScheme>,
    entity: Entity,
    commands: &mut Commands,
) {
    if let Some(indicator) = indicator {
        indicator.selected = selected;
    }
    if let Some(indicator) = rail_indicator {
        indicator.selected = selected;
    }
    let token = style.map_or(SemanticToken::SecondaryContainer, |style| style.token);
    if selected {
        background.0 = scheme.map_or(Color::NONE, |scheme| scheme.color(token));
        commands
            .entity(entity)
            .insert((ThemeBackgroundColor::new(token), Md3Selected));
    } else {
        background.0 = Color::NONE;
        commands.entity(entity).remove::<ThemeBackgroundColor>();
        commands.entity(entity).remove::<Md3Selected>();
    }
}

/// Observer that updates the owning navigation state, repaints every sibling
/// destination, and emits the change.
pub(super) fn on_navigation_item_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    disabled_items: Query<(), With<InteractionDisabled>>,
    md3_disabled_items: Query<(), With<Md3Disabled>>,
    mut bar_tooltips: Query<&mut Md3NavigationBarTooltip>,
    mut states: Query<&mut Md3NavigationState>,
    mut visuals: NavigationVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(item) = visuals.items.get(activate.entity) else {
        return;
    };
    // `bevy_ui_widgets` only gates the pointer path with
    // `InteractionDisabled` (`button.rs:60-113`). A semantic `Activate`
    // (accessibility click, keyboard activation, or an application trigger)
    // bypasses that gate, so the crate has to enforce the disabled contract on
    // its own selection observer too.
    if disabled_items.contains(activate.entity) || md3_disabled_items.contains(activate.entity) {
        return;
    }
    // A touch-family long press already showed the destination tooltip and
    // won Flutter's gesture arena over the tap, so this release must not
    // select (`widgets/raw_tooltip.dart:754-760`); keyboard and semantic
    // activations never set the latch and keep selecting as before.
    if let Ok(mut runtime) = bar_tooltips.get_mut(activate.entity)
        && runtime.long_pressed
    {
        runtime.long_pressed = false;
        runtime.pressed_secs = 0.0;
        runtime.press_pointer = None;
        runtime.rejected = false;
        return;
    }
    let index = item.index;
    // WP-4: items may nest below a scroll wrapper, so walk up to the
    // first ancestor carrying navigation state instead of assuming the
    // immediate parent is the owner.
    let mut owner = activate.entity;
    loop {
        let Ok(parent) = parents.get(owner) else {
            return;
        };
        owner = parent.parent();
        if states.get_mut(owner).is_ok() {
            break;
        }
    }
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if !state.select(index) {
        return;
    }

    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let label_behavior = visuals.label_behavior(owner);
    // Descendant search (WP-4): scrollable rails nest their items below
    // the scroll wrapper, so direct children alone would miss them.
    let siblings: Vec<Entity> = collect_descendants(&visuals.children, owner)
        .into_iter()
        .filter(|entity| visuals.items.contains(*entity))
        .collect();
    for sibling in siblings {
        visuals.sync_item(
            sibling,
            index,
            scheme.as_ref(),
            label_behavior,
            &mut commands,
        );
    }

    commands.trigger(Md3SelectionChanged {
        entity: owner,
        index,
    });
}

/// Observer that closes a navigation surface behind its scrim.
///
/// Like Flutter's modal barrier, activation only flips the owner's state;
/// the panel and scrim stay mounted while their close animation runs and
/// are hidden by the surface system when the progress reaches zero. The
/// scrim stops receiving pointer input via [`Pickable::IGNORE`] immediately.
pub(super) fn on_navigation_scrim_activated(
    activate: On<Activate>,
    scrims: Query<&Md3NavigationScrim>,
    barriers: Query<&Md3NavigationDrawerBarrier>,
    mut states: Query<&mut Md3NavigationState>,
    mut commands: Commands,
) {
    let Ok(scrim) = scrims.get(activate.entity) else {
        return;
    };
    if barriers
        .get(scrim.owner)
        .is_ok_and(|barrier| !barrier.dismissible)
    {
        return;
    }
    // The modal barrier's press also lands here as an activation after the
    // `RequestClose` path already dismissed the surface; only the first
    // dismissal reports `Md3Dismissed`.
    let changed = states
        .get_mut(scrim.owner)
        .is_ok_and(|mut state| state.set_drawer_open(false) | state.set_rail_expanded(false));
    if !changed {
        return;
    }
    commands.entity(activate.entity).insert(Pickable::IGNORE);
    commands.trigger(Md3Dismissed {
        entity: scrim.owner,
        reason: DismissReason::OutsideClick,
    });
}

/// Observer for the stock modal barrier's close request (Escape or a
/// barrier press on a modal drawer scrim).
///
/// Mirrors the dialog pattern: a non-dismissible drawer ignores the
/// request, and an already-closed drawer reports nothing (the barrier
/// press activation path dismisses it as an outside click).
pub(super) fn on_navigation_scrim_request_close(
    request: On<RequestClose>,
    scrims: Query<&Md3NavigationScrim>,
    barriers: Query<&Md3NavigationDrawerBarrier>,
    mut states: Query<&mut Md3NavigationState>,
    mut commands: Commands,
) {
    let Ok(scrim) = scrims.get(request.source) else {
        return;
    };
    if barriers
        .get(scrim.owner)
        .is_ok_and(|barrier| !barrier.dismissible)
    {
        return;
    }
    let changed = states
        .get_mut(scrim.owner)
        .is_ok_and(|mut state| state.set_drawer_open(false));
    if !changed {
        return;
    }
    commands.entity(request.source).insert(Pickable::IGNORE);
    commands.trigger(Md3Dismissed {
        entity: scrim.owner,
        reason: DismissReason::Escape,
    });
}

/// Walks up from `entity` to the drawer root owning a transition, if any.
pub(super) fn drawer_owner_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    has_drawer: impl Fn(Entity) -> bool,
) -> Option<Entity> {
    let mut current = entity;
    loop {
        if has_drawer(current) {
            return Some(current);
        }
        let Ok(parent) = parents.get(current) else {
            return None;
        };
        current = parent.parent();
    }
}

/// Sign of the horizontal drag that opens `owner`'s drawer: `1.0` when it is
/// docked to the left edge, `-1.0` when it is docked to the right edge.
fn drawer_open_direction(
    placements: &Query<&Md3NavigationDrawerPlacement>,
    owner: Entity,
    rtl: bool,
) -> f32 {
    let placement = placements.get(owner).copied().unwrap_or_default();
    if placement.docks_left(rtl) { 1.0 } else { -1.0 }
}

/// Drags a navigation drawer panel (Flutter's panel drag, `drawer.dart:742`).
///
/// The drag moves the settle progress directly; `drawer_open` follows the
/// half-way threshold like `drawerCallback`. The panel transform itself
/// is painted centrally by the surface sync from that same progress
/// (md-nav WP-15, NAV-13), so the translation slide and the opt-in
/// squeeze reveal share this drag path — including the finger-travel
/// geometry — unchanged. A closed drawer's 20 dp edge strip shares this
/// machinery through [`on_drawer_edge_strip_pointer_drag`], resolved via
/// its owner link instead of the hierarchy.
pub(super) fn on_drawer_pointer_drag(
    mut drag: On<PointerDrag>,
    parents: Query<&ChildOf>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut states: Query<&mut Md3NavigationState>,
    mut drawers: Query<&mut Md3NavigationDrawerTransition>,
    placements: Query<&Md3NavigationDrawerPlacement>,
    space: PointerSpace,
) {
    let distance = space.to_dp(drag.distance);
    let delta = space.to_dp(drag.delta);
    // A drawer follows horizontal travel only: a vertical-dominant drag
    // over the panel (content scrolling) is left unconsumed.
    let (primary_dp, cross_dp) = drag_axes(distance, true);
    if !axis_dominant(primary_dp, cross_dp) {
        return;
    }
    drag.propagate(false);
    let Some(owner) = drawer_owner_of(drag.entity, &parents, |e| drawers.get(e).is_ok()) else {
        return;
    };
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let factor = drawer_open_direction(&placements, owner, rtl);
    // Md3NavigationDrawerTransition::drag_by converts dp to progress by
    // the configured drawer width and applies the drag-start behaviour
    // (NAV-F6): Down replays the total distance, Start the delta.
    let delta_dp = delta.x * factor;
    let distance_dp = distance.x * factor;
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    let opened = {
        let Ok(mut transition) = drawers.get_mut(owner) else {
            return;
        };
        transition.drag_by(delta_dp, distance_dp, dt)
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.set_drawer_open(opened);
    }
}

/// Releases a drawer panel drag: fast flings follow the velocity, slow
/// releases settle to the nearer side (`drawer.dart › _settle`).
pub(super) fn on_drawer_pointer_drag_end(
    drag: On<PointerDragEnd>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut Md3NavigationState>,
    mut drawers: Query<&mut Md3NavigationDrawerTransition>,
) {
    let Some(owner) = drawer_owner_of(drag.entity, &parents, |e| drawers.get(e).is_ok()) else {
        return;
    };
    let open = {
        let Ok(mut transition) = drawers.get_mut(owner) else {
            return;
        };
        transition.end_drag()
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.set_drawer_open(open);
    }
}

/// Drags a closed drawer open from its 20 dp edge strip (Flutter's dismissed
/// edge detector, `drawer.dart:663-679`).
///
/// The strip is a sibling of the panel, so the owner comes from its
/// [`Md3NavigationDrawerEdgeStrip`] link; the progress/fling math is the
/// panel drag's ([`Md3NavigationDrawerTransition::drag_by`]). Dragging away
/// from the docked edge reveals the panel following the finger — in
/// squeeze mode the panel's scaled edge tracks the same travel
/// (md-nav WP-15, NAV-13).
pub(super) fn on_drawer_edge_strip_pointer_drag(
    mut drag: On<PointerDrag>,
    mut strips: Query<&mut Md3NavigationDrawerEdgeStrip>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut states: Query<&mut Md3NavigationState>,
    mut drawers: Query<&mut Md3NavigationDrawerTransition>,
    placements: Query<&Md3NavigationDrawerPlacement>,
    space: PointerSpace,
) {
    let distance = space.to_dp(drag.distance);
    let delta = space.to_dp(drag.delta);
    let (primary_dp, cross_dp) = drag_axes(distance, true);
    if !axis_dominant(primary_dp, cross_dp) {
        return;
    }
    let Ok(mut strip) = strips.get_mut(drag.entity) else {
        return;
    };
    if !strip.enabled {
        return;
    }
    let owner = strip.owner;
    // A keyboard/programmatic open keeps the strip hidden and inactive; only
    // a drag this strip already owns may continue past the half-way threshold
    // (where `drawer_open` flips while the finger is still down).
    if !strip.dragging && states.get(owner).is_ok_and(|state| state.drawer_open) {
        return;
    }
    strip.dragging = true;
    drag.propagate(false);
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let factor = drawer_open_direction(&placements, owner, rtl);
    let delta_dp = delta.x * factor;
    let distance_dp = distance.x * factor;
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    let opened = {
        let Ok(mut transition) = drawers.get_mut(owner) else {
            return;
        };
        transition.drag_by(delta_dp, distance_dp, dt)
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.set_drawer_open(opened);
    }
}

/// Releases an edge-strip drag with the panel drag's fling/settle logic
/// ([`Md3NavigationDrawerTransition::end_drag`]).
pub(super) fn on_drawer_edge_strip_pointer_drag_end(
    drag: On<PointerDragEnd>,
    mut strips: Query<&mut Md3NavigationDrawerEdgeStrip>,
    mut states: Query<&mut Md3NavigationState>,
    mut drawers: Query<&mut Md3NavigationDrawerTransition>,
) {
    let owner = {
        let Ok(mut strip) = strips.get_mut(drag.entity) else {
            return;
        };
        if !strip.dragging {
            return;
        }
        strip.dragging = false;
        strip.owner
    };
    let open = {
        let Ok(mut transition) = drawers.get_mut(owner) else {
            return;
        };
        transition.end_drag()
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.set_drawer_open(open);
    }
}

/// Vertical offset of a navigation-bar destination group, mirroring
/// `_NavigationDestinationLayoutDelegate` (`navigation_bar.dart:1124-1160`).
///
/// Flutter centres the icon alone at animation 0 and the icon+label group at
/// animation 1. The flex column already centres the group whenever the label
/// occupies space, so only the difference remains: `(1 - value) * extent / 2`
/// downwards. `label` is the destination's label node, if it has one, and its
/// extent is the item gap plus the label box (the `labelPadding` equivalent).
pub(super) fn bar_group_shift_dp<F: bevy::ecs::query::QueryFilter>(
    label: Option<Entity>,
    labels: &Query<
        (
            &mut Node,
            Option<&mut ThemeColorAlpha>,
            Option<&ComputedNode>,
        ),
        F,
    >,
    label_value: f32,
    token_label_height_dp: f32,
) -> f32 {
    let extent_dp = label.map_or(0.0, |label| {
        let Ok((label_node, _, computed)) = labels.get(label) else {
            return 0.0;
        };
        if label_node.display == Display::None {
            return 0.0;
        }
        // A zero height means the text has not been measured yet (no font),
        // so keep the token line height the delegate would see.
        let height_dp = computed
            .map(|computed| computed.size().y * computed.inverse_scale_factor())
            .filter(|height| *height > 0.0)
            .unwrap_or(token_label_height_dp);
        NAVIGATION_BAR_LABEL_GAP_DP + height_dp
    });
    (1.0 - label_value) * extent_dp * 0.5
}

/// Sets a navigation-bar destination group's vertical transform offset
/// (positive dp moves the group down), mirroring
/// `_NavigationDestinationLayoutDelegate` (`navigation_bar.dart:1124-1160`).
///
/// Flutter centres the icon alone while the label is hidden and the
/// icon+label group once the label is shown:
/// `iconY = size/2 - (icon/2 + label/2 * animation)`. The Bevy flex column
/// already centres the group whenever the label occupies space, so the
/// remaining offset is `(1 - label value) * label extent / 2`, applied to
/// the indicator pill (with its glyph) and to the label together. When the
/// label takes no space the extent is zero and no transform is needed.
pub(super) fn apply_bar_group_shift(
    target: Entity,
    offset_y_dp: f32,
    transforms: &mut Query<&mut UiTransform>,
    commands: &mut Commands,
) {
    let offset_y = Val::Px(offset_y_dp);
    if let Ok(mut transform) = transforms.get_mut(target) {
        if transform.translation.y != offset_y {
            transform.translation.y = offset_y;
        }
    } else if offset_y_dp != 0.0 {
        let mut transform = UiTransform::IDENTITY;
        transform.translation.y = offset_y;
        commands.entity(target).insert(transform);
    }
}

/// Paints one navigation indicator pill from its selection animation.
///
/// The pill width follows the indicator scale (`0.4 → 1.0` along the
/// emphasized curve, never below the 40 % floor while visible so the icon
/// keeps fitting), and its fill follows the 100 ms fade. While either
/// controller is in flight the theme token binding is dropped (it would
/// repaint the settled colour over the fade) and restored on settle.
pub(super) fn apply_destination_pill_visual(
    pill: Entity,
    background: &mut Mut<'_, BackgroundColor>,
    node: &mut Mut<'_, Node>,
    token: SemanticToken,
    scheme: Option<&Md3ColorScheme>,
    animation: &Md3DestinationSelectionAnimation,
    commands: &mut Commands,
) {
    let Some(scheme) = scheme else {
        return;
    };
    let base = scheme.color(token);
    // Compute the desired paint first, then write only on a difference:
    // a settled pill recomputes the same colour and width every frame, and
    // an unconditional assignment would mark the pill changed each frame.
    // The resting invisible pill keeps its full layout width; the paint is
    // what the dismissal scale hides.
    let (desired_color, desired_width) = if animation.is_settled_unselected() {
        (Color::NONE, Val::Px(animation.pill_width_dp))
    } else if animation.is_settled_selected() {
        (base, Val::Px(animation.pill_width_dp))
    } else {
        (
            base.with_alpha(base.alpha() * animation.fade),
            Val::Px(animation.pill_width_dp * animation.scale().max(0.4)),
        )
    };
    background.set_if_neq(BackgroundColor(desired_color));
    if node.width != desired_width {
        node.width = desired_width;
    }
    if animation.is_settled_selected() {
        if !animation.pill_token_active {
            commands
                .entity(pill)
                .insert(ThemeBackgroundColor::new(token));
        }
    } else if animation.pill_token_active {
        commands.entity(pill).remove::<ThemeBackgroundColor>();
    }
}
