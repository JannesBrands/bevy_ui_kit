//! Sheet dismissal, opening, and drag-settle handling.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items are consumed across the private sheets_carousel/containment modules (fallback observer registration, drag axis/tracker queries)"
)]

use super::bottom_sheet::{Md3BottomSheetClipBehavior, SheetSurfaceOptions};
use super::sheet_drag::{
    apply_sheet_drag_event, finish_sheet_drag, reset_sheet_translation, sync_sheet_detent_visuals,
};
use super::sheet_state::{
    Md3SheetAnchorPoint, Md3SheetAnimationStyle, Md3SheetDetent, Md3SheetDetents, Md3SheetDragAxis,
    Md3SheetDragHandle, Md3SheetDragTracker, Md3SheetHandleButton, Md3SheetRestingDetent,
    Md3SheetRestingFraction, Md3SheetSizing, Md3SheetState, Md3SwipeToDismiss, default_open_detent,
    md3_sheet_transform, sheet_barrier_enter_curve, sheet_barrier_exit_curve, sheet_outward_offset,
};
use crate::components::containment::surfaces::{
    Md3ModalScrim, Md3RouteLayout, Md3ScrimFade, Md3SheetScrimSolve, contain_modal_pointer_click,
    contain_modal_pointer_press, md3_scrim_visibility, md3_surface_visibility, nearest_modal_scrim,
};
use crate::components::containment::{
    Md3TraversalEdgeBehavior, Md3TraversalEdgeBehaviorStash, spawn_text,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::{Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ThemeElevation, ThemeShadowColor, apply_surface_tint};
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
use crate::foundations::shape::{ShapeSpec, ThemeShape};
use crate::foundations::state_layer::srgb_matched_alpha;
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeBackgroundColor, ThemeContext};
use crate::foundations::typography::TypeScaleToken;
use bevy::camera::visibility::Visibility;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::EntityCommands;
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::EntityEvent;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, Display, FlexDirection,
    JustifyContent, Node, UiRect, UiTransform, Val, Val2,
};
use bevy::ui_widgets::{Button as UiButton, Dialog, ModalDialog, ModalDialogBarrier};
use bevy_ui_foundation::numeric::percent_translation;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedOpacityState, AnimatedPrimitiveCompleted, AnimatedTransformState,
    EasingCurve, PointerSpace, SpringScalar, UiOpacity,
};

/// Spawns a modal sheet scrim and the sheet surface inside it.
///
/// Shared by the bottom- and side-sheet modal presentations: the scrim
/// tuple and its five dismissal observers are identical, only the surface
/// spawned inside (and the accessibility label) differ.
#[must_use]
pub(super) fn spawn_sheet_modal_scrim<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    visible: bool,
    barrier_alpha: f32,
    label: String,
    anchor_point: Option<Vec2>,
    direction: LayoutDirection,
    route_layout: Md3RouteLayout,
    spawn_surface: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>) -> Entity,
{
    let scheme = theme.color_scheme();
    // The scrim spawn + observer trio is shared with dialogs through
    // `spawn_modal_scrim::<Md3SheetState>` (see `surfaces/scrim.rs`).
    // The barrier alpha is re-solved against the scheme surface so
    // Bevy's linear blend equals Flutter's sRGB blend of the nominal
    // alpha over that surface (the sheet route has no colour API;
    // `barrier_alpha` is the nominal itself).
    let scrim_foreground = scheme.color(SemanticToken::Scrim);
    let (surface, scrim) =
        crate::components::containment::surfaces::spawn_modal_scrim::<Md3SheetState, _>(
            parent,
            visible,
            md3_scrim_visibility(visible),
            Md3EdgeInsets::ZERO,
            JustifyContent::Center,
            AlignItems::Center,
            scrim_foreground.with_alpha(srgb_matched_alpha(
                scrim_foreground,
                scheme.surface,
                barrier_alpha.clamp(0.0, 1.0),
            )),
            label,
            anchor_point,
            direction,
            route_layout,
            spawn_surface,
        );
    // Record the spawn-time solve so a runtime theme switch can
    // re-solve this scrim (and its derived clip backdrop) for the
    // new scheme surface. The barrier fade rides `Md3ScrimFade`
    // (background alpha, like dialogs): the scrim is the sheet's
    // ancestor, so a `UiOpacity` fade would wash the surface out too.
    parent.commands().entity(scrim).insert((
        Md3SheetScrimSolve::new(
            barrier_alpha.clamp(0.0, 1.0),
            scrim_foreground,
            scheme.surface,
        ),
        Md3ScrimFade::settled(
            scrim_foreground,
            scheme.surface,
            barrier_alpha.clamp(0.0, 1.0),
            false,
            if visible { 1.0 } else { 0.0 },
        ),
    ));
    surface
}

/// Drag-handle geometry of a sheet surface (orientation-specific part).
pub(super) struct SheetHandleSpec {
    /// Wrapper button node (full-width strip vs interior-edge strip).
    pub(super) wrapper_node: Node,
    /// Pill width in dp.
    pub(super) pill_width_dp: f32,
    /// Pill height in dp.
    pub(super) pill_height_dp: f32,
    /// Concrete pill colour override (`dragHandleColor`); `None`
    /// keeps the `onSurfaceVariant` role.
    pub(super) pill_color: Option<bevy::color::Color>,
    /// Accessibility description of the handle button.
    pub(super) description: &'static str,
}

/// Axis/shape/geometry parameters of [`spawn_sheet_surface`].
pub(super) struct SheetSurfaceSpec {
    /// Primary drag axis (bottom edge vs side edge).
    pub(super) axis: Md3SheetDragAxis,
    /// Surface shape.
    pub(super) shape: ShapeSpec,
    /// Surface fill role (WP-24-5: bottom-sheet theme slot; the
    /// side sheet keeps the `SurfaceContainerLow` default).
    pub(super) background_token: SemanticToken,
    /// Concrete fill override (`BottomSheet.backgroundColor`,
    /// WP-26-1/F32); `None` paints the token with its runtime binding.
    pub(super) background_color: Option<bevy::color::Color>,
    /// Shadow colour override (`BottomSheet.shadowColor`).
    pub(super) shadow_color: Option<bevy::color::Color>,
    /// Surface tint colour composited over the fill
    /// (`surfaceTintColor`).
    pub(super) surface_tint_color: Option<bevy::color::Color>,
    /// Route anchor carried onto the surface
    /// (`showModalBottomSheet(anchorPoint:)`).
    pub(super) anchor_point: Option<Vec2>,
    /// Content clipping behaviour (`BottomSheet.clipBehavior`,
    /// WP-27-3/F33); the clipping variants paint shape occluders.
    pub(super) clip_behavior: Md3BottomSheetClipBehavior,
    /// Concrete backdrop for the corner-cutout occluders; `None`
    /// resolves to the modal scrim colour (modal) or the scheme
    /// `surface` fill (standard), like the card/dialog precedents.
    pub(super) clip_backdrop_color: Option<bevy::color::Color>,
    /// Modal-route traversal edge behaviour (`Some` only for a modal
    /// sheet; `bottom_sheet.dart:1286-1333` has no parameter, the route
    /// inherits Flutter's `parentScope` Navigator default via
    /// `routes.dart:1120-1134`; WP-27-3/F36, WP-29-1/F36).
    pub(super) traversal_edge_behavior: Option<bevy_ui_foundation::TraversalEdgeBehavior>,
    /// Layout spec mirror.
    pub(super) layout_spec: Md3LayoutSpec,
    /// Surface node.
    pub(super) node: Node,
    /// Localised accessibility label of the sheet.
    pub(super) a11y_label: String,
    /// Resolved sizing fraction (mirrored on the resting-fraction insert).
    pub(super) sizing_fraction: f32,
    /// Optional safe-area policy (bottom sheets only).
    pub(super) safe_area_policy: Option<Md3SafeAreaPolicy>,
    /// Optional drag handle.
    pub(super) handle: Option<SheetHandleSpec>,
    /// Whether the handle strip spawns after the content (side sheets at
    /// the interior edge: a left-docked sheet carries its strip last, a
    /// right-docked sheet first; bottom sheets spawn it first).
    pub(super) handle_at_end: bool,
}

/// Spawns one sheet drag-handle strip (48 dp hit-area wrapper button with
/// the compact pill inside) under `entity`.
///
/// The 48 dp wrapper stays the hit area and Tab stop; the focus ring moves
/// onto the compact pill so it outlines the visible handle instead of the
/// whole strip. The containment plugin mirrors the wrapper's focus onto the
/// pill (`Md3Focused`) so the shared ring sync lights it.
fn spawn_sheet_handle(
    entity: &mut EntityCommands,
    theme: &Md3Theme,
    handle: SheetHandleSpec,
    sheet_entity: Entity,
) {
    let scheme = theme.color_scheme();
    entity.with_children(|child| {
        let mut wrapper = child.spawn((
            UiButton,
            PickingInteraction::default(),
            Md3SheetHandleButton {
                sheet: sheet_entity,
            },
            TabIndex(0),
            Md3A11yMeta::new(Md3A11yRole::Button)
                .with_label(crate::components::text_inputs::labels::md3_builtin_label(
                    &theme.locale,
                    crate::components::text_inputs::labels::Md3BuiltInLabel::Close,
                ))
                .with_description(handle.description),
            handle.wrapper_node,
            BackgroundColor(bevy::color::Color::NONE),
        ));
        wrapper.observe(on_md3_sheet_handle_activated);
        wrapper.with_children(|pill_parent| {
            pill_parent.spawn((
                Md3SheetDragHandle,
                Md3FocusRing::new(),
                Node {
                    width: Val::Px(handle.pill_width_dp),
                    height: Val::Px(handle.pill_height_dp),
                    border_radius: BorderRadius::all(Val::Px(
                        handle.pill_width_dp.min(handle.pill_height_dp) / 2.0,
                    )),
                    ..Node::default()
                },
                BackgroundColor(
                    handle
                        .pill_color
                        .unwrap_or_else(|| scheme.color(SemanticToken::OnSurfaceVariant)),
                ),
                Pickable::IGNORE,
            ));
        });
    });
}

/// Spawns a sheet surface below a (modal) scrim or host parent.
///
/// Shared by the bottom- and side-sheet spawn paths: the surface tuple,
/// the sizing/detent/elevation inserts, the modal containment observers,
/// the dismissed/opened/completed observers, the drag observers, the
/// handle button, the title, and the content child are identical — only
/// the axis, shape, layout/node geometry, label, safe-area policy, and
/// handle orientation differ (see [`SheetSurfaceSpec`]).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive sheet-surface spawn shared by the bottom- and side-sheet paths: surface tuple, sizing/detent/elevation inserts, modal and drag observers, handle button, title and content child in one step"
)]
#[must_use]
pub(super) fn spawn_sheet_surface<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: Md3SheetState,
    swipe_to_dismiss: Md3SwipeToDismiss,
    spec: SheetSurfaceSpec,
    options: &SheetSurfaceOptions,
    title: Option<String>,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let scheme = theme.color_scheme();
    let background_token = spec.background_token;
    // WP-26-1/F32: a concrete `backgroundColor` (or a surface tint)
    // paints a spawn-time snapshot — the token binding below would
    // repaint the untinted role over it on the next theme sync, the
    // same snapshot rule the button surface applies to its tint.
    let snapshot_fill = spec.background_color.is_some() || spec.surface_tint_color.is_some();
    let base_background = spec
        .background_color
        .unwrap_or_else(|| ThemeContext::Sheet.resolve(scheme, background_token));
    let background = apply_surface_tint(
        base_background,
        spec.surface_tint_color,
        options.elevation.map_or(0.0, ThemeElevation::dp),
    );
    let resting = if state.detent.is_hidden() {
        default_open_detent(state.kind)
    } else {
        state.detent
    };

    let mut entity = parent.spawn((
        ThemeContext::Sheet,
        state,
        swipe_to_dismiss,
        spec.axis,
        Md3SheetDragTracker::default(),
        Md3SheetRestingDetent(resting),
        md3_surface_visibility(!state.detent.is_hidden()),
        md3_scrim_visibility(!state.detent.is_hidden()),
        md3_sheet_transform(spec.axis, !state.detent.is_hidden()),
        AnimatedBoxState::default(),
        ThemeShape(spec.shape),
        BackgroundColor(background),
        spec.layout_spec,
        spec.node,
    ));
    entity.insert((Md3A11yMeta::new(if state.mode.is_modal() {
        Md3A11yRole::Dialog
    } else {
        Md3A11yRole::Generic
    })
    .with_label(spec.a11y_label),));
    entity.insert((
        options.sizing,
        Md3SheetRestingFraction::new(spec.sizing_fraction),
    ));
    if let Some(detents) = Md3SheetDetents::sanitized(&options.detent_fractions) {
        entity.insert(detents);
    }
    if let Some(style) = options.animation_style {
        entity.insert(style);
    }
    if !snapshot_fill {
        entity.insert(ThemeBackgroundColor::new(background_token));
    }
    if let Some(elevation) = options.elevation
        && elevation.dp() > f32::EPSILON
    {
        entity.insert(elevation);
    }
    if let Some(shadow_color) = spec.shadow_color {
        entity.insert(ThemeShadowColor::new(shadow_color));
    }
    if let Some(point) = spec.anchor_point {
        entity.insert(Md3SheetAnchorPoint { point });
    }
    // WP-29-1/F36: the modal route carries its resolved traversal policy
    // only while open; the stash restores it through `open_sheet`.
    if let Some(edge_behavior) = spec.traversal_edge_behavior {
        entity.insert(Md3TraversalEdgeBehaviorStash(edge_behavior));
        if !state.detent.is_hidden() {
            entity.insert(Md3TraversalEdgeBehavior(edge_behavior));
        }
    }
    if let Some(policy) = spec.safe_area_policy {
        entity.insert(policy);
    }

    if state.mode.is_modal() {
        // Like a closed dialog, a sheet spawned at the hidden detent
        // registers no modal trap until `open_sheet` presents it. The
        // trap rides the same insert as `Dialog`: Bevy's
        // floating-dialog tracker reads `Without<ModalDialog>` while
        // the commands flush, so a separate later insert would
        // misregister the sheet as floating.
        if state.detent.is_hidden() {
            entity.insert(Dialog);
        } else {
            entity.insert((
                Dialog,
                ModalDialog,
                TabGroup {
                    order: 0,
                    modal: true,
                },
            ));
        }
        entity.observe(contain_modal_pointer_press);
        entity.observe(contain_modal_pointer_click);
    }

    // Every dismissal path funnels into `Md3Dismissed`: the scrim, the stock
    // barrier, a finished swipe, and the public `dismiss_sheet` helper.
    let sheet_entity = entity.id();
    entity.observe(on_md3_sheet_dismissed);
    entity.observe(on_md3_sheet_opened);
    entity.observe(on_md3_sheet_transition_completed);
    install_sheet_drag_observers(&mut entity, sheet_entity);

    let handle_at_end = spec.handle_at_end;
    let mut handle = spec.handle;
    if !handle_at_end && let Some(handle) = handle.take() {
        spawn_sheet_handle(&mut entity, theme, handle, sheet_entity);
    }

    // Side sheets lay out as a Row (handle strip beside the content),
    // so the title/content sections ride in one internal Column
    // wrapper; bottom sheets keep the historical direct Column layout.
    let mut content_column: Option<Entity> = None;
    if spec.axis.horizontal {
        entity.with_children(|child| {
            let mut column = child.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                flex_shrink: 1.0,
                min_width: Val::Px(0.0),
                ..Node::default()
            });
            content_column = Some(column.id());
            column.with_children(|inner| {
                if let Some(title) = &title {
                    spawn_text(
                        inner,
                        theme,
                        title.clone(),
                        SemanticToken::OnSurface,
                        TypeScaleToken::TitleMedium,
                    );
                }
                content(inner, sheet_entity);
            });
        });
    } else {
        if let Some(title) = title {
            // The title is a crate extension (Flutter sheets take their
            // interior from the builder), so it carries the inset the
            // surface used to pad by; builder content stays flush like
            // Flutter's `Material` child.
            entity.with_children(|child| {
                child
                    .spawn(Node {
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                        ..Node::default()
                    })
                    .with_children(|inner| {
                        spawn_text(
                            inner,
                            theme,
                            title,
                            SemanticToken::OnSurface,
                            TypeScaleToken::TitleMedium,
                        );
                    });
            });
        }

        // WP-27-3/F31: the builder-closure content slot (Flutter's
        // required `builder`, wrapped in the sheet `Material`) runs inside
        // the surface after the handle/title sections; the pre-spawned
        // `.content(entity)` convenience stays mounted after it.
        entity.with_children(|child| {
            content(child, sheet_entity);
        });
    }

    if handle_at_end && let Some(handle) = handle.take() {
        spawn_sheet_handle(&mut entity, theme, handle, sheet_entity);
    }

    if let Some(content_entity) = options.content {
        if let Some(column) = content_column {
            entity
                .commands_mut()
                .entity(column)
                .add_child(content_entity);
        } else {
            entity.add_child(content_entity);
        }
    }

    // WP-27-3/F33: a clipping behaviour keeps the rectangular
    // `Overflow::clip()` bound on the surface node (set by the bottom/
    // side-sheet spec builders) and paints foundation corner-cutout
    // occluders along the shape arc — content at the 28 dp top radius
    // is cut along the curve, not the rectangle. The backdrop is the
    // modal scrim colour for a modal sheet (the surface rests directly
    // on it), else the scheme `surface` fill (the card precedent); a
    // host override wins over both.
    if spec.clip_behavior.clips() {
        let backdrop = spec.clip_backdrop_color.unwrap_or_else(|| {
            if state.mode.is_modal() {
                let foreground = scheme.color(SemanticToken::Scrim);
                foreground.with_alpha(srgb_matched_alpha(
                    foreground,
                    scheme.surface,
                    options.barrier_alpha.clamp(0.0, 1.0),
                ))
            } else {
                scheme.color(SemanticToken::Surface)
            }
        });
        bevy_ui_foundation::spawn_shape_clip_occluders(
            entity.commands_mut(),
            sheet_entity,
            spec.shape.radii(),
            backdrop,
        );
    }

    entity.id()
}

/// Dismisses the owning sheet when its drag-handle button is activated
/// (WP-6, N-30): the same [`Md3Dismissed`] funnel as scrim/swipe
/// dismissal, gated on the sheet being dismissible and visible.
pub(super) fn on_md3_sheet_handle_activated(
    activate: On<Activate>,
    handles: Query<&Md3SheetHandleButton>,
    sheets: Query<&Md3SheetState>,
    mut commands: Commands,
) {
    let Ok(handle) = handles.get(activate.entity) else {
        return;
    };
    let sheet = handle.sheet;
    if sheets
        .get(sheet)
        .is_ok_and(|state| state.dismissible && !state.detent.is_hidden())
    {
        commands.trigger(Md3Dismissed {
            entity: sheet,
            reason: DismissReason::Action,
        });
    }
}

/// Effective extent fraction for a sheet: the maintained snap fraction
/// when detent fractions are configured, else the detent enum's.
pub(super) fn effective_fraction(
    detent: Md3SheetDetent,
    fraction: f32,
    detents: Option<&Md3SheetDetents>,
) -> f32 {
    if detents.is_some() && fraction > 0.0 {
        fraction
    } else {
        detent.height_fraction()
    }
}

/// Nearest legacy detent enum for a snap `fraction` (ties prefer the
/// larger visible detent; only an exact `0.0` maps to `Hidden`).
pub(super) fn detent_for_fraction(fraction: f32) -> Md3SheetDetent {
    if fraction <= 0.0 {
        return Md3SheetDetent::Hidden;
    }
    let mut best = Md3SheetDetent::Collapsed;
    let mut best_distance = f32::INFINITY;
    for detent in Md3SheetDetent::ALL
        .into_iter()
        .filter(|detent| !detent.is_hidden())
    {
        let distance = (detent.height_fraction() - fraction).abs();
        // `<=` keeps the later (larger) detent on an exact tie.
        if distance <= best_distance {
            best = detent;
            best_distance = distance;
        }
    }
    best
}

/// Scales a full sheet transition duration by the remaining fraction.
///
/// Flutter's `AnimationController` retargets (fling/settle) run at the
/// controller's speed: travelling half the remaining distance takes half
/// the full duration, with no minimum floor (WP-6, N-32) — a near-detent
/// release may legitimately snap in zero time. Reduced Motion also
/// collapses the duration to zero.
pub(super) fn sheet_proportional_duration(
    full_secs: f32,
    remaining_fraction: f32,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion {
        return 0.0;
    }
    full_secs * remaining_fraction.clamp(0.0, 1.0)
}

/// Snaps an open sheet's timed slide/fade to its docked, opaque state.
///
/// A pointer drag takes over the surface position (the live drag writes the
/// docked-edge insets directly), so a drag that lands mid-entry or mid-exit
/// must not fight a still-running timed curve. Only open sheets snap; a
/// hidden sheet keeps its fully-out offset for the reopen restart.
pub(super) fn snap_sheet_to_docked(
    sheet: Entity,
    sheets: &Query<&Md3SheetState>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    opacities: &mut Query<&mut AnimatedOpacityState>,
    ui_transforms: &mut Query<&mut UiTransform>,
) {
    let is_open = sheets
        .get(sheet)
        .is_ok_and(|state| !state.detent.is_hidden());
    if !is_open {
        return;
    }
    if let Ok(mut transform) = transforms.get_mut(sheet) {
        if let Some(offset) = transform.offset_x.as_mut() {
            offset.value = 0.0;
            offset.target = 0.0;
            offset.velocity = 0.0;
        }
        if let Some(offset) = transform.offset_y.as_mut() {
            offset.value = 0.0;
            offset.target = 0.0;
            offset.velocity = 0.0;
        }
        transform.offset_x_timed = None;
        transform.offset_y_timed = None;
        transform.timed_pending = false;
    }
    if let Ok(mut ui) = ui_transforms.get_mut(sheet) {
        ui.translation = Val2::ZERO;
    }
    if let Ok(mut opacity) = opacities.get_mut(sheet) {
        opacity.opacity.value = 1.0;
        opacity.opacity.target = 1.0;
        opacity.opacity.velocity = 0.0;
        opacity.timed = None;
    }
}

/// Applies a dismissal to a sheet surface and its optional modal scrim.
///
/// Flutter drives the modal sheet position from one controller value:
/// the surface is translated by its own height times `(1 - value)`
/// (`bottom_sheet.dart:625` Offset math), the barrier fades from the same
/// route animation, entry takes 250 ms with `legacyDecelerate` and exit
/// 200 ms with the flipped curve (linear after a drag, whose Split
/// rebound Flutter keeps). The observer retargets the fractional slide
/// offset and the scrim opacity onto that single exit clock — the
/// surface itself never fades — and the duration scales with the
/// remaining distance (a sheet dismissed mid-drag from halfway out
/// exits in half the time).
/// [`on_md3_sheet_transition_completed`] collapses the surface once the
/// slide finishes. Under Reduced Motion the durations collapse to
/// zero and the surface hides in the dismissal frame.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive dismissal retarget: detent restore, modal unregistration, surface slide and scrim fade on one exit clock"
)]
pub(super) fn on_md3_sheet_dismissed(
    dismissed: On<Md3Dismissed>,
    mut commands: Commands,
    mut sheets: Query<&mut Md3SheetState>,
    mut restorers: Query<&mut Md3SheetRestingDetent>,
    mut resting_fractions: Query<&mut Md3SheetRestingFraction>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    mut opacities: ParamSet<(
        Query<&mut AnimatedOpacityState>,
        Query<&mut AnimatedOpacityState>,
        Query<&mut Md3ScrimFade>,
    )>,
    mut transforms: Query<&mut AnimatedTransformState>,
    axes: Query<&Md3SheetDragAxis>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3ModalScrim>,
    styles: Query<&Md3SheetAnimationStyle>,
    trackers: Query<&Md3SheetDragTracker>,
    theme: Option<Res<Md3Theme>>,
) {
    let sheet = dismissed.entity;
    if let Ok(mut state) = sheets.get_mut(sheet) {
        // Remember where the sheet was resting so a later `open_sheet`
        // returns to the same height instead of the builder default.
        if !state.detent.is_hidden() {
            if let Ok(mut resting) = restorers.get_mut(sheet) {
                resting.0 = state.detent;
            }
            if let Ok(mut resting_fraction) = resting_fractions.get_mut(sheet) {
                resting_fraction.0 = state.extent_fraction();
            }
        }
        state.set_detent(Md3SheetDetent::Hidden);
        state.drag_offset = 0.0;
    }
    // The modal registration ends with the dismissal, mirroring the
    // dialog lifecycle; `open_sheet` reinstalls it.
    commands
        .entity(sheet)
        .remove::<ModalDialog>()
        .remove::<TabGroup>();
    let drag_axis = axes
        .get(sheet)
        .copied()
        .unwrap_or_else(|_| Md3SheetDragAxis::bottom());
    let animated = opacities.p0().get(sheet).is_ok();
    if !animated {
        // Hosts that spawn a sheet without the motion primitive keep the
        // immediate cut used before the transition existed.
        if let Ok(mut node) = nodes.get_mut(sheet) {
            node.display = Display::None;
        }
        if let Ok(mut visibility) = visibilities.get_mut(sheet) {
            *visibility = Visibility::Hidden;
        }
    }
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let animation_style = styles.get(sheet).copied().unwrap_or_default();
    let exit_curve = animation_style.resolved_exit_curve();
    // After a drag, Flutter's sheet animation stays rebound to the
    // drag-end `Split` curve (`bottom_sheet.dart:751-767`): below the
    // drag-end progress its leg is linear, so a later dismiss travels
    // linearly instead of on the flipped legacy curve. The tracker
    // keeps the acceptance base of the last settled drag.
    let surface_exit_curve = if trackers
        .get(sheet)
        .is_ok_and(|tracker| tracker.accepted_base_dp.is_some())
    {
        EasingCurve::Linear
    } else {
        exit_curve
    };
    let exit_secs = animation_style.resolved_exit_duration_secs();
    let target = sheet_outward_offset(drag_axis);
    let current = transforms
        .get(sheet)
        .ok()
        .and_then(AnimatedTransformState::offset_value)
        .unwrap_or(Vec2::ZERO);
    let remaining = (target - current).length().clamp(0.0, 1.0);
    let duration_secs = sheet_proportional_duration(exit_secs, remaining, reduced_motion);
    let instant = reduced_motion || remaining <= f32::EPSILON || duration_secs <= f32::EPSILON;
    // Flutter never fades the sheet surface itself: the route slides it
    // out at full opacity and only the barrier fades
    // (`bottom_sheet.dart:625` offset math; the barrier colour rides the
    // route animation in `buildModalBarrier`). The surface opacity is
    // therefore only zeroed on the instant cut, where the node collapses
    // in the same frame; the timed exit below leaves it at 1.0.
    if instant && let Ok(mut opacity) = opacities.p0().get_mut(sheet) {
        opacity.opacity.value = 0.0;
        opacity.opacity.target = 0.0;
        opacity.opacity.velocity = 0.0;
        opacity.timed = None;
        opacity.timed_pending = false;
    }
    if let Ok(mut transform) = transforms.get_mut(sheet) {
        if instant {
            if let Some(offset) = transform.offset_x.as_mut() {
                offset.value = target.x;
                offset.target = target.x;
                offset.velocity = 0.0;
            }
            if let Some(offset) = transform.offset_y.as_mut() {
                offset.value = target.y;
                offset.target = target.y;
                offset.velocity = 0.0;
            }
            transform.offset_x_timed = None;
            transform.offset_y_timed = None;
            transform.timed_pending = false;
        } else {
            transform.set_timed_offset(target, duration_secs, surface_exit_curve);
        }
    }
    if instant {
        // Nothing left to travel (or motion is disabled / zero-duration):
        // hide now instead of waiting for a completion edge that a
        // zero-length curve may never report.
        if let Ok(mut node) = nodes.get_mut(sheet) {
            node.display = Display::None;
        }
        if let Ok(mut visibility) = visibilities.get_mut(sheet) {
            *visibility = Visibility::Hidden;
        }
    }
    // Only a modal route has an Md3ModalScrim ancestor; a standard sheet
    // sits directly in its host layout (e.g. a gallery stage), which must
    // never be faded or collapsed here (mirrors the opened handler).
    if let Some(scrim) = nearest_modal_scrim(sheet, &parents, &scrims) {
        commands.entity(scrim).remove::<ModalDialogBarrier>();
        // The barrier fades through its background alpha (`Md3ScrimFade`),
        // never through the overlay's `UiOpacity` — that would wash the
        // sheet surface out with it (the dialog precedent).
        if let Ok(mut fade) = opacities.p2().get_mut(scrim) {
            if instant {
                *fade = Md3ScrimFade::settled(
                    fade.foreground,
                    fade.backdrop,
                    fade.nominal_alpha,
                    fade.explicit,
                    0.0,
                );
            } else {
                // The barrier rides `PopupRoute.barrierCurve` (`ease`)
                // over the raw controller, not the sheet's exit curve:
                // flipped ease gives `ease(1 - x)` over the exit.
                fade.retarget(0.0, duration_secs, sheet_barrier_exit_curve());
            }
        } else if let Ok(mut opacity) = opacities.p1().get_mut(scrim) {
            // Legacy scrim without an `Md3ScrimFade` (host-spawned):
            // keep the node-opacity fade as the fallback.
            if instant {
                opacity.opacity.value = 0.0;
                opacity.opacity.target = 0.0;
                opacity.opacity.velocity = 0.0;
                opacity.timed = None;
                opacity.timed_pending = false;
            } else {
                opacity.set_timed(0.0, duration_secs, sheet_barrier_exit_curve());
            }
        }
        if instant && let Ok(mut node) = nodes.get_mut(scrim) {
            node.display = Display::None;
        }
    }
}

/// Finishes sheet transitions the primitives report as completed.
///
/// Two jobs share the event: a detent height animation restores the
/// percentage height (and layout spec) once its pixel tween lands, and a
/// dismissal collapses the surface to `Display::None` once the exit
/// slide has reached its hidden target (the surface exits opaque).
pub(super) fn on_md3_sheet_transition_completed(
    completed: On<AnimatedPrimitiveCompleted>,
    mut sheets: Query<&mut Md3SheetState>,
    mut boxes: Query<&mut AnimatedBoxState>,
    mut opacities: Query<&mut AnimatedOpacityState>,
    transforms: Query<&AnimatedTransformState>,
    mut ui_opacities: Query<&mut UiOpacity>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    mut specs: Query<&mut Md3LayoutSpec>,
    detents: Query<&Md3SheetDetents>,
    sizings: Query<&Md3SheetSizing>,
) {
    let sheet = completed.entity;
    if let Ok(state) = sheets.get_mut(sheet)
        && let Ok(mut node) = nodes.get_mut(sheet)
        && let Ok(mut spec) = specs.get_mut(sheet)
        && let Ok(mut animated_box) = boxes.get_mut(sheet)
        && animated_box
            .height_timed
            .as_ref()
            .is_some_and(|timed| timed.completed)
    {
        animated_box.height_timed = None;
        animated_box.height = None;
        animated_box.timed_pending = false;
        if state.kind.is_bottom() {
            // WP-6: content-sized sheets restore auto height; fraction
            // sheets restore their effective (snap) fraction.
            if sizings.get(sheet).is_ok_and(|sizing| sizing.is_content()) {
                node.height = Val::Auto;
                spec.height = Md3SizeMode::Fit;
            } else {
                let fraction =
                    effective_fraction(state.detent, state.fraction, detents.get(sheet).ok());
                let height = Val::Percent(fraction * 100.0);
                node.height = height;
                spec.height = Md3SizeMode::Percent(fraction * 100.0);
            }
        }
    }
    let Ok(state) = sheets.get_mut(sheet) else {
        return;
    };
    if !state.detent.is_hidden() {
        return;
    }
    // The surface exits by sliding only (Flutter never fades it), so the
    // collapse waits for the slide; the opacity is zeroed at the collapse
    // so the settled hidden state still reads transparent.
    let slid_out = transforms.get(sheet).map_or(true, |transform| {
        transform
            .offset_value()
            .is_some_and(|offset| offset.length() >= 0.999)
    });
    if slid_out {
        if let Ok(mut opacity) = opacities.get_mut(sheet) {
            opacity.opacity.value = 0.0;
            opacity.opacity.target = 0.0;
            opacity.opacity.velocity = 0.0;
            opacity.timed = None;
            opacity.timed_pending = false;
        }
        if let Ok(mut ui_opacity) = ui_opacities.get_mut(sheet) {
            ui_opacity.0 = 0.0;
        }
        if let Ok(mut node) = nodes.get_mut(sheet) {
            node.display = Display::None;
        }
        if let Ok(mut visibility) = visibilities.get_mut(sheet) {
            *visibility = Visibility::Hidden;
        }
    }
}

/// Emits [`Md3Dismissed`] for a sheet.
///
/// The surface observer closes the sheet and fades the modal scrim, so the
/// helper behaves like the dialog [`dismiss`](crate::components::containment::surfaces::dismiss).
pub fn dismiss_sheet(commands: &mut Commands, entity: Entity, reason: DismissReason) {
    commands.trigger(Md3Dismissed { entity, reason });
}

/// Emitted when a dismissed sheet should animate back into view.
///
/// Mirrors the gallery's Flutter reference, where the
/// "Open …" button calls `AnimationController.forward(from: 0)` on a closed
/// `BottomSheet` / `Drawer`. Entity-scoped observers on the sheet perform the
/// same transition: the detent returns to its open resting state, the surface
/// translation is reset to the docked edge, and the fade/slide restarts from
/// zero. Ignored for sheets that are already open.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SheetOpened {
    /// The sheet entity that should open.
    pub entity: Entity,
}

/// Emitted when a sheet drag starts on the sheet surface.
///
/// Mirrors Flutter's `BottomSheet.onDragStart`
/// (`bottom_sheet.dart:90-91,160-165,275`): the typed ECS counterpart
/// of the stock `PointerDragStart` the surface already observes
/// internally, so hosts can react (analytics, haptics, chrome fades)
/// without re-deriving sheet state from picking events (WP-27-3/F37).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SheetDragStarted {
    /// The sheet surface being dragged.
    pub entity: Entity,
}

/// Emitted when a sheet drag ends and the gesture has settled.
///
/// Mirrors Flutter's `BottomSheet.onDragEnd(details, isClosing:)`
/// (`bottom_sheet.dart:91,171-173,320`): `is_closing` reports whether
/// the settle dismisses the sheet (the sheet's `onClosing` moment) or
/// rests it at a detent. Fires exactly once per gesture — the sheet
/// observer and the button-consumed fallback share the tracker's
/// settlement flag (WP-27-3/F37).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SheetDragEnded {
    /// The sheet surface that was dragged.
    pub entity: Entity,
    /// Whether the settle dismisses the sheet (Flutter's `isClosing`).
    pub is_closing: bool,
}

/// Requests that a hidden sheet animates back open.
///
/// Companion to [`dismiss_sheet`]: hosts trigger [`Md3SheetOpened`] instead of
/// re-spawning the surface, so the sheet keeps its content and identity. An
/// already open sheet is left untouched.
pub fn open_sheet(commands: &mut Commands, entity: Entity) {
    commands.trigger(Md3SheetOpened { entity });
}

/// Restores a hidden sheet to its open resting state and restarts the entry.
///
/// The inverse of [`on_md3_sheet_dismissed`]. The detent returns to the last
/// open resting state (collapsed for a bottom sheet, expanded for a side sheet
/// unless the sheet was dismissed from a different detent), the live drag
/// translation is cleared, and the slide/opacity/scrim timed curves restart
/// from the fully-hidden position over the 250 ms `legacyDecelerate` entry,
/// which reproduces Flutter's `forward(from: 0)` entry transition. A modal
/// sheet fades its scrim back in on the same clock. Hosts without the motion
/// primitive get the immediate show.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive sheet-open transition: detent restore, entry style resolution, surface and scrim clocks"
)]
pub(super) fn on_md3_sheet_opened(
    opened: On<Md3SheetOpened>,
    mut sheets: Query<(&mut Md3SheetState, &Md3SheetDragAxis)>,
    restorers: Query<&Md3SheetRestingDetent>,
    resting_fractions: Query<&Md3SheetRestingFraction>,
    detents: Query<&Md3SheetDetents>,
    sizings: Query<&Md3SheetSizing>,
    mut opacities: ParamSet<(
        Query<&mut AnimatedOpacityState>,
        Query<&mut AnimatedOpacityState>,
        Query<&mut Md3ScrimFade>,
    )>,
    mut transforms: Query<&mut AnimatedTransformState>,
    mut ui_transforms: Query<&mut UiTransform>,
    mut boxes: Query<&mut AnimatedBoxState>,
    mut nodes: Query<&mut Node>,
    mut visibilities: Query<&mut Visibility>,
    mut specs: Query<&mut Md3LayoutSpec>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3ModalScrim>,
    styles: Query<&Md3SheetAnimationStyle>,
    theme: Option<Res<Md3Theme>>,
) {
    let sheet = opened.entity;
    let Ok((mut state, axis)) = sheets.get_mut(sheet) else {
        return;
    };
    if !state.detent.is_hidden() {
        return;
    }
    let kind = state.kind;
    let restored = restorers
        .get(sheet)
        .map_or_else(|_| default_open_detent(kind), |resting| resting.0);
    let restored_detent = if restored.is_hidden() {
        default_open_detent(kind)
    } else {
        restored
    };
    state.detent = restored_detent;
    // WP-6: restore the exact snap fraction when one was swept.
    state.fraction = if detents.get(sheet).is_ok() {
        resting_fractions
            .get(sheet)
            .map_or_else(|_| restored_detent.height_fraction(), |resting| resting.0)
    } else {
        restored_detent.height_fraction()
    };
    state.drag_offset = 0.0;
    // The modal registration withheld at the hidden spawn (or dropped
    // on dismissal) is reinstalled by the containment plugin's
    // sheet-opened observer: this handler is already at Bevy's
    // system-parameter limit, so it cannot carry `Commands` itself.
    let axis = *axis;
    if let Ok(mut node) = nodes.get_mut(sheet) {
        reset_sheet_translation(&mut node, axis);
    }
    if let Ok(mut visibility) = visibilities.get_mut(sheet) {
        *visibility = Visibility::Visible;
    }
    // Showing restores the display mode immediately; the timed curves only
    // animate the slide and opacity. This also covers hosts that spawn a
    // sheet without the motion primitive and were hidden by a direct
    // `Display::None`/`Visibility::Hidden` cut.
    if let Ok(mut node) = nodes.get_mut(sheet) {
        node.display = Display::Flex;
    }
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let animation_style = styles.get(sheet).copied().unwrap_or_default();
    let enter_secs = animation_style.resolved_enter_duration_secs();
    let enter_curve = animation_style.resolved_enter_curve();
    let duration_secs = if reduced_motion { 0.0 } else { enter_secs };
    let instant = duration_secs <= f32::EPSILON;
    if let Ok(mut box_state) = boxes.get_mut(sheet) {
        box_state.height_timed = None;
        box_state.height = None;
        box_state.timed_pending = false;
    }
    // The surface itself never fades (Flutter slides it at full opacity;
    // only the barrier fades), so a reopen is opaque from the first frame
    // and only the slide below runs.
    if let Ok(mut opacity) = opacities.p0().get_mut(sheet) {
        opacity.opacity.value = 1.0;
        opacity.opacity.target = 1.0;
        opacity.opacity.velocity = 0.0;
        opacity.timed = None;
        opacity.timed_pending = false;
    }
    let outward = sheet_outward_offset(axis);
    if let Ok(mut transform) = transforms.get_mut(sheet) {
        let initial = if instant { Vec2::ZERO } else { outward };
        transform.offset_x = Some(SpringScalar::new(initial.x));
        transform.offset_y = Some(SpringScalar::new(initial.y));
        transform.offset_x_timed = None;
        transform.offset_y_timed = None;
        transform.timed_pending = false;
        if !instant {
            transform.set_timed_offset(Vec2::ZERO, duration_secs, enter_curve);
        }
    }
    if let Ok(mut ui) = ui_transforms.get_mut(sheet) {
        let initial = if instant { Vec2::ZERO } else { outward };
        ui.translation = percent_translation(initial.x, initial.y).translation;
    }
    let settled = *state;
    let fraction = effective_fraction(settled.detent, settled.fraction, detents.get(sheet).ok());
    let content_sized = sizings.get(sheet).is_ok_and(|sizing| sizing.is_content());
    sync_sheet_detent_visuals(
        settled,
        fraction,
        content_sized,
        sheet,
        &mut nodes,
        &mut specs,
    );
    if let Some(scrim) = nearest_modal_scrim(sheet, &parents, &scrims) {
        if let Ok(mut fade) = opacities.p2().get_mut(scrim) {
            // Barrier fades through its background alpha (see the
            // dismissed handler); the surface stays opaque.
            if instant {
                *fade = Md3ScrimFade::settled(
                    fade.foreground,
                    fade.backdrop,
                    fade.nominal_alpha,
                    fade.explicit,
                    1.0,
                );
            } else {
                fade.retarget(1.0, duration_secs, sheet_barrier_enter_curve());
            }
        } else if let Ok(mut opacity) = opacities.p1().get_mut(scrim) {
            opacity.opacity.value = 0.0;
            opacity.opacity.target = 0.0;
            opacity.opacity.velocity = 0.0;
            opacity.timed = None;
            if instant {
                opacity.opacity.value = 1.0;
                opacity.opacity.target = 1.0;
            } else {
                opacity.set_timed(1.0, duration_secs, sheet_barrier_enter_curve());
            }
        }
        if let Ok(mut node) = nodes.get_mut(scrim) {
            node.display = Display::Flex;
        }
    }
}

/// Resets the drag bookkeeping when a sheet drag starts.
pub(super) fn reset_sheet_drag_tracker(
    sheet: Entity,
    trackers: &mut Query<&mut Md3SheetDragTracker>,
) {
    if let Ok(mut tracker) = trackers.get_mut(sheet) {
        *tracker = Md3SheetDragTracker {
            active: true,
            ..Md3SheetDragTracker::default()
        };
    }
}

/// Installs the shared drag observer trio on one sheet surface.
///
/// Bottom and side sheets differ only in their [`Md3SheetDragAxis`]
/// component; the start/move/end handling, the axis-dominance consumption
/// policy, and the `Button`-consumes-`PointerDragEnd` fallback all live
/// here. A drag ending on a content button never bubbles to the sheet
/// observer, so the fallback in
/// [`on_sheet_pointer_drag_end_fallback`] settles the gesture instead —
/// the tracker's `active` flag makes the two paths settle exactly once.
pub(super) fn install_sheet_drag_observers(entity: &mut EntityCommands<'_>, sheet: Entity) {
    entity.observe(
        move |_: On<PointerDragStart>,
              mut trackers: Query<&mut Md3SheetDragTracker>,
              sheets: Query<&Md3SheetState>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut opacities: Query<&mut AnimatedOpacityState>,
              mut ui_transforms: Query<&mut UiTransform>,
              mut commands: Commands| {
            reset_sheet_drag_tracker(sheet, &mut trackers);
            snap_sheet_to_docked(
                sheet,
                &sheets,
                &mut transforms,
                &mut opacities,
                &mut ui_transforms,
            );
            // WP-27-3/F37: the typed drag-start signal rides the same
            // observer that resets the gesture bookkeeping.
            commands.trigger(Md3SheetDragStarted { entity: sheet });
        },
    );
    entity.observe(
        move |mut drag: On<PointerDrag>,
              time: Option<Res<Time>>,
              mut sheets: Query<(
            &mut Md3SheetState,
            &Md3SheetDragAxis,
            Option<&mut Md3SheetDragTracker>,
        )>,
              mut nodes: Query<&mut Node>,
              computed: Query<&ComputedNode>,
              space: PointerSpace| {
            if apply_sheet_drag_event(
                sheet,
                &drag,
                &space,
                time.as_deref(),
                &mut sheets,
                &mut nodes,
                &computed,
            ) {
                // Only axis-consistent drags are consumed by the sheet; a
                // cross-axis-dominant drag keeps bubbling to its own owner.
                drag.propagate(false);
            }
        },
    );
    entity.observe(
        move |mut end: On<PointerDragEnd>,
              theme: Option<Res<Md3Theme>>,
              mut sheets: Query<(
            &mut Md3SheetState,
            &Md3SwipeToDismiss,
            &Md3SheetDragAxis,
            Option<&mut Md3SheetDragTracker>,
            Option<&Md3SheetDetents>,
            Option<&Md3SheetSizing>,
        )>,
              styles: Query<&Md3SheetAnimationStyle>,
              mut nodes: Query<&mut Node>,
              mut specs: Query<&mut Md3LayoutSpec>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut opacities: Query<&mut AnimatedOpacityState>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut ui_transforms: Query<&mut UiTransform>,
              computed: Query<&ComputedNode>,
              mut commands: Commands,
              space: PointerSpace| {
            let finish = finish_sheet_drag(
                sheet,
                &end,
                &space,
                theme.as_deref(),
                styles.get(sheet).ok().copied(),
                &mut sheets,
                &mut nodes,
                &mut specs,
                &mut transforms,
                &mut opacities,
                &mut boxes,
                &mut ui_transforms,
                &computed,
                &mut commands,
            );
            if finish.settled {
                // WP-27-3/F37: exactly one typed drag-end per gesture
                // (the fallback settles button-consumed drags, this
                // observer the rest).
                commands.trigger(Md3SheetDragEnded {
                    entity: sheet,
                    is_closing: finish.is_closing,
                });
            }
            if finish.consumed {
                end.propagate(false);
            }
        },
    );
}

/// Settles a sheet drag whose `PointerDragEnd` was consumed below the sheet.
///
/// The stock `Button` observer stops `PointerDragEnd` propagation on the
/// button itself, so a drag that started on sheet content (a button) would
/// otherwise leave the sheet frozen mid-motion. This containment-wide
/// fallback observer walks from the event target to the owning sheet and
/// settles the gesture through the same [`finish_sheet_drag`] path; the
/// tracker's `active` flag guarantees exactly one settlement when the
/// sheet's own observer also sees the event.
pub(crate) fn on_sheet_pointer_drag_end_fallback(
    end: On<PointerDragEnd>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    // The active-tracker probe and the mutable settle path access the same
    // component, so they live in a `ParamSet` (disjoint sequential use).
    mut sheets: ParamSet<(
        Query<&Md3SheetDragTracker>,
        Query<(
            &mut Md3SheetState,
            &Md3SwipeToDismiss,
            &Md3SheetDragAxis,
            Option<&mut Md3SheetDragTracker>,
            Option<&Md3SheetDetents>,
            Option<&Md3SheetSizing>,
        )>,
    )>,
    styles: Query<&Md3SheetAnimationStyle>,
    mut nodes: Query<&mut Node>,
    mut specs: Query<&mut Md3LayoutSpec>,
    mut transforms: Query<&mut AnimatedTransformState>,
    mut opacities: Query<&mut AnimatedOpacityState>,
    mut boxes: Query<&mut AnimatedBoxState>,
    mut ui_transforms: Query<&mut UiTransform>,
    computed: Query<&ComputedNode>,
    mut commands: Commands,
    space: PointerSpace,
) {
    let mut current = Some(end.entity);
    while let Some(entity) = current {
        if sheets.p0().get(entity).is_ok_and(|tracker| tracker.active) {
            let finish = finish_sheet_drag(
                entity,
                &end,
                &space,
                theme.as_deref(),
                styles.get(entity).ok().copied(),
                &mut sheets.p1(),
                &mut nodes,
                &mut specs,
                &mut transforms,
                &mut opacities,
                &mut boxes,
                &mut ui_transforms,
                &computed,
                &mut commands,
            );
            if finish.settled {
                commands.trigger(Md3SheetDragEnded {
                    entity,
                    is_closing: finish.is_closing,
                });
            }
            return;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
}
