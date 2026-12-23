//! `CupertinoSheet`: builder, spawning and the systems that drive the sheet.

use super::shared::{scaled, spawn_vertical_spacer, step_timing};
use super::sheet_state::{
    CupertinoSheetCoverKind, CupertinoSheetCoveredDim, CupertinoSheetDismissReason,
    CupertinoSheetDismissed, CupertinoSheetDragHandle, CupertinoSheetParts,
    CupertinoSheetPointerDrag, CupertinoSheetRoot, CupertinoSheetScrim, CupertinoSheetStack,
    CupertinoSheetState, CupertinoSheetText, CupertinoSheetTextRole, SHEET_CORNER_RADIUS_DP,
    SHEET_DRAG_HANDLE_CONTENT_PADDING_DP, SHEET_DRAG_HANDLE_HEIGHT_DP,
    SHEET_DRAG_HANDLE_TOP_PADDING_DP, SHEET_DRAG_HANDLE_WIDTH_DP, SHEET_ROW_FONT_SIZE_DP,
    SHEET_TITLE_TO_ROW_SPACING_DP, SHEET_TOP_GAP_RATIO, sheet_covering_resting_offset_percent,
    sheet_should_drag_sheet,
};
use crate::components::shared::spawn_text_styled_with_size_and_color;
use crate::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoInterfaceLevelScope,
};
use crate::foundations::localization::CupertinoLocalizationLabel;
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::text::{FontWeight, LetterSpacing};
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, BorderRadius, ComputedNode, FlexDirection, Node, Overflow, PositionType,
    UiRect, UiTransform, Val,
};
use bevy::ui_widgets::{Dialog, ModalDialog, ModalDialogBarrier, RequestClose};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{PointerSpace, SafeAreaNode, TickerGate};

/// A modal sheet container with drag-to-dismiss state.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder options mirror Flutter's independent sheet flags"
)]
pub struct CupertinoSheet {
    top_gap_ratio: f32,
    enable_drag: bool,
    show_drag_handle: bool,
    initially_presented: bool,
    title: Option<String>,
    rows: Vec<String>,
    barrier_dismissible: bool,
    barrier_color: Color,
    inline_preview: bool,
    apply_safe_area: bool,
    scroll_entity: Option<Entity>,
}

impl CupertinoSheet {
    /// Creates a presented sheet with the default 8 % top gap.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            top_gap_ratio: SHEET_TOP_GAP_RATIO,
            enable_drag: true,
            show_drag_handle: false,
            initially_presented: true,
            title: None,
            rows: Vec::new(),
            barrier_dismissible: false,
            barrier_color: Color::NONE,
            inline_preview: false,
            apply_safe_area: true,
            scroll_entity: None,
        }
    }

    /// Sets the top gap ratio (`0.0..=0.9`).
    #[must_use]
    pub const fn top_gap_ratio(mut self, top_gap_ratio: f32) -> Self {
        self.top_gap_ratio = top_gap_ratio.clamp(0.0, 0.9);
        self
    }

    /// Enables or disables drag-to-dismiss.
    #[must_use]
    pub const fn enable_drag(mut self, enable_drag: bool) -> Self {
        self.enable_drag = enable_drag;
        self
    }

    /// Shows or hides the drag handle.
    #[must_use]
    pub const fn show_drag_handle(mut self, show_drag_handle: bool) -> Self {
        self.show_drag_handle = show_drag_handle;
        self
    }

    /// Whether tapping the barrier dismisses the sheet (Flutter sheet
    /// routes default to `false`).
    #[must_use]
    pub const fn barrier_dismissible(mut self, barrier_dismissible: bool) -> Self {
        self.barrier_dismissible = barrier_dismissible;
        self
    }

    /// Sets the barrier colour at full presentation (transparent by
    /// default, matching Flutter's sheet route).
    #[must_use]
    pub const fn barrier_color(mut self, barrier_color: Color) -> Self {
        self.barrier_color = barrier_color;
        self
    }

    /// Spawns the sheet settled at its resting presentation instead of
    /// animating in over the 500 ms sheet route.
    ///
    /// Use this for inline previews and showcase embeddings, where the
    /// sheet is a static block rather than a presented route. Drag-to-
    /// dismiss and the scrim wiring are unchanged.
    #[must_use]
    pub const fn inline_preview(mut self, inline_preview: bool) -> Self {
        self.inline_preview = inline_preview;
        self
    }

    /// Returns `true` when the sheet spawns settled (inline preview).
    #[must_use]
    pub const fn is_inline_preview(&self) -> bool {
        self.inline_preview
    }

    /// Keeps the sheet body clear of the bottom safe-area inset (the
    /// home indicator) by padding the body's bottom edge: Flutter's
    /// sheet route hands its child the `MediaQuery` padding
    /// (`cupertino/sheet.dart`), and the Bevy body reserves the inset
    /// for its content instead. Default `true`; set `false` when the
    /// host already pads for the inset itself, so it is not applied
    /// twice. The inset is driven at runtime by the foundation
    /// `sync_safe_area_system` (registered by `UiFoundationPlugin`,
    /// which `CupertinoPlugin` bundles); at a zero inset the layout
    /// is unchanged.
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the bottom safe-area inset is applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.apply_safe_area
    }

    /// Links a foundation scroll view whose content scrolls inside
    /// the sheet: while its `ScrollViewState.offset.y` is past the
    /// start, pointer drags keep scrolling the content; at offset
    /// `0` the drag takes over the sheet instead (Flutter's
    /// scrollable drag routing, `cupertino/sheet.dart:1160-1264`).
    /// The linked entity is only read for its offset — the host
    /// spawns and owns the scroll view (`None`, the default, keeps
    /// the plain sheet drag).
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.scroll_entity = Some(entity);
        self
    }

    /// Returns the linked scroll-view entity, if any.
    #[must_use]
    pub const fn linked_scroll_entity(&self) -> Option<Entity> {
        self.scroll_entity
    }

    /// Sets the initial presentation.
    #[must_use]
    pub const fn initially_presented(mut self, initially_presented: bool) -> Self {
        self.initially_presented = initially_presented;
        self
    }

    /// Sets the sheet title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Appends one content row.
    #[must_use]
    pub fn row(mut self, row: impl Into<String>) -> Self {
        self.rows.push(row.into());
        self
    }

    /// Appends several content rows.
    #[must_use]
    pub fn rows<I, S>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.rows.extend(rows.into_iter().map(Into::into));
        self
    }

    /// Spawns the scrim and sheet body under `parent`, returning the body.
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
        let overlay = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();

        // The scrim is spawned before the body so the sheet paints above it in
        // child order; its back-reference is filled in once the body exists.
        // It is a `ModalDialogBarrier`, not a `Button`: the modal-dialog
        // plugin turns a press on it into `RequestClose` (the same
        // pattern the dialog/action-sheet scaffold in `super::shared`
        // uses), and the gated `RequestClose` observer below decides
        // from `barrier_dismissible` whether that dismisses the sheet.
        let scrim = commands
            .spawn((
                ModalDialogBarrier,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                },
                BackgroundColor(self.barrier_color),
                Pickable {
                    should_block_lower: true,
                    is_hoverable: true,
                },
                ChildOf(overlay),
            ))
            .id();

        // An inline preview spawns settled at its resting detent; a
        // presented route animates in over the sheet route duration.
        let mut sheet_state = if self.inline_preview {
            CupertinoSheetState::with_top_gap(self.initially_presented, self.top_gap_ratio)
        } else {
            CupertinoSheetState::presenting_animated(self.initially_presented, self.top_gap_ratio)
        };
        sheet_state.enable_drag = self.enable_drag;
        sheet_state.barrier_dismissible = self.barrier_dismissible;
        sheet_state.barrier_color = self.barrier_color;
        sheet_state.scroll_entity = self.scroll_entity;

        // Flutter wraps the sheet content in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/sheet.dart:744-745`):
        // the body root carries the scope so its own and its
        // descendants' runtime colour bindings resolve elevated
        // quadrants. Plain spawn-time values authored from the
        // handed-in `theme` that no binding backs stay untouched.
        let body = commands
            .spawn((
                CupertinoSheetRoot,
                CupertinoInterfaceLevelScope::elevated(),
                // `ModalDialog` (which requires `Dialog`) gives the
                // sheet the modal tab trap and lets the modal-dialog
                // plugin stop barrier-ward press propagation at the
                // body; the detent/drag machinery stays Cupertino's
                // (Bevy has no detent-drag sheet equivalent), and the
                // plugin's barrier-Escape path is gated by the sheet's
                // own `RequestClose` observer below.
                Dialog,
                ModalDialog,
                sheet_state,
                CupertinoSheetPointerDrag::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::ZERO,
                    right: Val::ZERO,
                    bottom: Val::ZERO,
                    height: Val::Percent((1.0 - self.top_gap_ratio) * 100.0),
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::top(Val::Px(SHEET_CORNER_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                CupertinoBgColor(CupertinoColors::SECONDARY_SYSTEM_BACKGROUND),
                BackgroundColor(
                    theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_BACKGROUND),
                ),
                // Spawned sheets start at the dismissed end of the route and
                // animate in (settled when `initially_presented` is false or
                // the sheet is an inline preview).
                UiTransform::from_translation(bevy::ui::Val2::new(
                    Val::ZERO,
                    Val::Percent(if self.inline_preview && self.initially_presented {
                        0.0
                    } else {
                        100.0
                    }),
                )),
                ChildOf(overlay),
            ))
            .id();
        if self.apply_safe_area {
            commands
                .entity(body)
                .insert(SafeAreaNode::new().left(false).right(false).top(false));
        }

        // `Dialog`'s required `TabGroup` is non-modal; replace it so tabbing
        // cycles inside the sheet while it is presented.
        commands.entity(body).insert(TabGroup::modal());
        commands.entity(scrim).insert((
            CupertinoSheetScrim {
                sheet: body,
                dismissible: self.barrier_dismissible,
            },
            // A dismissible sheet scrim announces
            // `modalBarrierDismissLabel` like any modal barrier.
            CupertinoLocalizationLabel::modal_barrier(self.barrier_dismissible),
        ));
        commands.entity(scrim).observe(on_sheet_request_close);
        commands.entity(body).observe(on_sheet_focused_input);
        commands.entity(body).observe(on_sheet_request_close);
        commands.entity(body).observe(on_sheet_pointer_drag);
        commands.entity(body).observe(on_sheet_pointer_drag_end);
        commands
            .entity(body)
            .insert(CupertinoSheetParts { scrim, body });

        if self.show_drag_handle {
            let _ = commands
                .spawn((
                    CupertinoSheetDragHandle,
                    Node {
                        width: Val::Px(SHEET_DRAG_HANDLE_WIDTH_DP),
                        height: Val::Px(SHEET_DRAG_HANDLE_HEIGHT_DP),
                        // Flutter's sheet handle: 5 dp above
                        // (`dragHandleTopPadding`), 15 dp of content
                        // padding below it (`dragHandlePadding`), and a
                        // `width / 2` corner radius
                        // (`cupertino/sheet.dart:705-729`).
                        margin: UiRect::new(
                            Val::Auto,
                            Val::Auto,
                            Val::Px(SHEET_DRAG_HANDLE_TOP_PADDING_DP),
                            Val::Px(SHEET_DRAG_HANDLE_CONTENT_PADDING_DP),
                        ),
                        border_radius: BorderRadius::all(Val::Px(SHEET_DRAG_HANDLE_WIDTH_DP / 2.0)),
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    CupertinoBgColor(CupertinoColors::TERTIARY_LABEL),
                    BackgroundColor(theme.resolved_color(&CupertinoColors::TERTIARY_LABEL)),
                    Pickable::IGNORE,
                    ChildOf(body),
                ))
                .id();
        }

        if let Some(title) = &self.title {
            // WP-26-5/CUP-F01: the title binds the theme `text` style
            // with the semibold merge and its colour resolution.
            let mut title_style = theme.text_theme.text.clone();
            title_style.font_weight = FontWeight::SEMIBOLD.0;
            let title_color = theme
                .text_theme
                .text
                .resolved_binding_color()
                .unwrap_or(CupertinoColors::LABEL);
            let text = spawn_text_styled_with_size_and_color(
                commands,
                body,
                title,
                &title_style,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                title_color,
            );
            // The title colour already resolves from `textTheme.text`
            // above; its tracking (-0.41, `cupertino/text_theme.dart:23`)
            // rides along instead of dropping to the default.
            commands.entity(text).insert((
                CupertinoSheetText {
                    role: CupertinoSheetTextRole::Title,
                    index: 0,
                },
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
            // Flutter separates the title from the first row by 4 dp.
            let _ = spawn_vertical_spacer(commands, body, SHEET_TITLE_TO_ROW_SPACING_DP);
        }

        for (index, row) in self.rows.iter().enumerate() {
            let text = spawn_text_styled_with_size_and_color(
                commands,
                body,
                row,
                &theme.text_theme.text,
                theme,
                scaled(theme, SHEET_ROW_FONT_SIZE_DP),
                CupertinoColors::SECONDARY_LABEL,
            );
            commands.entity(text).insert((
                CupertinoSheetText {
                    role: CupertinoSheetTextRole::Row,
                    index,
                },
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
        }

        // Covered-page dim: spawned last so it paints above the content; the
        // step system mirrors `covered_dim_opacity` into it each frame
        // (zero for sheet-on-sheet coverage) and drives the body's own
        // corner radius from `covered_corner_radius_dp`. Pointer-transparent:
        // a covered sheet's content stays inert through its own scrim/stack,
        // and the dim must never swallow the covering sheet's gestures.
        let _ = commands
            .spawn((
                CupertinoSheetCoveredDim { sheet: body },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::ZERO,
                    right: Val::ZERO,
                    top: Val::ZERO,
                    bottom: Val::ZERO,
                    border_radius: BorderRadius::top(Val::Px(SHEET_CORNER_RADIUS_DP)),
                    ..Node::default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
                Pickable::IGNORE,
                ChildOf(body),
            ))
            .id();

        body
    }
}

impl Default for CupertinoSheet {
    fn default() -> Self {
        Self::new()
    }
}

/// Starts `sheet`'s exit with `reason`; [`CupertinoSheetDismissed`]
/// fires from the step system once the detent settles at `0` (the
/// modal lifecycle contract in `super::shared`).
fn dismiss_sheet(
    sheets: &mut Query<&mut CupertinoSheetState>,
    sheet: Entity,
    reason: CupertinoSheetDismissReason,
) {
    let Ok(mut state) = sheets.get_mut(sheet) else {
        return;
    };
    if !state.presented {
        return;
    }
    state.begin_dismiss(reason);
}

/// Finds the nearest ancestor (or self) carrying [`CupertinoSheetRoot`].
fn nearest_sheet(
    entity: Entity,
    sheets: &Query<&CupertinoSheetRoot>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = Some(entity);
    while let Some(candidate) = current {
        if sheets.get(candidate).is_ok() {
            return Some(candidate);
        }
        current = parents.get(candidate).ok().map(ChildOf::parent);
    }
    None
}

/// Resolved sheet height in logical pixels for drag normalisation, falling
/// back to a 600 dp reference in headless runs without a layout pass.
fn sheet_height_px(nodes: &Query<&ComputedNode>, sheet: Entity) -> f32 {
    if let Ok(computed) = nodes.get(sheet) {
        let scale = computed.inverse_scale_factor;
        let scale = positive_or(scale, 1.0);
        let height = computed.size().y * scale;
        if height.is_finite() && height > 0.0 {
            return height;
        }
    }
    600.0
}

/// Observer: pointer drags on the sheet body feed `drag_update` with the
/// delta as a fraction of the sheet height (Flutter's sheet recognizer).
fn on_sheet_pointer_drag(
    drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    sheets: Query<&CupertinoSheetRoot>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoSheetState>,
    mut trackers: Query<&mut CupertinoSheetPointerDrag>,
    nodes: Query<&ComputedNode>,
    scroll_states: Query<&bevy_ui_foundation::ScrollViewState>,
    space: PointerSpace,
) {
    let Some(sheet) = nearest_sheet(drag.entity, &sheets, &parents) else {
        return;
    };
    let Ok(mut state) = states.get_mut(sheet) else {
        return;
    };
    if !state.enable_drag {
        return;
    }
    // Scrollable drag routing: while a linked scroll view is scrolled
    // away from its start, its own drag handling keeps the gesture;
    // the sheet drag takes over only at offset 0
    // (`sheet_should_drag_sheet`, `cupertino/sheet.dart:1160-1264`).
    if let Some(scroll_entity) = state.scroll_entity
        && let Ok(scroll) = scroll_states.get(scroll_entity)
        && !sheet_should_drag_sheet(scroll.offset.y)
    {
        return;
    }
    let delta = space.to_dp(drag.delta);
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    if let Ok(mut tracker) = trackers.get_mut(sheet) {
        tracker.record(delta.y, dt);
    }
    let height = sheet_height_px(&nodes, sheet);
    state.drag_update(delta.y / height);
}

/// Observer: ending a pointer drag hands the tracked velocity (screen
/// heights per second) to `drag_end` and reports a drag dismissal.
fn on_sheet_pointer_drag_end(
    drag: On<PointerDragEnd>,
    sheets: Query<&CupertinoSheetRoot>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoSheetState>,
    mut trackers: Query<&mut CupertinoSheetPointerDrag>,
    nodes: Query<&ComputedNode>,
) {
    let Some(sheet) = nearest_sheet(drag.entity, &sheets, &parents) else {
        return;
    };
    let velocity_px = trackers
        .get_mut(sheet)
        .map_or_default(|mut tracker| tracker.take_velocity());
    let height = sheet_height_px(&nodes, sheet);
    let Ok(mut state) = states.get_mut(sheet) else {
        return;
    };
    if !state.enable_drag || !state.dragging {
        return;
    }
    // `drag_end` records the `Drag` pending reason when it dismisses;
    // the settled event fires from the step system (see
    // `dismiss_sheet`).
    let _ = state.drag_end(velocity_px / height);
}

/// Observer: Escape dismisses the sheet that contains the focused
/// entity, but only when the sheet opted into a dismissible barrier
/// (Flutter sheet routes are non-dismissible by default,
/// `barrierDismissible: false` at `cupertino/sheet.dart:776-779`, and
/// the modal barrier plugin gates Escape the same way). A gated
/// Escape does not stop propagation, so hosts can still observe it.
fn on_sheet_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    sheets: Query<&CupertinoSheetRoot>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoSheetState>,
) {
    if input.input.state != ButtonState::Pressed || input.input.key_code != KeyCode::Escape {
        return;
    }
    let Some(sheet) = nearest_sheet(input.focused_entity, &sheets, &parents) else {
        return;
    };
    if !states
        .get(sheet)
        .is_ok_and(|state| state.barrier_dismissible)
    {
        return;
    }
    input.propagate(false);
    dismiss_sheet(&mut states, sheet, CupertinoSheetDismissReason::Escape);
}

/// Observer: a `RequestClose` dismisses the sheet, gated by
/// `barrier_dismissible` exactly like Escape. The modal-dialog plugin
/// raises it for a press on the `ModalDialogBarrier` scrim (source is
/// the scrim entity, reported as [`CupertinoSheetDismissReason::Scrim`])
/// or for Escape reaching the barrier; a host-raised `RequestClose`
/// sourced at the body keeps the historical Escape reason.
fn on_sheet_request_close(
    request: On<RequestClose>,
    sheets: Query<&CupertinoSheetRoot>,
    scrims: Query<&CupertinoSheetScrim>,
    parents: Query<&ChildOf>,
    mut states: Query<&mut CupertinoSheetState>,
) {
    let (sheet, reason) = if let Ok(scrim) = scrims.get(request.source) {
        (scrim.sheet, CupertinoSheetDismissReason::Scrim)
    } else if let Some(sheet) = nearest_sheet(request.source, &sheets, &parents) {
        (sheet, CupertinoSheetDismissReason::Escape)
    } else {
        return;
    };
    if !states
        .get(sheet)
        .is_ok_and(|state| state.barrier_dismissible)
    {
        return;
    }
    dismiss_sheet(&mut states, sheet, reason);
}

/// Reconciles the sheet stack with one frame of active sheets.
///
/// `active` lists `(body, progress)` for sheets that are presented or
/// still animating out, in presentation (insertion) order. Retained
/// sheets keep their stack position (hosts may reorder
/// [`CupertinoSheetStack::sheets`] themselves); newcomers — spawned or
/// re-presented sheets — are assigned increasing insertion sequences
/// from the stack's monotonic counter in `active` order and appended
/// on top in that sequence order, so a sheet inserted later always
/// covers earlier ones regardless of entity index (indices are reused
/// and do not track presentation order). Settled-dismissed and
/// despawned sheets drop out, together with their sequences.
fn sync_cupertino_sheet_stack(stack: &mut CupertinoSheetStack, active: &[(Entity, f32)]) {
    stack
        .sheets
        .extract_if(.., |entity| {
            !active.iter().any(|(candidate, _)| candidate == entity)
        })
        .for_each(drop);
    let active_entities: Vec<Entity> = active.iter().map(|(entity, _)| *entity).collect();
    stack.forget_inactive(&active_entities);
    let mut newcomers: Vec<(u64, Entity)> = Vec::new();
    for entity in active_entities {
        if !stack.sheets.contains(&entity)
            && !newcomers.iter().any(|(_, newcomer)| *newcomer == entity)
        {
            let sequence = stack.assign_sequence(entity);
            newcomers.push((sequence, entity));
        }
    }
    newcomers.sort_by_key(|(sequence, _)| *sequence);
    stack
        .sheets
        .extend(newcomers.into_iter().map(|(_, entity)| entity));
}

/// Advances every sheet detent, drives the covered-page auto-link, and
/// mirrors detent/coverage into the scrim and body.
///
/// The transform is applied from the current progress on every frame —
/// including mid-drag, where `drag_offset`/`stretch` move without any
/// detent animation running (previously skipped, freezing the sheet while
/// dragging).
///
/// The auto-link runs between advancing the detents and applying the
/// transforms, inside this one system, so a sheet below mirrors its
/// covering neighbour's new progress in the very frame it advances —
/// forward while the neighbour presents, in reverse while it dismisses.
/// Folding it in here also avoids a second system contending for
/// [`CupertinoSheetState`]. Sheets missing from the stack (fully
/// dismissed) and manually driven sheets keep their covered value.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive sheet step: detent advance, stack auto-link, and scrim/body mirroring in one system"
)]
pub fn step_cupertino_sheets_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<bevy_ui_foundation::UiMotionConfig>>,
    stack: Option<ResMut<CupertinoSheetStack>>,
    mut sheets: Query<(Entity, &mut CupertinoSheetState, &CupertinoSheetParts)>,
    mut scrims: Query<
        &mut BackgroundColor,
        (With<CupertinoSheetScrim>, Without<CupertinoSheetCoveredDim>),
    >,
    mut bodies: Query<
        (
            &mut Node,
            &mut UiTransform,
            Option<&Pickable>,
            Option<&TabGroup>,
        ),
        (With<CupertinoSheetRoot>, Without<CupertinoSheetScrim>),
    >,
    mut scrim_pickables: Query<
        &mut Pickable,
        (With<CupertinoSheetScrim>, Without<CupertinoSheetRoot>),
    >,
    mut dims: Query<
        (&CupertinoSheetCoveredDim, &mut BackgroundColor),
        (
            With<CupertinoSheetCoveredDim>,
            Without<CupertinoSheetRoot>,
            Without<CupertinoSheetScrim>,
        ),
    >,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let (dt, reduced_motion) = step_timing(time.as_deref(), theme.as_deref(), motion.as_deref());

    // First pass: advance every detent and snapshot the sheets that are
    // presenting or still animating out, for the stack reconciliation.
    // Sheets under a disabled `TickerMode` gate accrue muted time and
    // write nothing unless a pointer-driven drag is in flight
    // (WP-27-3/C-L16, WP-29-1/ANIM-15).
    let mut active: Vec<(Entity, f32)> = Vec::new();
    let mut paintable: Vec<Entity> = Vec::new();
    for (entity, mut state, parts) in &mut sheets {
        if ticker_gate.allows(entity) {
            let _ = state.advance(dt, reduced_motion);
        } else {
            state.advance_muted(dt, reduced_motion);
            if !state.dragging {
                if state.presented || (state.is_animating() && state.progress() > f32::EPSILON) {
                    active.push((parts.body, state.progress()));
                }
                continue;
            }
        }
        paintable.push(entity);
        if state.presented || (state.is_animating() && state.progress() > f32::EPSILON) {
            active.push((parts.body, state.progress()));
        }
    }

    // Each stacked sheet mirrors the progress of the sheet directly
    // above it; the topmost sheet mirrors 0.0 (uncovered). Every
    // stacked sheet except the bottom one covers another sheet, so
    // it rests at Flutter's −0.02 covering offset
    // (`_kBottomUpTweenWhenCoveringOtherSheet`).
    let mut covered_targets: Vec<(Entity, f32)> = Vec::new();
    let mut covering_sheets: Vec<Entity> = Vec::new();
    if let Some(mut stack) = stack {
        sync_cupertino_sheet_stack(&mut stack, &active);
        for (index, entity) in stack.sheets.iter().enumerate() {
            if index > 0 {
                covering_sheets.push(*entity);
            }
            let target = stack
                .sheets
                .get(index + 1)
                .and_then(|covering| {
                    active
                        .iter()
                        .find(|(candidate, _)| candidate == covering)
                        .map(|(_, progress)| *progress)
                })
                .unwrap_or(0.0);
            covered_targets.push((*entity, target));
        }
    }
    let dark = matches!(
        theme
            .as_deref()
            .map(CupertinoThemeData::resolved_brightness),
        Some(CupertinoBrightness::Dark)
    );

    let mut covered_paint: Vec<(Entity, Color, f32)> = Vec::new();
    for (entity, mut state, parts) in &mut sheets {
        if !paintable.contains(&entity) {
            continue;
        }
        let covered_target = if state.covered_progress_manual {
            None
        } else {
            covered_targets
                .iter()
                .find(|(entity, _)| *entity == parts.body)
                .map(|(_, target)| *target)
        };
        if let Some(target) = covered_target {
            // Stack-driven coverage is sheet-on-sheet (mid-up
            // transition), as opposed to the manual covered-page kind.
            state.covered_kind = CupertinoSheetCoverKind::SheetOnSheet;
            state.drive_covered_progress(target);
        }
        covered_paint.push((
            parts.body,
            state.covered_dim_color(dark),
            state.covered_dim_opacity(),
        ));
        let progress = state.progress();
        if let Ok(mut background) = scrims.get_mut(parts.scrim) {
            let expected = state
                .barrier_color
                .with_alpha(state.barrier_color.alpha() * progress);
            if background.0 != expected {
                background.0 = expected;
            }
        }
        // Modal exit lifecycle: the settled-dismissed event fires
        // once the detent settles at zero; while not presented the
        // body/scrim are non-pickable and the modal tab group is
        // dropped, and re-presenting restores both (all writes
        // guarded on divergence).
        if let Some(reason) = state.take_settled_dismiss() {
            commands.trigger(CupertinoSheetDismissed {
                entity: parts.body,
                reason,
            });
        }
        if let Ok(mut pickable) = scrim_pickables.get_mut(parts.scrim) {
            if state.presented {
                if !pickable.should_block_lower || !pickable.is_hoverable {
                    *pickable = Pickable {
                        should_block_lower: true,
                        is_hoverable: true,
                    };
                }
            } else if pickable.should_block_lower || pickable.is_hoverable {
                *pickable = Pickable::IGNORE;
            }
        }
        if let Ok((mut node, mut transform, body_pickable, body_tab)) = bodies.get_mut(parts.body) {
            if state.presented {
                if body_tab.is_none() {
                    commands.entity(parts.body).insert(TabGroup::modal());
                }
                if body_pickable
                    .is_some_and(|pickable| !pickable.should_block_lower && !pickable.is_hoverable)
                {
                    commands.entity(parts.body).insert(Pickable::default());
                }
            } else {
                if body_tab.is_some() {
                    commands.entity(parts.body).remove::<TabGroup>();
                }
                if body_pickable
                    .is_none_or(|pickable| pickable.should_block_lower || pickable.is_hoverable)
                {
                    commands.entity(parts.body).insert(Pickable::IGNORE);
                }
            }
            let covering_offset = sheet_covering_resting_offset_percent(
                progress,
                covering_sheets.contains(&parts.body),
            );
            // Flutter scales a covered sheet about its top-centre
            // (`Alignment.topCenter`, `cupertino/sheet.dart:356-358,
            // 412-414`); Bevy scales about the centre, so the
            // top-pivot compensation shifts the translation up by
            // `(1 - scale)` half-heights.
            let translation = Val::Percent(
                f32::mul_add(1.0 - progress, 100.0, state.covered_offset_percent())
                    + covering_offset
                    + state.covered_top_pivot_offset_percent(),
            );
            if transform.translation.y != translation {
                transform.translation.y = translation;
            }
            let scale = Vec2::splat(state.covered_scale());
            if transform.scale != scale {
                transform.scale = scale;
            }
            // The covered corner radius animates on the body itself
            // (constant 12 dp sheet-on-sheet, 0 -> 12 dp for a covered
            // page); the body's clip shapes the dim overlay above it.
            let radius = BorderRadius::top(Val::Px(state.covered_corner_radius_dp()));
            if node.border_radius != radius {
                node.border_radius = radius;
            }
            let height = Val::Percent((1.0 - state.effective_top_gap_ratio()) * 100.0);
            if node.height != height {
                node.height = height;
            }
        }
    }

    // Paint each covered sheet's dim overlay alpha from the snapshot
    // taken above. Sheet-on-sheet coverage snapshots a zero opacity
    // (no dim), and the corner radius now lives on the body node in
    // the loop above, so the overlay only carries its constant
    // spawned radius and is shaped by the body's clip.
    for (dim, mut background) in &mut dims {
        let Some((_, base_color, opacity)) =
            covered_paint.iter().find(|(sheet, ..)| *sheet == dim.sheet)
        else {
            continue;
        };
        let expected_color = base_color.with_alpha(*opacity);
        if background.0 != expected_color {
            background.0 = expected_color;
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp_const,
    reason = "assertions on just-spawned fixture entities and the exact painted alpha"
)]
mod tests {
    use super::*;
    use crate::components::containment::SHEET_COVERED_DIM_OPACITY;
    use bevy::app::App;
    use bevy::color::Alpha;
    use bevy::ecs::entity::Entity;
    use bevy::input_focus::tab_navigation::TabGroup;
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::BackgroundColor;
    use bevy::ui_widgets::{Dialog, ModalDialog, ModalDialogBarrier};

    /// Entity with a raw index (generation 0), for index-vs-insertion cases.
    fn entity(index: u32) -> Entity {
        Entity::from_bits(u64::from(index))
    }

    #[test]
    fn newcomers_follow_insertion_sequence_not_entity_index() {
        // The pre-spawned low-index sheet is inserted (presented) after
        // the high-index one, so it must cover it: entity-index order is
        // exactly reversed against insertion order.
        // `from_bits` takes the `to_bits` encoding, whose index bits run
        // opposite to `index_u32`, so 9 encodes the smaller index.
        let later = entity(9);
        let earlier = entity(2);
        assert!(
            later.index_u32() < earlier.index_u32(),
            "later index {} earlier index {}",
            later.index_u32(),
            earlier.index_u32()
        );
        let mut stack = CupertinoSheetStack::default();
        sync_cupertino_sheet_stack(&mut stack, &[(earlier, 1.0), (later, 1.0)]);
        assert_eq!(stack.sheets, [earlier, later]);
        assert_eq!(stack.top(), Some(later));
        assert_eq!(stack.sequence_of(earlier), Some(0));
        assert_eq!(stack.sequence_of(later), Some(1));

        // Retained sheets keep position; a re-presented sheet is a
        // newcomer again with a fresh, larger sequence and goes on top.
        sync_cupertino_sheet_stack(&mut stack, &[(later, 1.0)]);
        assert_eq!(stack.sheets, [later]);
        assert_eq!(stack.sequence_of(earlier), None, "dropped sheets forget");
        sync_cupertino_sheet_stack(&mut stack, &[(later, 1.0), (earlier, 1.0)]);
        assert_eq!(stack.sheets, [later, earlier]);
        assert_eq!(stack.top(), Some(earlier));
        assert_eq!(stack.sequence_of(earlier), Some(2), "counter is monotonic");
        assert_eq!(stack.sequence_of(later), Some(1), "retained keeps its own");
    }

    fn sheet_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoContainmentPlugin);
        app
    }

    fn spawn_sheet(app: &mut App, barrier_dismissible: bool) -> Entity {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoSheet::new()
            .inline_preview(true)
            .barrier_dismissible(barrier_dismissible)
            .title("Sheet")
            .row("Row")
            .spawn(&mut commands, parent, &theme)
    }

    #[test]
    fn sheet_body_carries_elevated_interface_level_scope() {
        // Flutter wraps the sheet content in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/sheet.dart:744-745`).
        let mut app = sheet_test_app();
        let body = spawn_sheet(&mut app, false);
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<CupertinoInterfaceLevelScope>(body),
            Some(&CupertinoInterfaceLevelScope::elevated())
        );
    }

    #[test]
    fn sheet_text_letter_spacing_follows_theme_text_style() {
        // The sheet title/row colours resolve from `textTheme.text`
        // (`cupertino/text_theme.dart:19-27`): 17 pt with -0.41 tracking.
        // The tracking must ride along, not drop to Bevy's default zero.
        let mut app = sheet_test_app();
        let _body = spawn_sheet(&mut app, false);
        app.world_mut().flush();
        let mut query = app
            .world_mut()
            .query::<(&CupertinoSheetText, &LetterSpacing)>();
        let spacings: Vec<_> = query
            .iter(app.world())
            .map(|(text, spacing)| (text.role, *spacing))
            .collect();
        assert_eq!(spacings.len(), 2);
        assert!(
            spacings
                .iter()
                .all(|(_, spacing)| *spacing == LetterSpacing::Px(-0.41)),
            "title and row tracking: {spacings:?}"
        );
        assert!(
            spacings
                .iter()
                .any(|(role, _)| *role == CupertinoSheetTextRole::Title)
        );
        assert!(
            spacings
                .iter()
                .any(|(role, _)| *role == CupertinoSheetTextRole::Row)
        );
    }

    #[test]
    fn elevated_sheet_in_dark_mode_resolves_elevated_background_despite_base_theme() {
        // Flutter wraps the sheet content in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/sheet.dart:744-745`).
        // The sheet body binds `secondarySystemBackground`, whose dark
        // base quadrant is 28, 28, 30 and dark-elevated quadrant is
        // 44, 44, 46 (`cupertino/colors.dart:526-535`): with the global
        // theme at dark base, the stamped scope must lift the binding
        // to the elevated value on the next frame.
        let mut app = sheet_test_app();
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Dark);
        let body = spawn_sheet(&mut app, false);
        app.world_mut().flush();
        let authored = app
            .world()
            .get::<BackgroundColor>(body)
            .map(|background| background.0);
        assert_eq!(authored, Some(Color::srgb_u8(28, 28, 30)));
        app.update();
        let resolved = app
            .world()
            .get::<BackgroundColor>(body)
            .map(|background| background.0);
        assert_eq!(resolved, Some(Color::srgb_u8(44, 44, 46)));
    }

    #[test]
    fn sheet_body_carries_dialog_role_and_modal_tab_group() {
        let mut app = sheet_test_app();
        let body = spawn_sheet(&mut app, false);
        app.world_mut().flush();
        assert!(app.world().get::<Dialog>(body).is_some());
        assert!(app.world().get::<ModalDialog>(body).is_some());
        assert!(app.world().get::<TabGroup>(body).unwrap().modal);
        // The scrim is the modal barrier (press -> gated
        // `RequestClose`), not a `Button` with its own activate path.
        let scrim = app.world().get::<CupertinoSheetParts>(body).unwrap().scrim;
        assert!(app.world().get::<ModalDialogBarrier>(scrim).is_some());
        assert!(app.world().get::<bevy::ui_widgets::Button>(scrim).is_none());
    }

    #[test]
    fn covered_dim_overlay_is_painted_by_the_step_system() {
        let mut app = sheet_test_app();
        let body = spawn_sheet(&mut app, false);
        app.world_mut().flush();
        let dim = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoSheetCoveredDim>>();
            query
                .iter(app.world())
                .next()
                .unwrap_or(Entity::PLACEHOLDER)
        };
        assert_ne!(dim, Entity::PLACEHOLDER);
        assert_eq!(
            app.world()
                .get::<CupertinoSheetCoveredDim>(dim)
                .unwrap()
                .sheet,
            body
        );
        // Uncovered: fully transparent.
        assert_eq!(
            app.world().get::<BackgroundColor>(dim).unwrap().0.alpha(),
            0.0
        );
        app.world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap()
            .set_covered_progress(1.0);
        app.update();
        let world = app.world();
        // Manual coverage is the covered-page kind: dim at full
        // opacity, and the animated corner radius on the body node
        // (12 dp at full coverage), not on this overlay.
        assert_eq!(
            world.get::<BackgroundColor>(dim).unwrap().0.alpha(),
            SHEET_COVERED_DIM_OPACITY
        );
        assert_eq!(
            world.get::<Node>(body).unwrap().border_radius.top_left.x,
            Val::Px(SHEET_CORNER_RADIUS_DP)
        );

        // Sheet-on-sheet coverage (the stack auto-link kind) paints no
        // dim: Flutter's secondary sheet transition has no opacity
        // tween (`cupertino/sheet.dart:395-423`), keeps the constant
        // 12 dp body radius, and scales about the top centre.
        let mut stacked = CupertinoSheetState::new(true);
        stacked.drive_covered_progress(1.0);
        assert_eq!(stacked.covered_kind, CupertinoSheetCoverKind::SheetOnSheet);
        assert_eq!(stacked.covered_dim_opacity(), 0.0);
        assert_eq!(stacked.covered_corner_radius_dp(), SHEET_CORNER_RADIUS_DP);
        // `SHEET_COVERED_SCALE` 0.9165 (`cupertino/sheet.dart` scale tween).
        let expected_pivot = (0.9165 - 1.0) * 50.0;
        assert!(
            (stacked.covered_top_pivot_offset_percent() - expected_pivot).abs() < 1e-6,
            "top-pivot compensation {} vs {expected_pivot}",
            stacked.covered_top_pivot_offset_percent()
        );
        app.world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap()
            .covered_progress = 1.0;
        app.world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap()
            .covered_progress_manual = true;
        app.world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap()
            .covered_kind = CupertinoSheetCoverKind::SheetOnSheet;
        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<BackgroundColor>(dim).unwrap().0.alpha(),
            0.0,
            "sheet-on-sheet coverage paints no dim"
        );
        assert_eq!(
            world.get::<Node>(body).unwrap().border_radius.top_left.x,
            Val::Px(SHEET_CORNER_RADIUS_DP),
            "sheet-on-sheet body radius stays constant"
        );
    }

    #[test]
    fn barrier_click_dismisses_only_when_dismissible() {
        // The scrim is a `ModalDialogBarrier`: a press on it becomes a
        // `RequestClose` from the modal-dialog plugin, gated by the
        // sheet's `barrier_dismissible` (Flutter default `false`,
        // `cupertino/sheet.dart:776-779`).
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::{Pointer, PointerPress};
        use bevy::picking::pointer::{Location, PointerButton, PointerId};

        let press_barrier = |app: &mut App, barrier_dismissible: bool| {
            let body = spawn_sheet(app, barrier_dismissible);
            app.world_mut().flush();
            let scrim = app.world().get::<CupertinoSheetParts>(body).unwrap().scrim;
            let pointer = Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1280,
                        height: 720,
                    },
                    position: Vec2::new(10.0, 10.0),
                },
            );
            app.world_mut().trigger(PointerPress {
                entity: scrim,
                pointer,
                button: PointerButton::Primary,
                hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
                count: 1,
            });
            app.update();
            app.world()
                .get::<CupertinoSheetState>(body)
                .is_some_and(|state| state.presented)
        };

        let mut app = sheet_test_app();
        assert!(
            !press_barrier(&mut app, true),
            "dismissible barrier tap dismisses"
        );

        let mut app = sheet_test_app();
        assert!(
            press_barrier(&mut app, false),
            "non-dismissible barrier tap keeps the sheet (Flutter default)"
        );
    }

    /// App with the foundation safe-area sync registered (the bundle
    /// `CupertinoPlugin` adds) and a 34 dp bottom inset (home
    /// indicator; cf. Flutter `MediaQuery.viewPadding.bottom` in
    /// `cupertino/bottom_tab_bar.dart:148`).
    fn safe_area_sheet_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoContainmentPlugin);
        app.insert_resource(bevy_ui_foundation::SafeAreaInsets::new(
            47.0, 0.0, 34.0, 0.0,
        ));
        app
    }

    fn spawn_safe_area_sheet(app: &mut App, apply_safe_area: bool) -> Entity {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoSheet::new()
            .inline_preview(true)
            .apply_safe_area(apply_safe_area)
            .title("Sheet")
            .spawn(&mut commands, parent, &theme)
    }

    #[test]
    fn sheet_body_applies_bottom_safe_area_inset() {
        let mut app = safe_area_sheet_app();
        let body = spawn_safe_area_sheet(&mut app, true);
        app.world_mut().flush();
        app.update();

        let world = app.world();
        let node = world.get::<SafeAreaNode>(body).unwrap();
        assert!(node.edges.bottom);
        assert!(!node.edges.top);
        let padding = world.get::<Node>(body).unwrap().padding;
        assert_eq!(padding.bottom, Val::Px(34.0));
        assert_eq!(padding.top, Val::ZERO);
    }

    #[test]
    fn sheet_safe_area_opt_out_leaves_padding_unchanged() {
        let mut app = safe_area_sheet_app();
        let body = spawn_safe_area_sheet(&mut app, false);
        app.world_mut().flush();
        app.update();

        let world = app.world();
        assert!(world.get::<SafeAreaNode>(body).is_none());
        assert_eq!(world.get::<Node>(body).unwrap().padding, UiRect::default());
    }

    #[test]
    fn drag_handle_geometry_matches_flutter_sheet_mock() {
        // 5 dp above, 15 dp below, radius width/2
        // (`cupertino/sheet.dart:705-729`).
        let mut app = sheet_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let body = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoSheet::new()
                .inline_preview(true)
                .show_drag_handle(true)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let handle = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoSheetDragHandle>>();
            query.iter(app.world()).next().expect("drag handle")
        };
        let node = app.world().get::<Node>(handle).unwrap();
        let _ = body;
        assert_eq!(node.margin.top, Val::Px(SHEET_DRAG_HANDLE_TOP_PADDING_DP));
        assert_eq!(
            node.margin.bottom,
            Val::Px(SHEET_DRAG_HANDLE_CONTENT_PADDING_DP)
        );
        assert_eq!(
            node.border_radius.top_left.x,
            Val::Px(SHEET_DRAG_HANDLE_WIDTH_DP / 2.0)
        );
        assert_eq!(node.width, Val::Px(SHEET_DRAG_HANDLE_WIDTH_DP));
        assert_eq!(node.height, Val::Px(SHEET_DRAG_HANDLE_HEIGHT_DP));
    }

    #[test]
    fn linked_scroll_view_keeps_the_drag_away_from_offset_zero() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy_ui_foundation::{IntoUiElement, ScrollAxis, ScrollView, ScrollViewState};

        let mut app = sheet_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (body, scroller) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let scroller =
                ScrollView::new(ScrollAxis::Vertical).spawn_into(&mut commands, Some(parent));
            let body = CupertinoSheet::new()
                .inline_preview(true)
                .scroll_entity(scroller)
                .title("Sheet")
                .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            (body, scroller)
        };
        let pointer = bevy::picking::events::Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        );
        let drag = |app: &mut App| {
            app.world_mut().trigger(PointerDrag {
                entity: body,
                pointer: pointer.clone(),
                button: PointerButton::Primary,
                distance: Vec2::new(0.0, 60.0),
                delta: Vec2::new(0.0, 60.0),
            });
            app.update();
        };

        // Content scrolled away from the start: the scroll view keeps
        // the gesture, the sheet does not move.
        app.world_mut()
            .get_mut::<ScrollViewState>(scroller)
            .expect("scroll state")
            .offset
            .y = 10.0;
        drag(&mut app);
        assert_eq!(
            app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .drag_offset,
            0.0
        );

        // Back at offset 0 the drag takes over the sheet.
        app.world_mut()
            .get_mut::<ScrollViewState>(scroller)
            .expect("scroll state")
            .offset
            .y = 0.0;
        drag(&mut app);
        assert!(
            app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .drag_offset
                > 0.0,
            "sheet drag takes over at scroll offset 0"
        );
    }

    /// Triggers the end of a primary-button pointer drag on `entity`.
    fn end_sheet_pointer_drag(app: &mut App, entity: Entity) {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};

        app.world_mut().trigger(PointerDragEnd {
            entity,
            pointer: bevy::picking::events::Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1280,
                        height: 720,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            distance: Vec2::ZERO,
        });
        app.world_mut().flush();
    }

    #[test]
    fn pointer_drag_end_after_dismiss_does_not_resurrect_sheet() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};

        let mut app = sheet_test_app();
        let body = spawn_sheet(&mut app, false);
        app.world_mut().flush();

        // A pointer drag is in flight on the sheet.
        app.world_mut().trigger(PointerDrag {
            entity: body,
            pointer: bevy::picking::events::Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1280,
                        height: 720,
                    },
                    position: Vec2::ZERO,
                },
            ),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, 60.0),
            delta: Vec2::new(0.0, 60.0),
        });
        app.world_mut().flush();
        assert!(
            app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .dragging,
            "pointer drag started a sheet drag"
        );

        // The sheet is dismissed (e.g. programmatically or via Escape)
        // while that drag is still in progress.
        app.world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap()
            .dismiss();
        let dismissed_detent = app.world().get::<CupertinoSheetState>(body).unwrap().detent;
        assert!(
            !app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .presented,
            "dismiss starts the exit"
        );

        // The late `PointerDragEnd` must not resurrect the sheet or
        // replace its exit detent with a `drag_end` animation back to 1.0.
        end_sheet_pointer_drag(&mut app, body);

        let state = app.world().get::<CupertinoSheetState>(body).unwrap();
        assert!(
            !state.presented,
            "late PointerDragEnd does not resurrect a dismissed sheet"
        );
        assert!(!state.dragging);
        assert_eq!(
            state.detent, dismissed_detent,
            "late PointerDragEnd keeps the dismiss detent"
        );
    }

    #[test]
    fn pointer_drag_end_with_drag_disabled_does_not_clobber_detent() {
        let mut app = sheet_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let body = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            // Not an inline preview: the entry detent is animating in.
            CupertinoSheet::new()
                .enable_drag(false)
                .title("Sheet")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();

        let entry_detent = app.world().get::<CupertinoSheetState>(body).unwrap().detent;
        assert!(
            !app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .enable_drag
        );
        assert!(
            app.world()
                .get::<CupertinoSheetState>(body)
                .unwrap()
                .is_animating(),
            "entry animation is in flight"
        );

        // `PointerDragEnd` arrives even though no sheet drag ever
        // started (`enable_drag(false)`); it must leave the entry
        // detent untouched instead of replacing it via `drag_end`.
        end_sheet_pointer_drag(&mut app, body);

        let state = app.world().get::<CupertinoSheetState>(body).unwrap();
        assert!(state.presented, "sheet stays presented");
        assert!(!state.dragging);
        assert_eq!(
            state.detent, entry_detent,
            "PointerDragEnd with drag disabled does not clobber the detent animation"
        );
    }
}
