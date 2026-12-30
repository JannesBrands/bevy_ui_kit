//! Tab visuals and the animated tab indicator system.

use super::animation::{
    Md3TabIndicatorColorAnimation, Md3TabIndicatorFill, Md3TabIndicatorSlide, Md3TabStripScroll,
    Md3TabTextAnimation, Md3TabsVisualSync, TAB_INDICATOR_DURATION, curves_ease,
};
use super::model::{Md3NavigationIndicator, Md3TabsStyle, Md3TabsVariant};
use super::tab_layout::{
    TabLayout, build_tab_layout, centered_tab_offset_for_layout, indicator_rect_at_value,
    indicator_rect_elastic_tap, reset_tab_indicator_node, set_tab_indicator_slide_geometry,
    sync_tab_indicator_token, tab_label_token, tab_layout_fingerprint, tab_overlay_tokens,
};
use super::tabs::{Md3TabItem, Md3TabLabel, Md3TabsState};
use super::visuals::collect_children;
use crate::core::a11y::Md3A11yMeta;
use crate::core::events::{Md3SelectionChanged, Md3TabTapped};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::Md3ScrollViewport;
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::{Md3RippleState, Md3StackedHighlights};
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeBackgroundColor, ThemeTextColor, ThemeTextColorAnimated,
    resolve_scheme,
};
use crate::{f32_to_usize, usize_to_f32};
use bevy::color::{Color, Mix};
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::change_detection::DetectChangesMut as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, ComputedNode, InteractionDisabled, Node, ScrollPosition, UiGlobalTransform,
};
use bevy::ui_widgets::{Activate, SelectedTab, ValueChange};
use bevy_ui_foundation::{
    ScrollDecelerationRate, ScrollPhysics, ScrollSpringSimulation, TickerGate,
};
use std::collections::HashMap;

/// Queries used to repaint every rendered tab of one strip.
#[derive(SystemParam)]
pub(crate) struct TabVisuals<'w, 's> {
    pub(super) items: Query<'w, 's, &'static Md3TabItem>,
    pub(super) metas: Query<'w, 's, &'static mut Md3A11yMeta>,
    pub(super) children: Query<'w, 's, &'static Children>,
    pub(super) backgrounds: Query<
        'w,
        's,
        (
            Entity,
            &'static mut BackgroundColor,
            Option<&'static mut Md3NavigationIndicator>,
            Option<&'static mut Node>,
            Option<&'static mut Md3TabIndicatorSlide>,
            Option<&'static Md3TabIndicatorFill>,
            Option<&'static mut Md3TabIndicatorColorAnimation>,
        ),
    >,
    pub(super) texts: Query<'w, 's, (&'static mut TextColor, &'static mut ThemeTextColor)>,
    pub(super) tab_nodes: Query<'w, 's, (&'static Md3TabItem, &'static ComputedNode)>,
    pub(super) globals: Query<'w, 's, &'static UiGlobalTransform>,
    pub(super) label_nodes: Query<'w, 's, (Entity, &'static ComputedNode), With<Md3TabLabel>>,
    /// Per-tab `InkWell` runtime owned by the slot: the selection sync
    /// re-resolves its overlay roles and `selected` flag whenever the
    /// selection moves (Flutter resolves `overlayColor` against the
    /// live selected state).
    pub(super) ripples: Query<'w, 's, &'static mut Md3RippleState>,
    pub(super) stacked: Query<'w, 's, &'static mut Md3StackedHighlights>,
    pub(super) interactions: Query<'w, 's, &'static mut Md3InteractionState>,
}

impl TabVisuals<'_, '_> {
    /// Repaints every tab of `owner` for `active_index`.
    ///
    /// `from_value` is the fractional position the visuals last settled at;
    /// when a slide is still in flight its current interpolated fractional
    /// position wins, so A→B→C retargets continue from where the bar is
    /// instead of teleporting to a tab centre.
    ///
    /// The from-rect is written to the indicator `Node` synchronously here
    /// (same frame as the selection), removing the first-frame flash at the
    /// resting centre.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive widget visual synchronisation step"
    )]
    pub(super) fn sync_strip(
        &mut self,
        owner: Entity,
        active_index: usize,
        variant: Md3TabsVariant,
        style: Md3TabsStyle,
        theme: Option<&Md3Theme>,
        scheme_cache: Option<&mut Md3SchemeCache>,
        from_value: f32,
        layout: Option<&TabLayout>,
        commands: &mut Commands,
    ) {
        // Through the shared cache (Wave-4 sweep follow-up): a state
        // mismatch repaint must not regenerate the 43-role scheme unless
        // the theme key actually changed.
        let scheme = theme.map(|theme| resolve_scheme(theme, scheme_cache));
        let rtl = theme.is_some_and(|theme| theme.direction.is_rtl());
        let mode = style.resolved_indicator_animation(variant);
        let duration_secs = theme.map_or(0.0, |theme| {
            if theme.reduced_motion {
                0.0
            } else {
                TAB_INDICATOR_DURATION.as_secs_f32()
            }
        });
        let siblings = collect_children(&self.children, owner);
        // Capture the fractional position of any slide still in flight;
        // deferred commands from a same-frame double activation simply fall
        // back to `from_value` (the last index the visuals settled at).
        let mut effective_from = from_value;
        // Flutter's `previousIndex` for the new slide: the tab the
        // selection is leaving (the in-flight slide's own target when
        // interrupting, so a retarget continues from the fractional
        // position but stretches from the interrupted destination).
        let mut effective_from_index = f32_to_usize(from_value.round().max(0.0));
        for sibling in &siblings {
            let descendants = collect_children(&self.children, *sibling);
            for descendant in descendants {
                if let Ok((_, _, _, _, Some(slide), _, _)) = self.backgrounds.get(descendant) {
                    effective_from = slide.current_value();
                    effective_from_index = slide.to_index;
                }
            }
        }
        for sibling in siblings {
            let Ok(tab_item) = self.items.get(sibling) else {
                continue;
            };
            let selected = tab_item.index == active_index;
            // The slot's InkWell overlay resolves against the live
            // selection (primary tabs hover/focus with `primary` only
            // while selected), so re-resolve its fade tokens, ripple
            // fallback token, and interaction flag with the repaint.
            let (hover_focus_token, pressed_token) = tab_overlay_tokens(variant, selected);
            if let Ok(mut ripple) = self.ripples.get_mut(sibling) {
                ripple.state_layer_token = hover_focus_token;
            }
            if let Ok(mut stacked) = self.stacked.get_mut(sibling) {
                stacked.hover_token = Some(hover_focus_token);
                stacked.focus_token = Some(hover_focus_token);
                stacked.pressed_token = Some(pressed_token);
            }
            if let Ok(mut interaction) = self.interactions.get_mut(sibling) {
                interaction.selected = selected;
            }
            if selected {
                commands.entity(sibling).insert(Md3Selected);
                commands.entity(owner).insert(SelectedTab(Some(sibling)));
            } else {
                commands.entity(sibling).remove::<Md3Selected>();
            }
            // Keep the accessibility selection in step with the visual
            // one (spawn only seeds `Md3A11yMeta::selected`). The meta
            // rides the content child that carries the tab semantics
            // (Flutter's `Semantics` around the shrink-wrapped label), so
            // sync the slot's direct children alongside the slot itself.
            let mut meta_entities = vec![sibling];
            if let Ok(children) = self.children.get(sibling) {
                meta_entities.extend(children.iter().copied());
            }
            for meta_entity in meta_entities {
                if let Ok(mut meta) = self.metas.get_mut(meta_entity)
                    && meta.selected != selected
                {
                    meta.selected = selected;
                }
            }

            // Repaint targets live at two depths now: the indicator is a
            // direct slot child, while the icon/label texts sit under the
            // content child. Walk both levels.
            let mut descendants = collect_children(&self.children, sibling);
            let direct_children = descendants.clone();
            for child in direct_children {
                descendants.extend(collect_children(&self.children, child));
            }
            for descendant in descendants {
                if let Ok((_, mut background, Some(mut indicator), mut node, slide, _, _)) =
                    self.backgrounds.get_mut(descendant)
                {
                    // The selection flag flips immediately, like Flutter's
                    // `TabController`. The bar itself keeps the primary fill
                    // while it slides; only the outgoing tab loses it.
                    indicator.selected = selected;
                    commands
                        .entity(descendant)
                        .remove::<Md3TabIndicatorColorAnimation>();
                    if slide.is_some() {
                        // An interrupted slide may have left the node at an
                        // interpolated rect. Restore the resting geometry so a
                        // later reduced-motion selection cannot reuse it; the
                        // selected branch below immediately rewrites the
                        // captured from-rect when a new slide starts.
                        if let Some(node) = node.as_deref_mut() {
                            reset_tab_indicator_node(
                                node,
                                variant,
                                style.indicator_size,
                                layout.and_then(|layout| layout.rect_for(tab_item.index)),
                                style.resolved_label_padding_dp(),
                                style.resolved_indicator_padding_x_dp(),
                            );
                        }
                        commands.entity(descendant).remove::<Md3TabIndicatorSlide>();
                    }
                    if selected {
                        if let Some(scheme) = scheme {
                            background.0 = scheme.color(variant.indicator_token());
                        }
                        commands.entity(descendant).insert((
                            ThemeBackgroundColor::new(variant.indicator_token()),
                            Md3Selected,
                        ));
                        if duration_secs > 0.0
                            && (effective_from - usize_to_f32(active_index)).abs() > f32::EPSILON
                        {
                            // Apply the from-rect in this same frame so the
                            // bar never flashes at the resting centre. The
                            // elastic tap effect starts at the previous
                            // tab's rect and stretches directly towards
                            // the destination, even across several tabs.
                            let rect = layout.and_then(|layout| {
                                if mode.is_elastic() {
                                    indicator_rect_elastic_tap(
                                        layout,
                                        effective_from_index,
                                        active_index,
                                        effective_from,
                                        variant,
                                        rtl,
                                        style.indicator_size,
                                        style.resolved_label_padding_dp(),
                                        style.resolved_indicator_padding_x_dp(),
                                    )
                                } else {
                                    indicator_rect_at_value(
                                        layout,
                                        effective_from,
                                        usize_to_f32(active_index),
                                        variant,
                                        mode,
                                        rtl,
                                        style.indicator_size,
                                        style.resolved_label_padding_dp(),
                                        style.resolved_indicator_padding_x_dp(),
                                    )
                                }
                            });
                            if let (Some(node), Some(layout)) = (node.as_deref_mut(), layout)
                                && let Some((left, width)) = rect
                                && let Some(host) = layout.rect_for(active_index)
                            {
                                let center = f32::mul_add(width, 0.5, left) - host.left;
                                set_tab_indicator_slide_geometry(node, variant, center, width);
                            }
                            commands.entity(descendant).insert(Md3TabIndicatorSlide {
                                from_value: effective_from,
                                from_index: effective_from_index,
                                to_index: active_index,
                                elapsed_secs: 0.0,
                                duration_secs,
                                variant,
                                mode,
                                rtl,
                                size: style.indicator_size,
                                label_padding_dp: style.resolved_label_padding_dp(),
                                indicator_padding_x_dp: style.resolved_indicator_padding_x_dp(),
                            });
                        }
                    } else {
                        background.0 = Color::NONE;
                        commands.entity(descendant).remove::<ThemeBackgroundColor>();
                        commands.entity(descendant).remove::<Md3Selected>();
                    }
                }
                if let Ok((mut color, mut theme_color)) = self.texts.get_mut(descendant) {
                    let token = tab_label_token(variant, style, selected);
                    theme_color.0 = token;
                    if let Some(scheme) = scheme {
                        let target = scheme.color(token);
                        if duration_secs > 0.0 {
                            // Keep the theme token (theme changes still resolve)
                            // and let the state-layer system, which runs after
                            // `sync_theme_colors_system`, own the blended
                            // `TextColor` until the controller settles.
                            commands.entity(descendant).insert((
                                Md3TabTextAnimation {
                                    from: color.0,
                                    token,
                                    elapsed_secs: 0.0,
                                    duration_secs,
                                },
                                ThemeTextColorAnimated,
                            ));
                        } else {
                            color.0 = target;
                            commands
                                .entity(descendant)
                                .remove::<(Md3TabTextAnimation, ThemeTextColorAnimated)>();
                        }
                    }
                }
            }
        }
    }
}

impl TabVisuals<'_, '_> {
    /// Positions the strip at a host-pager fractional value (WP-7, N-19):
    /// selection visuals snap to the rounded tab instantly, the
    /// indicator rect is placed directly at `value`, and label colours
    /// blend by distance to the adjacent tabs.
    #[allow(clippy::too_many_arguments, reason = "mirrors sync_strip parameters")]
    pub(super) fn apply_fractional(
        &mut self,
        owner: Entity,
        value: f32,
        variant: Md3TabsVariant,
        style: Md3TabsStyle,
        theme: Option<&Md3Theme>,
        scheme_cache: Option<&mut Md3SchemeCache>,
        layout: Option<&TabLayout>,
        commands: &mut Commands,
    ) {
        let (Some(theme), Some(layout)) = (theme, layout) else {
            return;
        };
        let scheme = resolve_scheme(theme, scheme_cache);
        let rtl = theme.direction.is_rtl();
        let scheme = &scheme;
        let Some(min_index) = layout.rects.iter().map(|rect| rect.index).min() else {
            return;
        };
        let max_index = layout
            .rects
            .iter()
            .map(|rect| rect.index)
            .max()
            .unwrap_or(min_index);
        let value = value.clamp(usize_to_f32(min_index), usize_to_f32(max_index));
        let round_index = f32_to_usize(value.round()).clamp(min_index, max_index);
        // Instant selection sync at the rounded tab (no slide: theme
        // None collapses the duration inside sync_strip).
        self.sync_strip(
            owner,
            round_index,
            variant,
            style,
            None,
            None,
            value,
            Some(layout),
            commands,
        );
        let mode = style.resolved_indicator_animation(variant);
        let selected_color = scheme.color(tab_label_token(variant, style, true));
        let unselected_color = scheme.color(tab_label_token(variant, style, false));
        let siblings = collect_children(&self.children, owner);
        for sibling in siblings {
            let Ok(tab_item) = self.items.get(sibling) else {
                continue;
            };
            let tab_index = tab_item.index;
            let weight = (1.0 - (value - usize_to_f32(tab_index)).abs()).clamp(0.0, 1.0);
            let blended = unselected_color.mix(&selected_color, weight);
            let mut descendants = collect_children(&self.children, sibling);
            let direct = descendants.clone();
            for child in direct {
                descendants.extend(collect_children(&self.children, child));
            }
            for descendant in descendants {
                if tab_index == round_index
                    && let Ok((_, mut background, Some(_), Some(mut node), _, _, _)) =
                        self.backgrounds.get_mut(descendant)
                {
                    if let Some((left, width)) = indicator_rect_at_value(
                        layout,
                        value,
                        value,
                        variant,
                        mode,
                        rtl,
                        style.indicator_size,
                        style.resolved_label_padding_dp(),
                        style.resolved_indicator_padding_x_dp(),
                    ) && let Some(host) = layout.rect_for(round_index)
                    {
                        let center = f32::mul_add(width, 0.5, left) - host.left;
                        set_tab_indicator_slide_geometry(&mut node, variant, center, width);
                    }
                    background.0 = scheme.color(variant.indicator_token());
                    commands.entity(descendant).remove::<Md3TabIndicatorSlide>();
                }
                if let Ok((mut color, _)) = self.texts.get_mut(descendant) {
                    color.0 = blended;
                    commands
                        .entity(descendant)
                        .remove::<(Md3TabTextAnimation, ThemeTextColorAnimated)>();
                }
            }
        }
    }
}

/// Observer that updates the owning tab strip state and emits the change.
///
/// The visual repaint itself lives in
/// `advance_tab_indicator_animations_system`, which detects the state change
/// against `Md3TabsVisualSync` — the single path shared with native
/// `ValueChange` requests and programmatic `Md3TabsState` replacement, so
/// the three entry points can never double-fire or desync.
pub(super) fn on_tab_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    disabled_tabs: Query<(), With<InteractionDisabled>>,
    md3_disabled_tabs: Query<(), With<Md3Disabled>>,
    items: Query<&Md3TabItem>,
    mut states: Query<&mut Md3TabsState>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    // A semantic `Activate` bypasses the pointer-only `InteractionDisabled`
    // gate in `bevy_ui_widgets`, so the tab observer enforces the disabled
    // contract itself, like the navigation destination observer.
    if disabled_tabs.contains(activate.entity) || md3_disabled_tabs.contains(activate.entity) {
        return;
    }
    let index = item.index;
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    let owner = parent.parent();
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    // Re-tapping the already-selected tab still reports the tap
    // (Flutter `TabBar.onTap`, `material/tabs.dart:1362,1892-1896`).
    commands.trigger(Md3TabTapped {
        entity: owner,
        index,
    });
    if !state.select(index) {
        return;
    }

    // Mirror the MD3 selection into the strip's `SelectedTab` so hosts
    // reading the native selection mirror see the active tab.
    commands
        .entity(owner)
        .insert(SelectedTab(Some(activate.entity)));

    commands.trigger(Md3SelectionChanged {
        entity: owner,
        index,
    });
}

/// Observer that forwards a focused `NumpadEnter` press to the tab's
/// `Activate` observer.
///
/// Flutter's default shortcuts map `numpadEnter` to `ActivateIntent`
/// alongside `enter` (`widgets/app.dart:1274-1276`), which an
/// `InkWell` answers with its tap handler. Bevy's button observer
/// handles only `Enter`/`Space`, so without this bridge the numpad
/// key would select nothing in a dispatched app (#350). The disabled
/// gate lives in [`on_tab_activated`], reached through the triggered
/// `Activate`.
pub(super) fn on_tab_numpad_activated(
    mut input: On<FocusedInput<KeyboardInput>>,
    mut commands: Commands,
) {
    if input.input.key_code != KeyCode::NumpadEnter
        || input.input.state != ButtonState::Pressed
        || input.input.repeat
    {
        return;
    }
    input.propagate(false);
    commands.trigger(Activate {
        entity: input.focused_entity,
    });
}

/// Observer that mirrors host `ValueChange` selection requests into
/// [`Md3TabsState`].
///
/// The strip itself no longer carries Bevy's `TabList` widget (its
/// roving tabindex is not Flutter's per-tab focus, #350); hosts that
/// still emit the native selection request are adopted here. Adopting
/// only updates [`Md3TabsState`]; the advance system repaints from
/// the change. The event fires only when the index actually moved,
/// so the paths never double-fire.
pub(super) fn on_md3_tablist_value_changed(
    change: On<ValueChange<Option<Entity>>>,
    items: Query<&Md3TabItem>,
    mut states: Query<&mut Md3TabsState>,
    mut commands: Commands,
) {
    let Some(tab_entity) = change.value else {
        return;
    };
    let Ok(item) = items.get(tab_entity) else {
        return;
    };
    let index = item.index;
    let owner = change.source;
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if !state.select(index) {
        return;
    }

    commands.trigger(Md3SelectionChanged {
        entity: owner,
        index,
    });
}

/// Scrolls a focused tab into view in a scrollable strip, without
/// selecting it.
///
/// Flutter's sequential traversal requests the newly focused node
/// with a keep-visible alignment (`focus_traversal.dart:601-634`
/// forward, `:657-663` backward, and the directional twin at
/// `:1232-1263`), so tabbing or arrowing to an offscreen tab pans
/// the strip just enough to reveal it. Selection centring is a
/// separate behaviour (`_scrollToCurrentIndex`, `tabs.dart:1830`)
/// and stays in [`advance_tab_indicator_animations_system`]. The
/// reveal is instant, matching `ensureVisible`'s default zero
/// duration, and writes only when the focused tab is actually
/// outside the visible window; the system itself runs only on
/// frames where [`InputFocus`] changed. Pointer-acquired focus
/// never reveals: Flutter only scrolls for traversal requests,
/// and a tap that focuses a tab must not pan the strip (the
/// `Md3FocusRingPolicy` pointer latch is the kit's record of that
/// distinction; any key press clears it in the traversal system,
/// which this system is ordered after).
pub(crate) fn reveal_focused_tab_in_scrollable_strip_system(
    focus: Option<Res<InputFocus>>,
    policy: Option<Res<crate::core::a11y::Md3FocusRingPolicy>>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    items: Query<&Md3TabItem>,
    visuals: TabVisuals,
    mut strips: Query<
        (
            Option<&Md3TabsStyle>,
            &mut Md3ScrollViewport,
            Option<&mut ScrollPosition>,
            &ComputedNode,
        ),
        With<Md3TabStripScroll>,
    >,
) {
    let (Some(focus), Some(theme)) = (focus, theme) else {
        return;
    };
    if !focus.is_changed() || policy.is_some_and(|policy| policy.pointer_focus) {
        return;
    }
    let Some(slot) = focus.get() else {
        return;
    };
    let Ok(item) = items.get(slot) else {
        return;
    };
    let Ok(parent) = parents.get(slot) else {
        return;
    };
    let strip = parent.parent();
    let Ok((style, mut viewport, scroll_position, strip_node)) = strips.get_mut(strip) else {
        return;
    };
    let content_hint = viewport.content_size.x;
    let Some(layout) = build_tab_layout(
        strip,
        strip_node,
        &visuals.children,
        &visuals.tab_nodes,
        &visuals.globals,
        &visuals.label_nodes,
        theme.direction.is_rtl(),
        content_hint,
    ) else {
        return;
    };
    let Some(rect) = layout.rect_for(item.index) else {
        return;
    };
    let declared_viewport = viewport.viewport_size.x;
    let viewport_width = if declared_viewport > 0.0 {
        declared_viewport
    } else {
        strip_node.content_size().x * strip_node.inverse_scale_factor
    };
    if !viewport_width.is_finite()
        || viewport_width <= 0.0
        || layout.content_width <= viewport_width
    {
        return;
    }
    // Same scroll-content coordinate adjustment as the selection
    // centring (`centered_tab_offset_for_layout`): measured rects
    // carry the full leading inset, scroll offsets only the excess
    // over `TabBar.padding`'s start inset.
    let padding_start = style.map_or(0.0, |style| style.resolved_padding_horizontal_dp());
    let padding_start = if padding_start.is_finite() && padding_start > 0.0 {
        padding_start
    } else {
        0.0
    };
    let leading_excess = (layout.leading_offset_dp - padding_start).max(0.0);
    let left = rect.left - leading_excess;
    let right = left + rect.width;
    let current_x = scroll_position
        .as_deref()
        .map_or(viewport.offset.x, |position| position.0.x);
    if !current_x.is_finite() {
        return;
    }
    let desired = if right > current_x + viewport_width {
        right - viewport_width
    } else if left < current_x {
        left
    } else {
        return;
    };
    let max_offset = (layout.content_width - viewport_width).max(0.0);
    let desired = desired.clamp(0.0, max_offset);
    if (desired - current_x).abs() <= 0.01 {
        return;
    }
    viewport.offset.x = desired;
    if let Some(mut position) = scroll_position
        && (position.0.x - desired).abs() > 0.01
    {
        position.0.x = desired;
    }
}

/// Advances the tab active-indicator slide, the strip's selection scroll, and
/// the tab label colour blend.
///
/// Flutter's `TabController` animates a fractional index over
/// `kTabScrollDuration` (300 ms, [`TAB_INDICATOR_DURATION`],
/// `material/constants.dart:51`) with `Curves.ease`
/// (`material/tab_controller.dart:262`).
///
/// The `TabBar` lerps the indicator rect between the tabs adjacent to that
/// fractional value (`material/tabs.dart` ›
/// `_IndicatorPainter._applyLinearEffect`), and a scrollable `TabBar` pans
/// the selected tab to the viewport centre over the same duration and curve
/// (`material/tabs.dart:1833`).
///
/// The label colour blends with the same controller value. All three are
/// sampled here from that one eased progress.
///
/// Selection changes are detected against [`Md3TabsVisualSync`] so clicks,
/// native `ValueChange` requests, and programmatic `Md3TabsState`
/// replacement all repaint through the single `sync_strip` path.
///
/// A zero or non-finite frame delta freezes every animator (the current
/// geometry is still applied); Reduced Motion snaps all three to their end
/// state.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(crate) fn advance_tab_indicator_animations_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    ticker_gate: TickerGate,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut commands: Commands,
    parents: Query<&ChildOf>,
    mut visuals: TabVisuals,
    mut strips: Query<(
        Entity,
        &Md3TabsState,
        Option<&Md3TabsStyle>,
        Option<&mut Md3TabsVisualSync>,
        Option<&mut Md3ScrollViewport>,
        Option<&mut Md3TabStripScroll>,
        Option<&mut ScrollPosition>,
        &ComputedNode,
    )>,
    mut layout_cache: Local<HashMap<Entity, (u64, TabLayout)>>,
    mut seen_strips: Local<Vec<Entity>>,
    mut measured_strips: Local<Vec<Entity>>,
) {
    let Some(theme) = theme else {
        return;
    };
    // Resolved lazily through the shared cache on the first painted
    // indicator below: a frame without tab visuals never generates the
    // 43-role scheme.
    let mut scheme_cell = None;
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.reduced_motion;
    let rtl = theme.direction.is_rtl();
    let duration_secs = TAB_INDICATOR_DURATION.as_secs_f32();

    // Pre-pass: collect each strip's measured layout and declared content
    // width, and repaint any strip whose `Md3TabsState` no longer matches
    // the visuals (observer-driven and programmatic changes alike).
    //
    // Layouts are cached per strip and rebuilt only when
    // `tab_layout_fingerprint` moves (measured sizes/globals, tab set,
    // declared content, direction). The measurements themselves are the
    // previous frame's `ComputedNode`/`UiGlobalTransform` values — layout
    // ran after the last system pass — which is the same one-frame lag
    // every `ComputedNode` reader in this crate has; moving this system
    // to a post-layout schedule is a core scheduling decision.
    seen_strips.clear();
    // Strips whose resting indicator has to follow a new measurement.
    measured_strips.clear();
    for (strip, state, style, tracker, viewport, scroll, _, strip_node) in &mut strips {
        seen_strips.push(strip);
        let mut viewport = viewport;
        if let (Some(viewport), Some(mut scroll)) = (viewport.as_deref_mut(), scroll) {
            // The strip can only scroll as far as its viewport knows the
            // content. An extent that the host declared stays.
            let measured = strip_node.content_size().x * strip_node.inverse_scale_factor;
            let declared = viewport.content_size.x;
            let own = declared <= 0.0 || (declared - scroll.measured_content_width).abs() < 0.01;
            if own && measured > 0.0 && (measured - declared).abs() > 0.01 {
                viewport.content_size.x = measured;
                scroll.measured_content_width = measured;
            }
        }
        let content_hint = viewport.as_ref().map_or(0.0, |vp| vp.content_size.x);
        let fingerprint = tab_layout_fingerprint(
            strip,
            strip_node,
            &visuals.children,
            &visuals.tab_nodes,
            &visuals.globals,
            &visuals.label_nodes,
            rtl,
            content_hint,
        );
        let fresh = fingerprint.is_some_and(|fp| {
            layout_cache
                .get(&strip)
                .is_some_and(|(cached, _)| *cached == fp)
        });
        if !fresh {
            match (
                fingerprint,
                build_tab_layout(
                    strip,
                    strip_node,
                    &visuals.children,
                    &visuals.tab_nodes,
                    &visuals.globals,
                    &visuals.label_nodes,
                    rtl,
                    content_hint,
                ),
            ) {
                (Some(fp), Some(layout)) => {
                    layout_cache.insert(strip, (fp, layout));
                    if state.fractional_value.is_none() {
                        measured_strips.push(strip);
                    }
                }
                _ => {
                    layout_cache.remove(&strip);
                }
            }
        }
        if let Some(mut tracker) = tracker
            && (tracker.selected_index != state.selected_index
                || tracker.variant != state.variant
                || tracker.scrollable != state.scrollable
                || tracker.fractional_value != state.fractional_value
                || state.fractional_value.is_some())
        {
            let cached_layout = layout_cache.get(&strip).map(|(_, layout)| layout);
            if let Some(fractional) = state.fractional_value {
                // WP-7 (N-19): host-pager fractional positioning.
                visuals.apply_fractional(
                    strip,
                    fractional,
                    state.variant,
                    style.copied().unwrap_or_default(),
                    Some(&theme),
                    scheme_cache.as_deref_mut(),
                    cached_layout,
                    &mut commands,
                );
            } else {
                let from_value = tracker
                    .fractional_value
                    .unwrap_or_else(|| usize_to_f32(tracker.selected_index));
                visuals.sync_strip(
                    strip,
                    state.selected_index,
                    state.variant,
                    style.copied().unwrap_or_default(),
                    Some(&theme),
                    scheme_cache.as_deref_mut(),
                    from_value,
                    cached_layout,
                    &mut commands,
                );
            }
            // The repaint above owns the geometry in this frame.
            measured_strips.retain(|measured| *measured != strip);
            tracker.selected_index = state.selected_index;
            tracker.variant = state.variant;
            tracker.scrollable = state.scrollable;
            tracker.fractional_value = state.fractional_value;
        }
    }
    layout_cache.retain(|strip, _| seen_strips.contains(strip));

    for (entity, mut background, indicator, node, slide, fill, animation) in
        &mut visuals.backgrounds
    {
        let (Some(indicator), Some(fill)) = (indicator, fill) else {
            continue;
        };
        let fill = *fill;
        // The tabs are only measured after their first layout, and again when
        // a label or the strip changes its size.
        let mut node = node;
        if slide.is_none()
            && let Some(node) = node.as_mut()
            && let Ok(tab) = parents.get(entity).map(ChildOf::parent)
            && let Ok(strip) = parents.get(tab).map(ChildOf::parent)
            && measured_strips.contains(&strip)
            && let Some((_, layout)) = layout_cache.get(&strip)
            && let Ok((item, _)) = visuals.tab_nodes.get(tab)
            && let Ok((_, state, style, ..)) = strips.get(strip)
        {
            let style = style.copied().unwrap_or_default();
            let mut resting = (**node).clone();
            reset_tab_indicator_node(
                &mut resting,
                state.variant,
                style.indicator_size,
                layout.rect_for(item.index),
                style.resolved_label_padding_dp(),
                style.resolved_indicator_padding_x_dp(),
            );
            node.set_if_neq(resting);
        }
        // `TickerMode` gate (ANIM-15/MOT-01): a muted tab strip keeps its
        // painted indicator geometry/colour while slide and colour clocks
        // accrue wall time; resume jumps to the accrued position. Discrete
        // or non-animated strips still keep their current fill.
        if !ticker_gate.allows(entity) {
            if let Some(mut slide) = slide {
                if delta_secs.is_finite() && delta_secs > 0.0 {
                    slide.elapsed_secs = (slide.elapsed_secs + delta_secs).min(slide.duration_secs);
                }
            } else if let Some(mut animation) = animation
                && delta_secs.is_finite()
                && delta_secs > 0.0
            {
                animation.elapsed_secs =
                    (animation.elapsed_secs + delta_secs).min(animation.duration_secs);
            }
            continue;
        }
        let target = if indicator.selected {
            scheme_cell
                .get_or_insert_with(|| resolve_scheme(&theme, scheme_cache.as_deref_mut()))
                .color(fill.token)
        } else {
            Color::NONE
        };

        if let Some(mut slide) = slide {
            // A sliding bar keeps its primary fill; only its rect changes.
            if background.0 != target {
                background.0 = target;
            }
            let Some(mut node) = node else {
                commands.entity(entity).remove::<Md3TabIndicatorSlide>();
                continue;
            };
            if reduced_motion || slide.duration_secs <= 0.0 {
                slide.elapsed_secs = slide.duration_secs;
            } else if delta_secs.is_finite() && delta_secs > 0.0 {
                slide.elapsed_secs = (slide.elapsed_secs + delta_secs).min(slide.duration_secs);
            }
            let progress = if slide.duration_secs <= 0.0 {
                1.0
            } else {
                (slide.elapsed_secs / slide.duration_secs).clamp(0.0, 1.0)
            };
            let strip_layout = parents
                .get(entity)
                .ok()
                .and_then(|tab_parent| parents.get(tab_parent.parent()).ok())
                .and_then(|strip_parent| layout_cache.get(&strip_parent.parent()))
                .map(|(_, layout)| layout);
            if progress >= 1.0 {
                reset_tab_indicator_node(
                    &mut node,
                    slide.variant,
                    slide.size,
                    strip_layout.and_then(|layout| layout.rect_for(slide.to_index)),
                    slide.label_padding_dp,
                    slide.indicator_padding_x_dp,
                );
                commands.entity(entity).remove::<Md3TabIndicatorSlide>();
            } else if let (Some(layout), Some(host)) = (
                strip_layout,
                strip_layout.and_then(|layout| layout.rect_for(slide.to_index)),
            ) && let Some((left, width)) = if slide.mode.is_elastic() {
                // Tap-initiated elastic (`indexIsChanging`): stretch
                // directly between the previous and destination tab
                // rects, however many tabs the jump spans.
                indicator_rect_elastic_tap(
                    layout,
                    slide.from_index,
                    slide.to_index,
                    slide.current_value(),
                    slide.variant,
                    slide.rtl,
                    slide.size,
                    slide.label_padding_dp,
                    slide.indicator_padding_x_dp,
                )
            } else {
                indicator_rect_at_value(
                    layout,
                    slide.current_value(),
                    usize_to_f32(slide.to_index),
                    slide.variant,
                    slide.mode,
                    slide.rtl,
                    slide.size,
                    slide.label_padding_dp,
                    slide.indicator_padding_x_dp,
                )
            } {
                let center = f32::mul_add(width, 0.5, left) - host.left;
                set_tab_indicator_slide_geometry(&mut node, slide.variant, center, width);
            }
            continue;
        }

        if let Some(mut animation) = animation {
            if reduced_motion {
                animation.elapsed_secs = animation.duration_secs;
            } else if delta_secs.is_finite() && delta_secs > 0.0 {
                animation.elapsed_secs =
                    (animation.elapsed_secs + delta_secs).min(animation.duration_secs);
            }
            let next = animation.color();
            if background.0 != next {
                background.0 = next;
            }
            if animation.is_settled() {
                if background.0 != target {
                    background.0 = target;
                }
                sync_tab_indicator_token(&mut commands, entity, fill.token, target != Color::NONE);
                commands
                    .entity(entity)
                    .remove::<Md3TabIndicatorColorAnimation>();
            }
        } else if background.0 != target {
            // A theme change moved the target while no fade was in flight:
            // start one from the currently rendered colour.
            let fill_duration = if reduced_motion { 0.0 } else { duration_secs };
            if fill_duration <= 0.0 {
                background.0 = target;
                sync_tab_indicator_token(&mut commands, entity, fill.token, target != Color::NONE);
            } else {
                // The animated fill owns `BackgroundColor`; a theme token would
                // be re-applied to the target colour every frame.
                commands.entity(entity).remove::<ThemeBackgroundColor>();
                commands
                    .entity(entity)
                    .insert(Md3TabIndicatorColorAnimation {
                        from: background.0,
                        to: target,
                        elapsed_secs: 0.0,
                        duration_secs: fill_duration,
                    });
            }
        }
    }

    for (strip, state, style, _, viewport, scroll, mut scroll_position, strip_node) in &mut strips {
        let (Some(mut viewport), Some(mut scroll)) = (viewport, scroll) else {
            continue;
        };
        let allowed = ticker_gate.allows(strip);
        let strip_width = (strip_node.size() * strip_node.inverse_scale_factor).x;
        let content_width = viewport.content_size.x;
        let declared_viewport = viewport.viewport_size.x;
        // WP-7: fractional strips centre on the rounded pager index.
        let effective_index = state
            .fractional_value
            .map_or(state.selected_index, |value| {
                f32_to_usize(value.round().max(0.0))
            });
        // Bouncing spring-back (md-nav WP-12, NAV-15): a drag that ended
        // past an edge springs home on the foundation
        // `ScrollSpringSimulation` (`BouncingScrollPhysics.spring`,
        // `widgets/scroll_physics.dart:938-945`) before any
        // selection-centring resumes. A selection change mid-spring
        // abandons it and falls through to the retarget below. The
        // drag's centring cancellation is preserved, so settling at the
        // edge does not snap back to the centred tab.
        if scroll.spring_active && !scroll.dragging {
            if scroll.last_index == effective_index {
                scroll.last_content_width = content_width;
                scroll.last_viewport_width = declared_viewport;
                if !allowed {
                    if delta_secs.is_finite() && delta_secs > 0.0 {
                        scroll.spring_elapsed += delta_secs;
                    }
                    continue;
                }
                if reduced_motion {
                    viewport.offset.x = scroll.spring_target;
                    if let Some(position) = scroll_position.as_deref_mut() {
                        position.0.x = scroll.spring_target;
                    }
                    scroll.spring_active = false;
                    scroll.from = scroll.spring_target;
                    scroll.to = scroll.spring_target;
                    scroll.elapsed = duration_secs;
                } else {
                    if delta_secs.is_finite() && delta_secs > 0.0 {
                        scroll.spring_elapsed += delta_secs;
                    }
                    let simulation = ScrollSpringSimulation::new(
                        ScrollPhysics::Bouncing.spring_description(ScrollDecelerationRate::Normal),
                        scroll.spring_from,
                        scroll.spring_target,
                        0.0,
                    );
                    let position_x = simulation.position_at(scroll.spring_elapsed);
                    viewport.offset.x = position_x;
                    if let Some(position) = scroll_position.as_deref_mut() {
                        position.0.x = position_x;
                    }
                    if simulation.is_done_at(scroll.spring_elapsed) {
                        viewport.offset.x = scroll.spring_target;
                        if let Some(position) = scroll_position.as_deref_mut() {
                            position.0.x = scroll.spring_target;
                        }
                        scroll.spring_active = false;
                        scroll.from = scroll.spring_target;
                        scroll.to = scroll.spring_target;
                        scroll.elapsed = duration_secs;
                    }
                }
                continue;
            }
            // Selection changed mid-spring: abandon it and let the
            // centring retarget below own the offset.
            scroll.spring_active = false;
        }
        let target = tab_layout_fingerprint(
            strip,
            strip_node,
            &visuals.children,
            &visuals.tab_nodes,
            &visuals.globals,
            &visuals.label_nodes,
            rtl,
            content_width,
        )
        .and_then(|fp| {
            layout_cache
                .get(&strip)
                .filter(|(cached, _)| *cached == fp)
                .and_then(|(_, layout)| {
                    centered_tab_offset_for_layout(
                        layout,
                        effective_index,
                        declared_viewport,
                        strip_width,
                        // Flutter's `_tabScrollOffset` adds only
                        // `TabBar.padding`'s start inset
                        // (`tabs.dart:1802-1818`); the layout's leading
                        // excess over it (the `_kStartOffset` spacer) is
                        // subtracted inside.
                        style.map_or(0.0, |style| style.resolved_padding_horizontal_dp()),
                    )
                })
        });
        // Only the host-declared extents retrigger centring: the measured
        // strip width stabilises over the first layout frames and would
        // otherwise restart the 300 ms centre scroll mid-flight.
        let extents_changed = scroll.initialized
            && ((content_width - scroll.last_content_width).abs() > 0.01
                || (declared_viewport - scroll.last_viewport_width).abs() > 0.01);
        scroll.last_content_width = content_width;
        scroll.last_viewport_width = declared_viewport;
        let Some(target) = target else {
            continue;
        };

        // WP-2/A-16: the live strip offset is read from `ScrollPosition`
        // (the foundation-owned position the wheel/drag drivers move),
        // not from a mirrored viewport. A viewport write this frame is
        // a fresh host/driver input the backend has not projected yet,
        // so it wins for this frame; on every other frame the live
        // `ScrollPosition` is the current offset. Writes below still go
        // to the viewport input (projected by the backend apply, which
        // is ordered after this system).
        let current_x = if viewport.is_changed() {
            viewport.offset.x
        } else {
            scroll_position
                .as_deref()
                .map_or(viewport.offset.x, |position| position.0.x)
        };
        // A backend position past the declared legal range (overshoot
        // reported by layout/native input) is not a valid animation
        // start: clamp into `0..=max_offset` when the viewport declares
        // a positive range (unmeasured viewports keep the raw value,
        // exactly like the foundation's unmeasured-axes rule).
        let current_x = if current_x.is_finite() {
            let max = viewport.max_offset().x;
            if max > 0.0 {
                current_x.clamp(0.0, max)
            } else {
                current_x.max(0.0)
            }
        } else {
            0.0
        };

        if !scroll.initialized {
            // Flutter seeds the scroll controller with the active tab's centred
            // offset instead of animating the first frame
            // (`TabBar._initialScrollOffset`, `tabs.dart:1826`).
            viewport.offset.x = target;
            scroll.from = target;
            scroll.to = target;
            scroll.elapsed = duration_secs;
            scroll.last_index = effective_index;
            scroll.initialized = true;
            continue;
        }

        if scroll.last_index != effective_index {
            // Retarget from the current offset over a fresh 300 ms, like
            // `ScrollController.animateTo` from the live position — even
            // when a previous drag cancelled the earlier scroll.
            scroll.from = current_x;
            scroll.to = target;
            scroll.elapsed = 0.0;
            scroll.last_index = effective_index;
            scroll.cancelled = false;
            scroll.muted_elapsed_secs = 0.0;
        } else if extents_changed {
            if scroll.cancelled {
                // The user owns the offset: only clamp it into the new range.
                viewport.offset.x = current_x.clamp(0.0, viewport.max_offset().x);
                scroll.from = viewport.offset.x;
                scroll.to = viewport.offset.x;
                scroll.elapsed = duration_secs;
            } else {
                // Resize/viewport change: re-centre the active tab from the
                // current offset instead of keeping a stale one-shot target.
                scroll.from = current_x;
                scroll.to = target;
                scroll.elapsed = 0.0;
                scroll.muted_elapsed_secs = 0.0;
            }
        }

        if !allowed {
            if scroll.elapsed < duration_secs && delta_secs.is_finite() && delta_secs > 0.0 {
                scroll.muted_elapsed_secs += delta_secs;
            }
            continue;
        }
        let accrued = std::mem::take(&mut scroll.muted_elapsed_secs);
        let step_dt = if delta_secs.is_finite() {
            delta_secs + accrued
        } else {
            delta_secs
        };
        if scroll.elapsed >= duration_secs {
            continue;
        }
        if reduced_motion {
            scroll.elapsed = duration_secs;
            viewport.offset.x = scroll.to;
            if let Some(position) = scroll_position.as_deref_mut() {
                position.0.x = scroll.to;
            }
            continue;
        }
        if !step_dt.is_finite() || step_dt <= 0.0 {
            // Zero-dt frames freeze the scroll like every other animator.
            continue;
        }
        scroll.elapsed = (scroll.elapsed + step_dt).min(duration_secs);
        let progress = scroll.elapsed / duration_secs;
        let eased = curves_ease(progress);
        viewport.offset.x = f32::mul_add(scroll.to - scroll.from, eased, scroll.from);
    }
}
