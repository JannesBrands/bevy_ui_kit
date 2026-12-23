//! Canonical object snapshots (`parity.snapshot/v1`) for the Bevy side
//! of the parity diff.
//!
//! At every phase end the collector walks the gallery ECS in DFS
//! document order and emits one node per *snapshot entity*.
//!
//! The walk follows Bevy `Children` insertion order, with roots sorted
//! by entity bits for determinism.
//!
//! Snapshot entities are entities carrying a [`ParityKey`], entities
//! whose primary component maps to a known widget family in the
//! [`kind_for`] table, the preview scroller, and standalone `Text`
//! entities outside a claiming widget root.
//!
//! The [`kind_for`] table is the counterpart of the Flutter side's
//! widget-type allowlist: many gallery builders attach
//! meta/interaction only to some roots, and hover-tracking surfaces
//! that carry interaction state without a widget family are
//! deliberately not nodes.
//!
//! That predicate mirrors the Flutter side's keyed/semantics/allowlist
//! nodes, so both backends describe the same logical widget tree even
//! though Bevy's concrete entity tree is deeper.
//!
//! Claiming mirrors the Flutter rule (`_isClaimingRoot` in the Flutter
//! collector header). Leaf kinds and claiming-composite kinds claim
//! their subtree type-based, keyed or not (see `is_leaf_kind` and
//! `tables::is_claiming_composite_kind`); unkeyed semantics-only
//! kinds claim only when emitted.
//!
//! Unkeyed `button`/`generic`/`node` descendants under a claiming
//! ancestor are internal duplicates and are suppressed, while keyed
//! nodes always emit.
//!
//! Standalone icon-glyph text leaves (private-use only) are suppressed
//! like the Flutter `Icon` surfaces, and inner unkeyed scroll previews
//! mirror Flutter's `Scrollbar`-wrapped viewport alignment (see
//! `collect_nodes`).
//!
//! The `tooltip` kind is reserved for actual tooltip surface entities
//! (`Md3TooltipSurface`) and only emitted while the tooltip is
//! painted. An owner button carrying tooltip state keeps its own
//! (button) kind, as on the Flutter side where `Tooltip` is a trigger
//! wrapper around the child.
//!
//! `visible` mirrors the Flutter emitter exactly: a node is visible
//! only when it has a rect intersecting the driver viewport and no
//! hidden ancestor (off-viewport catalog sections are emitted but
//! invisible, and the differ drops invisible subtrees on both sides).
//!
//! `parent` is always the index of the nearest snapshot-node ancestor
//! (skipping non-snapshot entities), or `null` at the top.
//!
//! On the gallery-root chain only the path to the `PreviewFrame` (plus
//! overlay roots outside it) is traversed: the header/control-bar
//! chrome is gallery furniture, not parity surface, and the Flutter
//! collector scopes identically.
//!
//! Kinds come from an explicit ordered component table ([`kind_for`]):
//! the first matching marker/state component wins and the name is the
//! component name with its `Md3`/`Cupertino` prefix and `State`/`Marker`
//! suffix stripped, kebab-cased (`Md3TextFieldState` -> `text-field`,
//! `CupertinoTabBarState` -> `tab-bar`). Range sliders report
//! `range-slider`.
//!
//! Without a table hit the `Md3A11yMeta` role's debug format
//! (lower-cased) is the kind, else `node`. An unkeyed standalone text
//! leaf keeps the `node` fallback on purpose (see
//! `tables::resolve_text_leaf_kind`); a keyed standalone text leaf
//! reports `text`, the Flutter kind.
//!
//! Badge state reports `badge` (its builder stamps a `status` a11y
//! role, but Flutter reports `Badge`); keyed gesture surfaces report
//! `gesture-detector`; a standalone Cupertino wheel
//! (`CupertinoWheelKind::Picker`) reports `cupertino-picker` while
//! date/timer wheel columns stay internal; the Md3 tab strip reports
//! `tabbar`; snackbar preview bars and banner surfaces report
//! `snackbar`/`material-banner` from their state components.
//!
//! Chips report their Flutter widget type from `Md3ChipState.kind`
//! (`actionchip`/`filterchip`/`choicechip`/`inputchip`/`chip`, see
//! `tables::chip_kind_for`) instead of the shared button marker.
//! Toggle-tile rows report `switchlisttile`/`checkboxlisttile`/
//! `radiolisttile` (role-only row with the control state below it,
//! `tables::list_tile_kind_for`) and their embedded control emits no
//! node, mirroring Flutter's round-2 tile plumbing suppression.
//!
//! Bottom sheets report `bottomsheet` from `Md3SheetState.kind`;
//! side-sheet surfaces emit no node (the Flutter emitter omits the
//! `Drawer` surface from its allowlist), so their children surface
//! directly (see the suppression flag in `collect_nodes`). Menu items
//! report `menuitembutton` and enabled list items `listtile` (disabled
//! rows keep `listitem`).
//!
//! A keyed sized-box wrapper whose sole picker-shaped child carries
//! the Cupertino date/timer state reports that child's
//! `date-picker`/`timer-picker` kind (the differ folds both onto
//! `picker`, like Flutter's `CupertinoDatePicker`/`CupertinoTimerPicker`)
//! and the state child still emits beneath it.
//!
//! An unkeyed inner scroll viewport with a scrollbar track emits the
//! track node ahead of the viewport (mirroring Flutter's
//! `Scrollbar`/`CupertinoScrollbar` wrapper around the scrollable) and
//! its row texts parent-align under the track, regardless of where the
//! track sits among the viewport's children.
//!
//! Phase callbacks reuse the recorded callback log, grouped by the
//! phase's `expect` contract: only events whose canonical name (see
//! [`canonical_callback_name`], a port of the Flutter driver's
//! `_normalise_expectation_callback`) matches a declared expect
//! callback name are kept.
//!
//! Phases without expects (or without callback entries) snapshot to an
//! empty list, exactly like the Flutter side, whose callbacks derive
//! solely from passed expect entries. The screenshot-drained end of a
//! phase is the collection instant (the ops-empty points in
//! `replay.rs`), matching the frame capture.
//!
//! Callback keys that resolve only to the gallery-root key
//! (`md3-gallery-root`, gallery furniture every unkeyed entity
//! resolves to) emit `null` instead: the root is not a widget
//! identity, and the differ treats a null callback key as a wildcard
//! against the Flutter side's expectation-derived keys.
//!
//! Radio `value` is the selected bool from the toggled a11y meta
//! (Flutter `Radio` reports `groupValue == value`); keyed containers
//! inside a radio-group subtree carry the group's selected index,
//! mirroring the Flutter emitter's keyed-stage branch.
//!
//! Radio-kind `text`/a11y label are the entity's own `Text` only:
//! Flutter reports `Radio` text as `null` (its label is a sibling
//! `Text` widget), while Bevy paints the label as a child of the radio
//! entity.
//!
//! Text-field/search descendant joins prune the editable value text
//! (the `*ValueText`/`Md3SearchQueryText` markers, Flutter's
//! `EditableText` pruning) so entered text never joins label, hint,
//! prefix/suffix or helper fragments; the entered text rides in
//! `value` on both sides.
//!
//! Segmented-button `value` is the sorted selected-index list from
//! the `SegmentedButton` component (the Flutter `SegmentedButton`
//! selected set).
//!
//! Switch/checkbox *list-tile rows* carry no state component of their
//! own (the checked state lives on the inner switch/checkbox, whose
//! node emits `value` from its state); the row node therefore falls
//! back to the toggled a11y meta its builder stamps on the row, which
//! is the same bool the Flutter `SwitchListTile`/`CheckboxListTile`
//! widget reports.
//!
//! `opacity` is always `null`: Bevy state layers, disabled alphas and
//! animated fades live in several unrelated components, so there is no
//! cheap uniform source; the Flutter side reports the same `null`.
//!
//! A11y fields mirror the widget-side sync precedence (Md3 meta OR
//! interaction state, foundation `SemanticsProperties`, the synced
//! `AccessibilityNode`, and the kind's own state component; see
//! `build_node`).
//!
//! `disabled` is monotonic across those sources.
//!
//! `selected` consults interaction/`AccessibilityNode` only off the
//! toggle-mirror kinds (checkbox/switch/radio keep `selected=false`
//! while their interaction mirrors `checked`, which rides in
//! `toggled`).
//!
//! Labels resolve MergeSemantics-style for leaf and claiming-composite
//! kinds (own label first, descendant fragments after; an own label
//! matching no fragment is an accessible-name override and wins
//! alone).
//!
//! Standalone text leaves under a merge carrier (`MergeSemanticsNode`,
//! Cupertino list-tile root) carry the carrier's merged label, like
//! Flutter's merged-semantics resolution.
//!
//! Empty `generic` passthrough wrappers around buttons
//! (split-button/button-group/FAB-menu roots) are suppressed like
//! Flutter's pure merge wrappers around a leaf.
//!
//! Text/label derivation contract (div6-l1; mirrored in the Flutter
//! emitter header `parity_snapshot.dart` — change both together):
//! `text` is the painted descendant-`Text` join in DFS order
//! (normalized; icon-glyph-only fragments dropped; hidden,
//! `Display::None`, tooltip-surface, editable-value and clear-button
//! subtrees pruned — placeholder hints exempt, they stay in
//! Flutter's element tree).
//!
//! Repeated texts from distinct siblings are real content and never
//! deduplicated.
//!
//! Labels (see [`collect_label_fragments`]) join descendant fragments
//! in DFS order: a labelled descendant's label takes the position of
//! its matching painted text, distinct sibling texts (subtitle,
//! leading) follow in order, and an override matching no painted text
//! wins at the descendant's position.
//!
//! Icon-only buttons (a `button` kind whose subtree has no visible
//! text — the snackbar close button) own their semantics and never
//! merge into a carrier; text buttons merge their label like any
//! labelled descendant.
//!
//! Kind-specific derivations: `dropdown` text/label is the supporting
//! line plus every entry label once (state-derived, open or closed;
//! the selection rides only in `value`); `expansion-tile` text/label
//! is the header leading/title/subtitle plus body rows only while
//! expanded (the `Display::None` collapsed body is pruned like
//! Flutter's unbuilt body); radio and text-field/search labels follow
//! the node's own text (see `build_node`).

use std::collections::{HashMap, HashSet};

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::ui::{ComputedNode, CornerRadius, Display, Node, UiGlobalTransform, Val};
use serde_json::{Value, json};

use bevy::a11y::AccessibilityNode;
use bevy_ui_foundation::{
    DismissibleState, GestureDetectorMarker, MergeSemanticsNode, PageSnap,
    ScrollViewScrollbarTrack, ScrollViewState, SemanticsProperties,
};

use bevy_ui_material::components::actions::{Md3ButtonMarker, SegmentedButton};
use bevy_ui_material::components::communication::{
    Md3BadgeState, Md3BannerState, Md3CircleAvatarState, Md3SnackbarTransition, Md3TooltipState,
    Md3TooltipSurface,
};
use bevy_ui_material::components::containment::{
    Md3CarouselState, Md3DataTableState, Md3DialogState, Md3ExpansionTileState, Md3ModalScrim,
    Md3SheetDragHandle, Md3SheetState, Md3StepperState,
};
use bevy_ui_material::components::navigation::{
    Md3NavigationBarMarker, Md3NavigationDrawerMarker, Md3NavigationRailMarker, Md3NavigationState,
    Md3TabsState, Md3ToolbarMarker,
};
use bevy_ui_material::components::selection::{
    Md3CheckboxState, Md3ChipState, Md3DatePickerState, Md3DropdownMenuState, Md3MenuState,
    Md3RadioButtonState, Md3RadioGroupState, Md3SliderState, Md3SwitchState, Md3TimePickerState,
};
use bevy_ui_material::components::text_inputs::{
    Md3SearchClearButton, Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchState,
    Md3TextFieldClearButton, Md3TextFieldPlaceholderText, Md3TextFieldState, Md3TextFieldValueText,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yToggled};
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_cupertino::components::actions::CupertinoButtonState;
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheetState, CupertinoAlertDialogState, CupertinoExpansionTileState,
    CupertinoListTileChevron, CupertinoListTileRoot, CupertinoSheetState,
};
use bevy_ui_cupertino::components::feedback::{
    CupertinoActivityIndicatorState, CupertinoRefreshControlState, CupertinoScrollbarThumb,
    CupertinoScrollbarTrack,
};
use bevy_ui_cupertino::components::navigation::CupertinoTabBarState;
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePickerState, CupertinoTimerPickerState, CupertinoWheelTarget,
};
use bevy_ui_cupertino::components::selection::{
    CupertinoCheckboxState, CupertinoRadioState, CupertinoSegmentedControlState,
    CupertinoSliderState, CupertinoSlidingSegmentedControlState, CupertinoSwitchState,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextFieldClearButton, CupertinoTextFieldPlaceholderText, CupertinoTextFieldState,
    CupertinoTextFieldValueText,
};

use material_design_3_examples::gallery::{ParityKey, PreviewFrame};

use crate::replay::{CallbackLog, ReplayState};
use crate::scenario::{DRIVER_HEIGHT, DRIVER_WIDTH, ScenarioPlan};

/// Bounds for the descendant-text join: at most this deep, at most this
/// many fragments, at most this many chars after normalization. The
/// fragment cap mirrors the Flutter emitter's `_kMaxTextPieces = 48`
/// (`tools/md3_gallery_flutter/test/parity_snapshot.dart:396`): in
/// Flutter a fresh `pieces` list is built per node (`_textOf`, :1282)
/// and the walk stops once it holds 48 pieces (:1342, :1366), so the
/// cap applies per join — exactly like the per-node `fragments` vecs
/// in [`node_text`] and [`collect_label_fragments`] here, which share
/// this constant.
const MAX_TEXT_DEPTH: usize = 6;
const MAX_TEXT_FRAGMENTS: usize = 48;
const MAX_TEXT_CHARS: usize = 240;
/// Ancestor walks (visibility, callback key resolution) stop here.
const MAX_ANCESTORS: usize = 64;
/// The gallery root's `ParityKey` (gallery furniture, not a widget):
/// callback keys resolving only to the root emit `null` instead.
const GALLERY_ROOT_KEY: &str = "md3-gallery-root";

/// A phase-end snapshot request staged by `replay.rs` where the phase
/// record is pushed. `skipped` phases (unresolved targets) still get a
/// phase entry, with `nodes: []`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PhaseSnapshotRequest {
    pub(crate) phase_index: usize,
    pub(crate) skipped: bool,
}

/// Per-scenario accumulator of collected phase snapshots, written to
/// `snapshot.json` by [`write_snapshot_file`] at scenario finish.
#[derive(Resource, Debug, Default)]
pub(crate) struct SnapshotCollector {
    pub(crate) phases: Vec<Value>,
}

impl SnapshotCollector {
    /// Drops the collected phases so the next scenario starts empty.
    pub(crate) fn clear(&mut self) {
        self.phases.clear();
    }
}

// -----------------------------------------------------------------------
// Pure helpers (unit-tested below)
// -----------------------------------------------------------------------

/// Rounds to `places` decimal places; non-finite inputs become `0.0`
/// and negative zero is canonicalized so `-0.0` never reaches JSON.
pub(crate) fn round_dp(value: f32, places: u32) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    // Round in the f64 domain so the result serializes short (a
    // quarter via f32 would surface as `0.2500000298…` in JSON).
    let factor = 10f64.powf(f64::from(places));
    let rounded = (f64::from(value) * factor).round() / factor;
    if rounded == 0.0 {
        0.0
    } else {
        f64::from(rounded)
    }
}

/// Rounds a float to two decimal places for JSON output.
pub(crate) fn round2(value: f32) -> f64 {
    round_dp(value, 2)
}

/// Rounds a float to four decimal places for JSON output.
pub(crate) fn round4(value: f32) -> f64 {
    round_dp(value, 4)
}

/// Trims and collapses whitespace runs to single spaces; empty input
/// becomes `None` (the schema's "no text" representation).
pub(crate) fn normalize_text(text: &str) -> Option<String> {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

/// Normalizes an optional text fragment, treating an empty result as
/// absent.
fn normalize_opt(text: Option<&str>) -> Option<String> {
    text.and_then(normalize_text)
}

/// Keeps the first `max` characters of `text`.
fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// `#RRGGBBAA` uppercase sRGB hex via `Color::to_srgba`; each channel
/// is clamped to `0.0..=1.0` and scaled by 255 with rounding.
pub(crate) fn color_hex(color: Color) -> String {
    let srgba = color.to_srgba();
    let channel = |value: f32| -> u32 {
        if value.is_finite() {
            (value.clamp(0.0, 1.0) * 255.0).round() as u32
        } else {
            0
        }
    };
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        channel(srgba.red),
        channel(srgba.green),
        channel(srgba.blue),
        channel(srgba.alpha),
    )
}

/// Maps the tri-state a11y toggle onto the schema's `bool|null`:
/// `Mixed` has no bool representation and becomes `null`.
pub(crate) const fn toggled_bool(toggled: Option<Md3A11yToggled>) -> Option<bool> {
    match toggled {
        Some(Md3A11yToggled::True) => Some(true),
        Some(Md3A11yToggled::False) => Some(false),
        // `Mixed`, future variants and `None` have no bool form.
        _ => None,
    }
}

/// Corner radii `[top_left, top_right, bottom_right, bottom_left]` in
/// logical pixels: a single number when all four corners agree,
/// `null` when every corner is zero (no rounding).
pub(crate) fn radius_value(corners: [f32; 4]) -> Value {
    if corners.iter().all(|corner| corner.abs() < f32::EPSILON) {
        return Value::Null;
    }
    let first = corners[0];
    if corners.iter().all(|corner| (corner - first).abs() < 0.005) {
        json!(round2(first))
    } else {
        json!(corners.map(round2))
    }
}

/// Deep-copies a JSON value payload rounding every float to 4 dp.
/// Integer payloads keep their integer form (radio `onChanged` is the
/// group index `1`, not `1.0`); only floats round.
pub(crate) fn round_json_value(value: &Value) -> Value {
    match value {
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                json!(int)
            } else if let Some(uint) = number.as_u64() {
                json!(uint)
            } else {
                number
                    .as_f64()
                    .map_or(Value::Null, |float| json!(round_dp(float as f32, 4)))
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(round_json_value).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| (key.clone(), round_json_value(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}

mod build_node;
mod callbacks;
mod claiming;
mod collect_nodes;
mod tables;
mod visibility;

use build_node::build_node;
pub(crate) use callbacks::canonical_callback_name;
use claiming::{
    callback_key_for_snapshot, claims_subtree, is_leaf_kind, is_suppressed_under_claim,
    resolve_tooltip_shown,
};
#[cfg(test)]
use claiming::{is_semantics_only_kind, tooltip_state_shown};
use collect_nodes::collect_nodes;
pub(crate) use tables::{
    LabelCover, collect_label_fragments, dropdown_container_text, has_button_descendant,
    has_no_semantic_content, is_claiming_composite_kind, is_icon_glyph_only_text,
    is_pruned_descendant, is_toggle_mirror_kind, kind_for, merge_carrier_label,
    merge_label_fragments, resolve_text_leaf_kind, semantic_label_of, sole_picker_child_kind,
    state_disabled, toggled_from_debug_name, value_for,
};
use visibility::{effectively_visible, subtree_picking_hovered};

// -----------------------------------------------------------------------
// ECS queries
// -----------------------------------------------------------------------

/// Every query the collector needs, grouped into one `SystemParam` so
/// the collector system itself stays small.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct SnapshotQueries<'w, 's> {
    all: Query<'w, 's, Entity>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    previews: Query<'w, 's, Entity, With<PreviewFrame>>,
    keys: Query<'w, 's, &'static ParityKey>,
    a11y: Query<'w, 's, &'static Md3A11yMeta>,
    // Foundation semantics surface (WP-11): explicit annotations and
    // the AccessKit nodes the sync systems (Md3 meta, foundation
    // properties, Cupertino widget stamps) write. Read snapshot-side
    // with the sync systems' own precedence (see `build_node`).
    semantics_props: Query<'w, 's, &'static SemanticsProperties>,
    access_nodes: Query<'w, 's, &'static AccessibilityNode>,
    merge_roots: Query<'w, 's, (), With<MergeSemanticsNode>>,
    modal_scrims: Query<'w, 's, (), With<Md3ModalScrim>>,
    cupertino_list_tiles: Query<'w, 's, (), With<CupertinoListTileRoot>>,
    cupertino_tile_chevrons: Query<'w, 's, (), With<CupertinoListTileChevron>>,
    interactions: Query<'w, 's, &'static Md3InteractionState>,
    picking: Query<'w, 's, &'static PickingInteraction>,
    texts: Query<'w, 's, &'static Text>,
    nodes: Query<
        'w,
        's,
        (
            &'static Node,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
    >,
    visibility: Query<'w, 's, &'static Visibility>,
    backgrounds: Query<'w, 's, &'static BackgroundColor>,
    foregrounds: Query<'w, 's, &'static TextColor>,
    // Value-bearing state components (mirrors the SemanticTracker
    // families in trackers.rs plus the toggle/slider families).
    switches: Query<'w, 's, &'static Md3SwitchState>,
    checkboxes: Query<'w, 's, &'static Md3CheckboxState>,
    radios: Query<'w, 's, &'static Md3RadioButtonState>,
    radio_groups: Query<'w, 's, &'static Md3RadioGroupState>,
    sliders: Query<'w, 's, &'static Md3SliderState>,
    text_fields: Query<'w, 's, &'static Md3TextFieldState>,
    searches: Query<'w, 's, &'static Md3SearchState>,
    dropdowns: Query<'w, 's, &'static Md3DropdownMenuState>,
    carousels: Query<'w, 's, &'static Md3CarouselState>,
    data_tables: Query<'w, 's, &'static Md3DataTableState>,
    navigations: Query<'w, 's, &'static Md3NavigationState>,
    tabs: Query<'w, 's, &'static Md3TabsState>,
    cupertino_switches: Query<'w, 's, &'static CupertinoSwitchState>,
    cupertino_checkboxes: Query<'w, 's, &'static CupertinoCheckboxState>,
    cupertino_radios: Query<'w, 's, &'static CupertinoRadioState>,
    cupertino_sliders: Query<'w, 's, &'static CupertinoSliderState>,
    cupertino_text_fields: Query<'w, 's, &'static CupertinoTextFieldState>,
    cupertino_tab_bars: Query<'w, 's, &'static CupertinoTabBarState>,
    cupertino_segmented: Query<'w, 's, &'static CupertinoSegmentedControlState>,
    cupertino_sliding: Query<'w, 's, &'static CupertinoSlidingSegmentedControlState>,
    scroll_views: Query<'w, 's, (&'static ScrollViewState, &'static ScrollPosition)>,
    // Page-mode configuration (the foundation `page_view` builder):
    // an enabled snap on a scroll view reports the `pageview` kind.
    page_snaps: Query<'w, 's, &'static PageSnap>,
    // Kind markers (presence only).
    buttons: Query<'w, 's, (), With<Md3ButtonMarker>>,
    segmented_buttons: Query<'w, 's, &'static SegmentedButton>,
    chips: Query<'w, 's, &'static Md3ChipState>,
    nav_drawers: Query<'w, 's, (), With<Md3NavigationDrawerMarker>>,
    nav_rails: Query<'w, 's, (), With<Md3NavigationRailMarker>>,
    nav_bars: Query<'w, 's, (), With<Md3NavigationBarMarker>>,
    toolbars: Query<'w, 's, (), With<Md3ToolbarMarker>>,
    dialogs: Query<'w, 's, (), With<Md3DialogState>>,
    sheets: Query<'w, 's, &'static Md3SheetState>,
    sheet_drag_handles: Query<'w, 's, (), With<Md3SheetDragHandle>>,
    steppers: Query<'w, 's, &'static Md3StepperState>,
    expansion_tiles: Query<'w, 's, (), With<Md3ExpansionTileState>>,
    tooltip_surfaces: Query<'w, 's, (), With<Md3TooltipSurface>>,
    tooltip_states: Query<'w, 's, &'static Md3TooltipState>,
    menus: Query<'w, 's, &'static Md3MenuState>,
    date_pickers: Query<'w, 's, &'static Md3DatePickerState>,
    time_pickers: Query<'w, 's, (), With<Md3TimePickerState>>,
    cupertino_buttons: Query<'w, 's, (), With<CupertinoButtonState>>,
    cupertino_dialogs: Query<'w, 's, (), With<CupertinoAlertDialogState>>,
    cupertino_action_sheets: Query<'w, 's, (), With<CupertinoActionSheetState>>,
    cupertino_sheets: Query<'w, 's, (), With<CupertinoSheetState>>,
    cupertino_expansions: Query<'w, 's, (), With<CupertinoExpansionTileState>>,
    cupertino_activities: Query<'w, 's, (), With<CupertinoActivityIndicatorState>>,
    cupertino_refresh: Query<'w, 's, (), With<CupertinoRefreshControlState>>,
    cupertino_date_pickers: Query<'w, 's, (), With<CupertinoDatePickerState>>,
    cupertino_timer_pickers: Query<'w, 's, (), With<CupertinoTimerPickerState>>,
    md3_scrollbars: Query<'w, 's, (), With<ScrollViewScrollbarTrack>>,
    cupertino_scrollbar_tracks: Query<'w, 's, (), With<CupertinoScrollbarTrack>>,
    cupertino_scrollbar_thumbs: Query<'w, 's, (), With<CupertinoScrollbarThumb>>,
    badges: Query<'w, 's, &'static Md3BadgeState>,
    banners: Query<'w, 's, (), With<Md3BannerState>>,
    snackbars: Query<'w, 's, (), With<Md3SnackbarTransition>>,
    circle_avatars: Query<'w, 's, (), With<Md3CircleAvatarState>>,
    gesture_detectors: Query<'w, 's, (), With<GestureDetectorMarker>>,
    dismissibles: Query<'w, 's, &'static DismissibleState>,
    cupertino_wheel_targets: Query<'w, 's, &'static CupertinoWheelTarget>,
    // Editable value texts (pruned from descendant joins, see
    // `is_editable_value_text`).
    md3_value_texts: Query<'w, 's, (), With<Md3TextFieldValueText>>,
    md3_search_query_texts: Query<'w, 's, (), With<Md3SearchQueryText>>,
    cupertino_value_texts: Query<'w, 's, (), With<CupertinoTextFieldValueText>>,
    // Clear-button glyph texts: Flutter prunes the clear action leaf
    // from descendant joins, so its glyph never joins a field text.
    md3_clear_buttons: Query<'w, 's, (), With<Md3TextFieldClearButton>>,
    md3_search_clear_buttons: Query<'w, 's, (), With<Md3SearchClearButton>>,
    cupertino_clear_buttons: Query<'w, 's, (), With<CupertinoTextFieldClearButton>>,
    // Placeholder/hint texts: exempt from the hidden-subtree prune
    // in descendant text joins (see `is_placeholder_text`).
    md3_placeholders: Query<'w, 's, (), With<Md3TextFieldPlaceholderText>>,
    md3_search_placeholders: Query<'w, 's, (), With<Md3SearchPlaceholderText>>,
    cupertino_placeholders: Query<'w, 's, (), With<CupertinoTextFieldPlaceholderText>>,
}

/// The entity's parent, when it has one.
fn parent_of(entity: Entity, queries: &SnapshotQueries) -> Option<Entity> {
    queries.parents.get(entity).ok().map(ChildOf::parent)
}

/// Whether an entity is a text field/search editable value text
/// (Md3 text field, Md3 search query, Cupertino text/search field).
/// The Flutter collector prunes `EditableText` subtrees from every
/// descendant join (the entered text rides in `value` instead), so
/// these entities never contribute a fragment — for the field node
/// itself or any ancestor container.
fn is_editable_value_text(entity: Entity, queries: &SnapshotQueries) -> bool {
    queries.md3_value_texts.contains(entity)
        || queries.md3_search_query_texts.contains(entity)
        || queries.cupertino_value_texts.contains(entity)
}

/// Text fragments pruned from every descendant join: editable value
/// texts (above) and clear-button glyphs, which the Flutter collector
/// likewise never joins (the clear action is a pruned leaf there).
fn is_pruned_text_fragment(entity: Entity, queries: &SnapshotQueries) -> bool {
    is_editable_value_text(entity, queries)
        || queries.md3_clear_buttons.contains(entity)
        || queries.md3_search_clear_buttons.contains(entity)
        || queries.cupertino_clear_buttons.contains(entity)
}

/// Whether an entity is a text-field/search placeholder (hint)
/// text. Placeholders stay in Flutter's element tree (the
/// Cupertino sync only toggles their paint via `Display::None`
/// once the field has text), and the Flutter collector's
/// element-tree join includes the hint fragment regardless — so
/// descendant text joins exempt them from the hidden-subtree
/// prune (the entered value text remains pruned above).
fn is_placeholder_text(entity: Entity, queries: &SnapshotQueries) -> bool {
    queries.md3_placeholders.contains(entity)
        || queries.md3_search_placeholders.contains(entity)
        || queries.cupertino_placeholders.contains(entity)
}

/// The entity's own `Text` component, normalized. Editable value
/// texts report nothing here (see [`is_editable_value_text`]).
fn own_text(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    if is_pruned_text_fragment(entity, queries) {
        return None;
    }
    queries
        .texts
        .get(entity)
        .ok()
        .and_then(|text| normalize_text(&text.0))
}

/// Own `Text` first; otherwise the first descendant texts (bounded
/// depth/count) joined with a space, normalized and truncated.
fn node_text(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    if let Some(normalized) = own_text(entity, queries) {
        return Some(normalized);
    }
    let mut fragments: Vec<String> = Vec::new();
    collect_descendant_texts(entity, queries, 0, &mut fragments);
    if fragments.is_empty() {
        None
    } else {
        normalize_text(&fragments.join(" ")).map(|text| truncate_chars(&text, MAX_TEXT_CHARS))
    }
}

/// Collects normalized descendant `Text` fragments in DFS order, bounded
/// by [`MAX_TEXT_DEPTH`] and [`MAX_TEXT_FRAGMENTS`] and skipping pruned
/// subtrees.
fn collect_descendant_texts(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
    fragments: &mut Vec<String>,
) {
    if depth > MAX_TEXT_DEPTH || fragments.len() >= MAX_TEXT_FRAGMENTS {
        return;
    }
    let Ok(children) = queries.children.get(entity) else {
        return;
    };
    for child in children.iter() {
        if fragments.len() >= MAX_TEXT_FRAGMENTS {
            return;
        }
        // Placeholder/hint texts are exempt from the hidden prune
        // below (see `is_placeholder_text`): they stay in the join
        // even when their paint is toggled off, while the entered
        // value text is pruned.
        if is_placeholder_text(child, queries) {
            if let Ok(text) = queries.texts.get(child)
                && let Some(normalized) = normalize_text(&text.0)
                && !is_icon_glyph_only_text(&normalized)
            {
                fragments.push(normalized);
            }
            continue;
        }
        // Prune editable value texts (Flutter's `EditableText`): the
        // entered text is reported in the field's `value`, not here.
        // Clear-button glyphs, tooltip surfaces, and hidden /
        // `Display::None` subtrees are pruned with them (see
        // `is_pruned_descendant`): only painted text joins, so a
        // collapsed expansion body or a closed surface contributes
        // nothing, exactly like Flutter's unbuilt subtrees.
        if is_pruned_descendant(child, queries) {
            continue;
        }
        if let Ok(text) = queries.texts.get(child)
            && let Some(normalized) = normalize_text(&text.0)
        {
            // Icon-glyph-only texts are pictograms (the expansion
            // chevron, dropdown caret, snackbar close glyph), not
            // text content — Flutter's `Icon` surfaces likewise
            // contribute none.
            if !is_icon_glyph_only_text(&normalized) {
                fragments.push(normalized);
            }
            continue;
        }
        collect_descendant_texts(child, queries, depth + 1, fragments);
    }
}

/// Resolves the `ParityKey` of an entity or its nearest keyed ancestor.
fn resolve_key(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    let mut current = Some(entity);
    for _ in 0..16 {
        let Some(node) = current else { break };
        if let Ok(key) = queries.keys.get(node) {
            return Some(key.0.to_owned());
        }
        current = parent_of(node, queries);
    }
    None
}

/// Unrounded `[x, y, w, h]` bounds, when the entity is laid out.
fn node_bounds(entity: Entity, queries: &SnapshotQueries) -> Option<[f32; 4]> {
    let (_node, transform, computed) = queries.nodes.get(entity).ok()?;
    let scale = computed.inverse_scale_factor;
    let center = transform.translation * scale;
    let size = computed.size() * scale;
    Some([
        center.x - size.x * 0.5,
        center.y - size.y * 0.5,
        size.x,
        size.y,
    ])
}

/// The `[x, y, w, h]` bounds as a rounded JSON rect object.
fn rect_json(bounds: [f32; 4]) -> Value {
    json!({
        "x": round2(bounds[0]),
        "y": round2(bounds[1]),
        "w": round2(bounds[2]),
        "h": round2(bounds[3]),
    })
}

/// Whether `[x, y, w, h]` intersects the driver viewport with
/// positive area. Mirrors the Flutter emitter's `visible` rule
/// (`rect != null && intersectsViewport && !invisibleAncestor`): a
/// laid-out catalog section below the fold is *emitted* but not
/// visible, exactly like the Flutter node it must align with.
fn rect_intersects_viewport(bounds: [f32; 4]) -> bool {
    let [x, y, w, h] = bounds;
    w > 0.0 && h > 0.0 && x < DRIVER_WIDTH && y < DRIVER_HEIGHT && x + w > 0.0 && y + h > 0.0
}

/// The corner radius in pixels when either axis is authored as `Val::Px`.
const fn corner_px(corner: CornerRadius) -> Option<f32> {
    match (corner.x, corner.y) {
        (Val::Px(value), _) | (_, Val::Px(value)) => Some(value),
        _ => None,
    }
}

/// The node's corner radii as a JSON value: the layout-resolved radii
/// when rounded, else the authored `Val::Px` corners, else `null`.
fn node_radius(entity: Entity, queries: &SnapshotQueries) -> Value {
    let Ok((node, _transform, computed)) = queries.nodes.get(entity) else {
        return Value::Null;
    };
    let scale = computed.inverse_scale_factor;
    let resolved = computed.border_radius;
    // Prefer the layout-resolved radii (handles Percent/MAX corners);
    // fall back to the component's own Px corners when the resolved
    // values are all zero but the authored radius is not.
    let resolved_corners = [
        resolved.top_left.x * scale,
        resolved.top_right.x * scale,
        resolved.bottom_right.x * scale,
        resolved.bottom_left.x * scale,
    ];
    if radius_value(resolved_corners) != Value::Null {
        return radius_value(resolved_corners);
    }
    let authored: Option<[f32; 4]> = match (
        corner_px(node.border_radius.top_left),
        corner_px(node.border_radius.top_right),
        corner_px(node.border_radius.bottom_right),
        corner_px(node.border_radius.bottom_left),
    ) {
        (Some(tl), Some(tr), Some(br), Some(bl)) => Some([tl, tr, br, bl]),
        _ => None,
    };
    authored.map_or(Value::Null, radius_value)
}

/// Whether a phase callback survives the first-entry dedup: the
/// Flutter snapshot carries one entry per callback expectation, so
/// intermediate fires of the same `(event, key)` in one phase (per-
/// keystroke `onChanged`, per-step slider updates) collapse to the
/// first entry. Distinct keys/widgets keep their entries.
fn keep_first_callback(
    seen: &mut HashSet<(String, Option<String>)>,
    name: &str,
    key: Option<&String>,
) -> bool {
    let canonical = canonical_callback_name(name).map_or_else(|| name.to_owned(), str::to_owned);
    seen.insert((canonical, key.cloned()))
}

/// Phase callbacks grouped from the recorded log, filtered by the
/// phase's expect contract (see the module docs). A phase that declares
/// expects but no callback names snapshots to an empty list, mirroring
/// the Flutter driver's expectation-derived callback log.
fn phase_callbacks(
    log: &CallbackLog,
    phase_id: &str,
    expect_callbacks: &[String],
    has_expects: bool,
    queries: &SnapshotQueries,
) -> Vec<Value> {
    // No expect entries at all: the Flutter side derives callbacks
    // solely from expect entries, so this phase snapshots empty.
    // (`expect_callbacks` is empty exactly then; the early return
    // just makes the contract explicit.)
    if !has_expects {
        return Vec::new();
    }
    let expected: HashSet<&'static str> = expect_callbacks
        .iter()
        .filter_map(|name| canonical_callback_name(name))
        .collect();
    // A tooltip press-dismiss synthesized by the semantic tracker must
    // not double a dismissal a specific observer already recorded for
    // the same phase (bottom-sheet `Md3Dismissed`, dismissible,
    // tap-cancel): the observer entry is the widget's own callback.
    let has_observer_dismissal = log.events.iter().any(|event| {
        event.get("phase").and_then(Value::as_str) == Some(phase_id)
            && event
                .get("event")
                .and_then(Value::as_str)
                .is_some_and(|name| canonical_callback_name(name) == Some("onDismissed"))
            && !event
                .get("bevy_event")
                .and_then(Value::as_str)
                .is_some_and(|source| source.starts_with("Md3TooltipState"))
    });
    let mut callbacks = Vec::new();
    let mut seen: HashSet<(String, Option<String>)> = HashSet::new();
    for event in &log.events {
        if event.get("phase").and_then(Value::as_str) != Some(phase_id) {
            continue;
        }
        let name = event
            .get("event")
            .or_else(|| event.get("callback"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        // The Flutter snapshot derives callbacks only from expect
        // entries, so phases without expects snapshot to an empty
        // list here too (the previous keep-everything branch leaked
        // incidental hover/tooltip records into those phases).
        if !canonical_callback_name(name).is_some_and(|c| expected.contains(c)) {
            continue;
        }
        if has_observer_dismissal
            && canonical_callback_name(name) == Some("onDismissed")
            && event
                .get("bevy_event")
                .and_then(Value::as_str)
                .is_some_and(|source| source.starts_with("Md3TooltipState"))
        {
            continue;
        }
        // Keys resolving only to the gallery root are fallback
        // identities, not widget identities: emit null (wildcard).
        let key = callback_key_for_snapshot(
            event
                .get("key")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    event
                        .get("entity_bits")
                        .and_then(Value::as_u64)
                        .and_then(|bits| resolve_key(Entity::from_bits(bits), queries))
                }),
        );
        if !keep_first_callback(&mut seen, name, key.as_ref()) {
            continue;
        }
        let widget = event
            .get("widget")
            .and_then(Value::as_str)
            .and_then(normalize_text);
        callbacks.push(json!({
            "event": name,
            "widget": widget,
            "key": key,
            "value": round_json_value(event.get("value").unwrap_or(&Value::Null)),
        }));
    }
    callbacks
}

// -----------------------------------------------------------------------
// Collection system + document writer
// -----------------------------------------------------------------------

/// Runs after `drive_replay` and the trackers in `Update` (registered
/// in `main.rs`), so a request staged at the ops-empty phase end is
/// collected later in the same frame, once tracker/observers of that
/// frame have landed — the latest settled point per phase.
pub(crate) fn collect_phase_snapshot(
    mut state: ResMut<ReplayState>,
    log: Res<CallbackLog>,
    mut collector: ResMut<SnapshotCollector>,
    queries: SnapshotQueries,
) {
    let Some(request) = state.pending_snapshot.take() else {
        return;
    };
    let Some(scenario) = state.current().cloned() else {
        return;
    };
    let Some(phase) = scenario.phases.get(request.phase_index).cloned() else {
        return;
    };
    let nodes = if request.skipped {
        Vec::new()
    } else {
        collect_nodes(&queries)
    };
    let callbacks = phase_callbacks(
        &log,
        &phase.id,
        &phase.expect_callbacks,
        phase.has_expects,
        &queries,
    );
    collector.phases.push(json!({
        "phase": phase.id,
        "action": format!("{:?}", phase.action).to_lowercase(),
        "nodes": nodes,
        "callbacks": callbacks,
    }));
}

/// Builds the `parity.snapshot/v1` document and writes it next to
/// `bevy_callbacks.json` in the scenario work dir. The collector is
/// drained so the next scenario starts empty.
pub(crate) fn write_snapshot_file(
    state: &ReplayState,
    collector: &mut SnapshotCollector,
    scenario: &ScenarioPlan,
) {
    let document = json!({
        "schema": "parity.snapshot/v1",
        "backend": "bevy",
        "suite": scenario.suite,
        "scenario": scenario.id,
        "section": scenario.section,
        "viewport": {
            "width": DRIVER_WIDTH,
            "height": DRIVER_HEIGHT,
            "device_pixel_ratio": 1,
        },
        "scroll_y": round2(state.applied_scroll_y),
        "phases": collector.phases.clone(),
    });
    let work_dir = state.options.out_dir.join(&scenario.slug);
    let path = work_dir.join("snapshot.json");
    match serde_json::to_string_pretty(&document) {
        Ok(text) => {
            if let Err(error) = std::fs::write(&path, text) {
                eprintln!("cannot write snapshot.json: {error}");
            }
        }
        Err(error) => eprintln!("cannot serialize snapshot.json: {error}"),
    }
    collector.clear();
}

#[cfg(test)]
mod tests {
    use super::callbacks::callback_key;
    use super::tables::sorted_selection;
    use super::{
        callback_key_for_snapshot, canonical_callback_name, claims_subtree, color_hex,
        is_claiming_composite_kind, is_icon_glyph_only_text, is_leaf_kind, is_semantics_only_kind,
        is_suppressed_under_claim, keep_first_callback, normalize_text, radius_value,
        rect_intersects_viewport, round_dp, round_json_value, round2, round4, toggled_bool,
        tooltip_state_shown,
    };
    use bevy::color::{Color, Srgba};
    use bevy_ui_material::core::a11y::Md3A11yToggled;
    use serde_json::{Value, json};

    #[test]
    fn rounding_is_2dp_4dp_and_canonicalizes_negative_zero() {
        assert_eq!(round2(1.004), 1.0);
        assert_eq!(round2(1.007), 1.01);
        assert_eq!(round2(-3.14159), -3.14);
        assert_eq!(round_dp(1280.0, 2), 1280.0);
        assert_eq!(round4(0.123456), 0.1235);
        assert_eq!(round4(41.66666), 41.6667);
        assert_eq!(round2(-0.001), 0.0);
        assert_eq!(round2(0.0), 0.0);
        assert_eq!(round2(f32::NAN), 0.0);
        assert_eq!(round2(f32::INFINITY), 0.0);
    }

    #[test]
    fn text_normalization_trims_collapses_and_rejects_empty() {
        assert_eq!(
            normalize_text("  hello   world \n"),
            Some("hello world".to_owned())
        );
        assert_eq!(normalize_text("\t a  b\tc "), Some("a b c".to_owned()));
        assert_eq!(normalize_text(""), None);
        assert_eq!(normalize_text("   \n\t "), None);
    }

    #[test]
    fn color_hex_is_uppercase_srgb8_with_rounded_alpha() {
        assert_eq!(
            color_hex(Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0))),
            "#FF0000FF"
        );
        assert_eq!(
            color_hex(Color::Srgba(Srgba::new(0.0, 0.0, 0.0, 0.0))),
            "#00000000"
        );
        assert_eq!(
            color_hex(Color::Srgba(Srgba::new(0.5, 0.25, 1.0, 0.5))),
            "#8040FF80"
        );
    }

    #[test]
    fn radius_value_collapses_equal_corners_and_nulls_zero() {
        assert_eq!(radius_value([0.0, 0.0, 0.0, 0.0]), Value::Null);
        assert_eq!(radius_value([8.0, 8.0, 8.0, 8.0]), json!(8.0));
        assert_eq!(radius_value([8.004, 8.0, 8.0, 8.0]), json!(8.0));
        assert_eq!(
            radius_value([8.0, 4.0, 8.0, 0.0]),
            json!([8.0, 4.0, 8.0, 0.0])
        );
    }

    #[test]
    fn toggled_mixed_has_no_bool_representation() {
        assert_eq!(toggled_bool(Some(Md3A11yToggled::True)), Some(true));
        assert_eq!(toggled_bool(Some(Md3A11yToggled::False)), Some(false));
        assert_eq!(toggled_bool(Some(Md3A11yToggled::Mixed)), None);
        assert_eq!(toggled_bool(None), None);
    }

    #[test]
    fn callback_canonicalization_matches_flutter_alias_chain() {
        assert_eq!(
            callback_key("ElevatedButton.onPressed"),
            "elevatedbuttononpressed"
        );
        assert_eq!(canonical_callback_name("onPressed"), Some("onPressed"));
        assert_eq!(
            canonical_callback_name("ElevatedButton.onPressed"),
            Some("onPressed")
        );
        assert_eq!(
            canonical_callback_name("SegmentedButton.onSelectionChanged"),
            Some("onSelected")
        );
        assert_eq!(
            canonical_callback_name("MouseRegion.onEnter"),
            Some("onHover")
        );
        assert_eq!(
            canonical_callback_name("GestureDetector.onTapCancel"),
            Some("onDismissed")
        );
        assert_eq!(
            canonical_callback_name("CarouselView.onIndexChanged"),
            Some("onSelected")
        );
        assert_eq!(
            canonical_callback_name("Scrollable.receivePointerScroll"),
            Some("Scroll-Offset")
        );
        assert_eq!(
            canonical_callback_name("Scroll-Offset"),
            Some("Scroll-Offset")
        );
        assert_eq!(
            canonical_callback_name("CupertinoSwitchChanged"),
            Some("onChanged")
        );
        assert_eq!(canonical_callback_name("state"), None);
        assert_eq!(canonical_callback_name(""), None);
    }

    #[test]
    fn viewport_intersection_mirrors_flutter_visible_rule() {
        // Fully inside, partially overlapping either edge, and the
        // exact-corner cases intersect with positive area.
        assert!(rect_intersects_viewport([0.0, 0.0, 1280.0, 900.0]));
        assert!(rect_intersects_viewport([-10.0, -10.0, 100.0, 50.0]));
        assert!(rect_intersects_viewport([1200.0, 850.0, 200.0, 100.0]));
        // Below/above/right of the fold, flush edges, and zero-area
        // rects never intersect.
        assert!(!rect_intersects_viewport([0.0, 900.0, 100.0, 50.0]));
        assert!(!rect_intersects_viewport([0.0, -50.0, 100.0, 50.0]));
        assert!(!rect_intersects_viewport([1280.0, 0.0, 100.0, 50.0]));
        assert!(!rect_intersects_viewport([10.0, 10.0, 0.0, 50.0]));
        assert!(!rect_intersects_viewport([10.0, 10.0, 50.0, 0.0]));
    }

    #[test]
    fn claiming_kinds_match_flutter_leaf_and_semantics_categories() {
        for kind in [
            "button",
            "switch",
            "checkbox",
            "slider",
            "text-field",
            "search",
            "tab",
            "switchlisttile",
            "checkboxlisttile",
            "radiolisttile",
            "listtile",
            "menuitembutton",
            "actionchip",
            "filterchip",
            "choicechip",
            "inputchip",
            "chip",
        ] {
            assert!(is_leaf_kind(kind), "{kind} should be a leaf kind");
        }
        for kind in ["generic", "heading", "region", "status", "image", "badge"] {
            assert!(
                is_semantics_only_kind(kind),
                "{kind} should be semantics-only"
            );
        }
        // Composites are neither leaf nor semantics-only kinds;
        // their claiming is the separate composite table below.
        for kind in [
            "segmented-button",
            "navigation-bar",
            "tabbar",
            "date-picker",
            "scroll",
            "tooltip",
            "node",
            "dropdown",
            "menu",
        ] {
            assert!(!is_leaf_kind(kind), "{kind} must not be a leaf kind");
            assert!(
                !is_semantics_only_kind(kind),
                "{kind} must not be semantics-only"
            );
        }
    }

    #[test]
    fn only_unkeyed_button_generic_node_descendants_are_suppressed() {
        for kind in ["button", "generic", "node"] {
            assert!(is_suppressed_under_claim(kind, false, true));
            assert!(!is_suppressed_under_claim(kind, true, true));
            assert!(!is_suppressed_under_claim(kind, false, false));
        }
        // Other kinds keep their own qualification under a claim.
        for kind in [
            "switch",
            "checkbox",
            "slider",
            "tab",
            "tooltip",
            "scroll",
            "text",
            "badge",
            "dismissible",
            "gesture-detector",
            "cupertino-picker",
            "tabbar",
        ] {
            assert!(!is_suppressed_under_claim(kind, false, true));
        }
    }

    #[test]
    fn claiming_composite_kinds_mirror_the_flutter_claiming_roots() {
        // Flutter `_isClaimingRoot` composites
        // (parity_snapshot.dart:844-863 over the allowlist at
        // 1736-1768), mapped onto Bevy kinds.
        for kind in [
            "segmented-button",
            "segmented-control",
            "sliding-segmented-control",
            "radio-group",
            "tabbar",
            "tab-bar",
            "navigation",
            "navigation-bar",
            "navigation-rail",
            "navigation-drawer",
            "dropdown",
            "expansion-tile",
            "data-table",
            "stepper",
            "carouselview",
            "date-picker",
            "time-picker",
            "timer-picker",
            "cupertino-picker",
            "sheet",
            "bottomsheet",
            "snackbar",
            "material-banner",
            "dismissible",
            "badge",
        ] {
            assert!(
                is_claiming_composite_kind(kind),
                "{kind} should claim like its Flutter composite"
            );
            // Type-based claiming: keyed or not, emitted or not.
            assert!(claims_subtree(kind, false, true), "{kind} claims keyed");
            assert!(claims_subtree(kind, true, false), "{kind} claims");
        }
        // Explicit Flutter exclusions and non-composites never claim
        // as composites: scroll containers and scrollbar furniture
        // wrap content they do not own, `MenuAnchor` is excluded,
        // generic dialogs are not allowlisted, and the keyed
        // GestureDetector is excluded plumbing.
        for kind in [
            "scroll",
            "scrollbar",
            "menu",
            "dialog",
            "alert-dialog",
            "action-sheet",
            "gesture-detector",
            "tooltip",
            "node",
            "text",
            "button",
        ] {
            assert!(
                !is_claiming_composite_kind(kind),
                "{kind} must not be a claiming composite"
            );
        }
        // Leaves claim type-based too; semantics-only kinds claim
        // only when emitted unkeyed (so a suppressed avatar root
        // does not claim its initials text).
        assert!(claims_subtree("search", false, true));
        assert!(claims_subtree("status", true, false));
        assert!(!claims_subtree("status", true, true));
        assert!(!claims_subtree("image", false, false));
        assert!(!claims_subtree("scroll", true, false));
    }

    #[test]
    fn icon_glyph_only_text_matches_the_flutter_icon_suppression() {
        assert!(is_icon_glyph_only_text("\u{e87d}"));
        assert!(is_icon_glyph_only_text(" \u{e145}\u{e5cd} "));
        assert!(!is_icon_glyph_only_text(""));
        assert!(!is_icon_glyph_only_text("   "));
        assert!(!is_icon_glyph_only_text("Small dot"));
        // A glyph prefix on real label text stays a real text leaf
        // (button labels carry this shape and are widget roots).
        assert!(!is_icon_glyph_only_text("\u{e145} Small"));
    }

    #[test]
    fn tooltip_surface_counts_as_shown_only_when_painted() {
        use bevy_ui_material::components::communication::Md3TooltipState;
        let mut state = Md3TooltipState::default();
        assert!(!tooltip_state_shown(&state));
        state.show();
        assert!(tooltip_state_shown(&state));
        // Fading out after `end_hover` is still painted (mounted),
        // matching the crate sync that unhides the surface.
        state.end_hover();
        assert!(tooltip_state_shown(&state));
        state.hide();
        assert!(!tooltip_state_shown(&state));
    }

    #[test]
    fn segmented_selection_is_sorted_like_the_flutter_set() {
        assert_eq!(sorted_selection(&[2, 0]), vec![0, 2]);
        assert_eq!(sorted_selection(&[1]), vec![1]);
        assert!(sorted_selection(&[]).is_empty());
    }

    #[test]
    fn rounding_preserves_integer_payloads() {
        // Radio group indices are ints in both backends (`1`, not
        // `1.0`); floats still round to 4 dp.
        assert_eq!(round_json_value(&json!(1)), json!(1));
        assert!(round_json_value(&json!(1)).as_i64() == Some(1));
        assert_eq!(round_json_value(&json!(186.6666717529297)), json!(186.6667));
        assert_eq!(round_json_value(&json!([0, 2])), json!([0, 2]));
    }

    #[test]
    fn gallery_root_callback_key_falls_back_to_null() {
        assert_eq!(
            callback_key_for_snapshot(Some("md3-gallery-root".to_owned())),
            None
        );
        assert_eq!(
            callback_key_for_snapshot(Some("selection-switch-row".to_owned())),
            Some("selection-switch-row".to_owned())
        );
        assert_eq!(callback_key_for_snapshot(None), None);
    }

    #[test]
    fn first_callback_per_event_and_key_wins() {
        use std::collections::HashSet;
        let mut seen: HashSet<(String, Option<String>)> = HashSet::new();
        let key = Some("cupertino.textField".to_owned());
        // Per-keystroke intermediates collapse to the first entry.
        assert!(keep_first_callback(&mut seen, "onChanged", key.as_ref()));
        assert!(!keep_first_callback(&mut seen, "onChanged", key.as_ref()));
        // A different key or a different event keeps its entry.
        let other = "other".to_owned();
        assert!(keep_first_callback(&mut seen, "onChanged", Some(&other)));
        assert!(keep_first_callback(&mut seen, "onPressed", key.as_ref()));
        // Aliases canonicalize to the same dedup key.
        assert!(!keep_first_callback(
            &mut seen,
            "CupertinoTextChanged",
            key.as_ref()
        ));
    }

    #[test]
    fn text_leaf_kind_and_radio_value_follow_the_flutter_contract() {
        use super::tables::{radio_value, resolve_text_leaf_kind};
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

        // Unkeyed standalone text leaves keep the `node` fallback
        // (WP-B3c fallback: the wildcard group rescue-pairs them by
        // unique text, avoiding the ordinal cascade from Flutter's
        // reparented virtual-list orphans). A keyed standalone text
        // leaf reports `text` instead: keyed alignment is by key, so
        // the rename cannot cascade into anonymous sibling ordinals.
        // Every other base kind (including widget kinds on entities
        // that also carry `Text`) is preserved, and a role-resolved
        // `text` stays `text`.
        assert_eq!(resolve_text_leaf_kind("node", true, false), "node");
        assert_eq!(resolve_text_leaf_kind("node", false, false), "node");
        assert_eq!(resolve_text_leaf_kind("node", true, true), "text");
        assert_eq!(resolve_text_leaf_kind("node", false, true), "node");
        assert_eq!(resolve_text_leaf_kind("switch", true, true), "switch");
        assert_eq!(resolve_text_leaf_kind("text", true, false), "text");
        assert_eq!(resolve_text_leaf_kind("generic", true, true), "generic");

        // Radio selection rides in the toggled meta, not the
        // `selected` flag (which the spawn leaves `false`).
        let selected =
            Md3A11yMeta::new(Md3A11yRole::RadioButton).with_toggled(Md3A11yToggled::True);
        assert_eq!(radio_value(Some(&selected)), json!(true));
        let unselected =
            Md3A11yMeta::new(Md3A11yRole::RadioButton).with_toggled(Md3A11yToggled::False);
        assert_eq!(radio_value(Some(&unselected)), json!(false));
        // No toggle stamped: the selected flag is the fallback.
        let mut flagged = Md3A11yMeta::new(Md3A11yRole::RadioButton);
        flagged.selected = true;
        assert_eq!(radio_value(Some(&flagged)), json!(true));
        assert_eq!(radio_value(None), Value::Null);
    }

    #[test]
    fn collector_emits_dfs_nodes_and_resolves_callback_keys() {
        use super::{
            PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot, write_snapshot_file,
        };
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy::ui::UiGlobalTransform;
        use bevy_ui_material::components::selection::Md3SwitchState;
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
        use bevy_ui_material::core::interaction::Md3InteractionState;
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use serde_json::json;
        use std::path::PathBuf;

        let out_dir =
            std::env::temp_dir().join(format!("parity_snapshot_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out_dir);
        std::fs::create_dir_all(out_dir.join("test_scenario")).expect("temp snapshot dir");

        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: out_dir.clone(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };
        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: vec!["onPressed".to_owned()],
            has_expects: true,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "cupertino".to_owned(),
            section: Some("Cupertino Buttons".to_owned()),
            suite: "cupertino".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario.clone()]))
            .insert_resource(CallbackLog {
                active: true,
                ..CallbackLog::default()
            })
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((
                ParityKey("md3-gallery-root"),
                Node::default(),
                ComputedNode::default(),
                UiGlobalTransform::from_translation(Vec2::new(640.0, 450.0)),
            ))
            .id();
        let switch = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Node::default(),
                ComputedNode {
                    size: Vec2::new(52.0, 32.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(100.0, 50.0)),
                Md3SwitchState {
                    checked: true,
                    show_icons: false,
                    error: false,
                    disabled: false,
                },
                Md3A11yMeta::new(Md3A11yRole::Switch).with_toggled(Md3A11yToggled::True),
                Md3InteractionState {
                    hovered: true,
                    ..Md3InteractionState::default()
                },
                Text::new("Wi-Fi"),
                BackgroundColor(Color::srgb(1.0, 0.0, 0.0)),
            ))
            .id();

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.world_mut()
            .resource_mut::<CallbackLog>()
            .events
            .push(json!({
                "event": "onPressed",
                "callback": "onPressed",
                "value": null,
                "phase": "rest",
                "entity_bits": switch.to_bits(),
                "widget": "Wi-Fi",
                "backend": "bevy",
            }));
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        assert_eq!(collector.phases.len(), 1);
        let phase_json = &collector.phases[0];
        assert_eq!(phase_json["phase"], "rest");
        let nodes = phase_json["nodes"].as_array().expect("nodes array");
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0]["key"], "md3-gallery-root");
        assert_eq!(nodes[0]["parent"], Value::Null);
        assert_eq!(nodes[1]["parent"], 0);
        assert_eq!(nodes[1]["kind"], "switch");
        assert_eq!(nodes[1]["value"], true);
        assert_eq!(nodes[1]["rect"]["x"], 74.0);
        assert_eq!(nodes[1]["rect"]["y"], 34.0);
        assert_eq!(nodes[1]["rect"]["w"], 52.0);
        assert_eq!(nodes[1]["text"], "Wi-Fi");
        assert_eq!(nodes[1]["a11y"]["toggled"], true);
        assert_eq!(nodes[1]["interaction"]["hovered"], true);
        assert_eq!(nodes[1]["bg"], "#FF0000FF");

        let callbacks = phase_json["callbacks"].as_array().expect("callbacks");
        assert_eq!(callbacks.len(), 1);
        // The switch entity itself carries no ParityKey, so the key
        // resolves only to its keyed ancestor (the gallery root):
        // a fallback identity, emitted as null (wildcard).
        assert_eq!(callbacks[0]["key"], Value::Null);
        assert_eq!(callbacks[0]["widget"], "Wi-Fi");

        // The written document carries the full top-level schema.
        {
            let fresh_state = {
                let state = app.world().resource::<ReplayState>();
                let mut fresh = ReplayState::new(state.options.clone(), Vec::new());
                fresh.applied_scroll_y = state.applied_scroll_y;
                fresh
            };
            let mut collector = app.world_mut().resource_mut::<SnapshotCollector>();
            write_snapshot_file(&fresh_state, &mut collector, &scenario);
        }
        let written: Value = serde_json::from_str(
            &std::fs::read_to_string(out_dir.join("test_scenario").join("snapshot.json"))
                .expect("snapshot.json written"),
        )
        .expect("snapshot.json parses");
        assert_eq!(written["schema"], "parity.snapshot/v1");
        assert_eq!(written["backend"], "bevy");
        assert_eq!(written["suite"], "cupertino");
        assert_eq!(written["section"], "Cupertino Buttons");
        assert_eq!(written["viewport"]["width"], 1280.0);
        assert_eq!(
            written["phases"][0]["nodes"].as_array().map(Vec::len),
            Some(2)
        );
        let _ = std::fs::remove_dir_all(&out_dir);
    }

    #[test]
    fn collector_aligns_kinds_radio_values_and_field_texts() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy_ui_cupertino::components::pickers::{
            CupertinoDateColumn, CupertinoWheelKind, CupertinoWheelTarget,
        };
        use bevy_ui_cupertino::components::text_inputs::{
            CupertinoTextFieldState, CupertinoTextFieldValueText,
        };
        use bevy_ui_foundation::{DismissibleState, GestureDetectorMarker};
        use bevy_ui_material::components::communication::Md3BadgeState;
        use bevy_ui_material::components::navigation::{Md3TabsState, Md3TabsVariant};
        use bevy_ui_material::components::selection::{Md3RadioButtonState, Md3RadioGroupState};
        use bevy_ui_material::components::text_inputs::{Md3TextFieldState, Md3TextFieldValueText};
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "selection".to_owned(),
            section: None,
            suite: "selection".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();

        // Radio group (selected index 1) with keyed inner container
        // and a selected radio whose label is a painted child.
        let mut group_state = Md3RadioGroupState::new(3);
        assert!(group_state.select(1));
        let group = app
            .world_mut()
            .spawn((ChildOf(root), ParityKey("radio-group"), group_state))
            .id();
        let inner = app
            .world_mut()
            .spawn((ChildOf(group), ParityKey("radio-inner")))
            .id();
        let radio = app
            .world_mut()
            .spawn((
                ChildOf(inner),
                Md3RadioButtonState {
                    index: 1,
                    dot_diameter: 8.0,
                },
                Md3A11yMeta::new(Md3A11yRole::RadioButton)
                    .with_label("Option B")
                    .with_toggled(Md3A11yToggled::True),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(radio), Text::new("Option B")));

        // Standalone caption text leaf.
        app.world_mut().spawn((ChildOf(root), Text::new("Caption")));

        // Badge with a painted label child (must stay carried by the
        // badge node, as it was under the former `status` kind).
        let badge = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3BadgeState::large("3"),
                Md3A11yMeta::new(Md3A11yRole::Status),
            ))
            .id();
        app.world_mut().spawn((ChildOf(badge), Text::new("3")));

        // Tab strip root, dismissible row, keyed + unkeyed gesture
        // surfaces, standalone picker wheel + a date-picker column.
        app.world_mut()
            .spawn((ChildOf(root), Md3TabsState::new(Md3TabsVariant::Primary)));
        app.world_mut()
            .spawn((ChildOf(root), DismissibleState::default()));
        app.world_mut().spawn((
            ChildOf(root),
            GestureDetectorMarker,
            ParityKey("gallery-gesture"),
        ));
        app.world_mut()
            .spawn((ChildOf(root), GestureDetectorMarker));
        app.world_mut().spawn((
            ChildOf(root),
            ParityKey("cupertino.picker"),
            CupertinoWheelTarget {
                owner: root,
                kind: CupertinoWheelKind::Picker,
            },
        ));
        app.world_mut().spawn((
            ChildOf(root),
            CupertinoWheelTarget {
                owner: root,
                kind: CupertinoWheelKind::DateColumn(CupertinoDateColumn::Day),
            },
        ));

        // Md3 text field: label + editable value + hint fragments.
        let mut md_state = Md3TextFieldState::default();
        md_state.value = "Ada".to_owned();
        md_state.label = "Display name".to_owned();
        md_state.placeholder = "Jane".to_owned();
        let md_field = app
            .world_mut()
            .spawn((ChildOf(root), ParityKey("md.textField"), md_state))
            .id();
        app.world_mut()
            .spawn((ChildOf(md_field), Text::new("Display name")));
        app.world_mut()
            .spawn((ChildOf(md_field), Text::new("Ada"), Md3TextFieldValueText));
        app.world_mut()
            .spawn((ChildOf(md_field), Text::new("Jane")));

        // Cupertino text field: focused state lives on the widget
        // state, placeholder + editable value are child texts.
        let mut cup_state = CupertinoTextFieldState::default();
        cup_state.focused = true;
        cup_state.value = "hello".to_owned();
        cup_state.placeholder = "Type something".to_owned();
        let cup_field = app
            .world_mut()
            .spawn((ChildOf(root), ParityKey("cupertino.textField"), cup_state))
            .id();
        app.world_mut()
            .spawn((ChildOf(cup_field), Text::new("Type something")));
        app.world_mut().spawn((
            ChildOf(cup_field),
            Text::new("hello"),
            CupertinoTextFieldValueText { owner: cup_field },
        ));

        // Keyed standalone text leaf (the gallery's live value
        // labels): reports the Flutter `text` kind, unlike the
        // unkeyed caption above which keeps the `node` fallback.
        app.world_mut().spawn((
            ChildOf(root),
            ParityKey("cupertino.sliderValue"),
            Text::new("40 %"),
        ));

        // Keyed sized-box wrappers around Cupertino picker state
        // children: the wrapper reports the picker kind (the state
        // child still emits beneath it).
        use bevy_ui_cupertino::components::pickers::{
            CupertinoDatePickerMode, CupertinoDatePickerState, CupertinoDateTime,
            CupertinoTimerPickerMode, CupertinoTimerPickerState,
        };
        let date_box = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ParityKey("cupertino.datePicker"),
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(date_box),
            CupertinoDatePickerState::new(
                CupertinoDatePickerMode::Date,
                CupertinoDateTime::new(2026, 6, 15, 0, 0, 0),
            ),
        ));
        let timer_box = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ParityKey("cupertino.timerPicker"),
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(timer_box),
            CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 0),
        ));

        // Unkeyed modal scrim wrapper (the gallery dialog
        // previews): it emits nothing and claims nothing, so the
        // dialog surface parent-aligns directly under the root;
        // the dialog surface itself still emits.
        use bevy_ui_material::components::containment::{Md3DialogState, Md3ModalScrim};
        let dialog_surface = app
            .world_mut()
            .spawn((ChildOf(root), Md3DialogState::default()))
            .id();
        app.world_mut()
            .spawn((ChildOf(dialog_surface), Text::new("Dialog title")));
        let scrim = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3ModalScrim {
                    target: dialog_surface,
                },
                Md3A11yMeta::new(Md3A11yRole::Generic).with_label("Dialog scrim"),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(scrim), Text::new("Scrim child text")));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        // Root, group, inner, radio, caption, badge, tabs, dismissible,
        // keyed gesture, picker, the two text fields, the keyed text
        // label, the two promoted picker wrappers with their state
        // children beneath them, the dialog surface with its title
        // text, and the scrim child text standing alone. The
        // unkeyed gesture surface, the date-picker column, the
        // scrim wrapper, and every painted child text stay
        // unemitted.
        assert_eq!(nodes.len(), 20, "nodes: {nodes:#?}");
        let by_key = |key: &str| {
            nodes
                .iter()
                .find(|node| node["key"] == key)
                .expect("keyed node present")
        };
        let by_kind = |kind: &str| {
            nodes
                .iter()
                .find(|node| node["kind"] == kind)
                .expect("kind present")
        };

        assert_eq!(by_key("radio-group")["value"], 1);
        assert_eq!(by_key("radio-inner")["kind"], "node");
        assert_eq!(by_key("radio-inner")["value"], 1);
        let radio_node = by_kind("radio");
        assert_eq!(radio_node["text"], Value::Null);
        assert_eq!(radio_node["a11y"]["label"], Value::Null);
        assert_eq!(radio_node["value"], true);
        assert_eq!(radio_node["a11y"]["toggled"], true);

        // The standalone caption keeps the `node` fallback kind
        // (see `resolve_text_leaf_kind`); find it by its text.
        let caption = nodes
            .iter()
            .find(|node| node["text"] == "Caption")
            .expect("caption node");
        assert_eq!(caption["kind"], "node");

        let badge_node = by_kind("badge");
        assert_eq!(badge_node["text"], "3");
        assert_eq!(
            nodes.iter().filter(|node| node["text"] == "3").count(),
            1,
            "badge label must not re-emit as its own node"
        );

        assert_eq!(by_kind("tabbar")["value"], 0);
        assert_eq!(by_kind("dismissible")["kind"], "dismissible");
        assert_eq!(by_key("gallery-gesture")["kind"], "gesture-detector");
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node["kind"] == "gesture-detector")
                .count(),
            1,
            "only the keyed gesture surface qualifies"
        );
        assert_eq!(by_key("cupertino.picker")["kind"], "cupertino-picker");

        let md_node = by_key("md.textField");
        assert_eq!(md_node["kind"], "text-field");
        assert_eq!(md_node["text"], "Display name Jane");
        assert_eq!(md_node["value"], "Ada");

        let cup_node = by_key("cupertino.textField");
        assert_eq!(cup_node["kind"], "text-field");
        assert_eq!(cup_node["text"], "Type something");
        assert_eq!(cup_node["value"], "hello");
        assert_eq!(cup_node["interaction"]["focused"], true);

        // The keyed text label reports `text`; picker wrappers
        // report their state child's kind with no duplicate child.
        let slider_value = by_key("cupertino.sliderValue");
        assert_eq!(slider_value["kind"], "text");
        assert_eq!(slider_value["text"], "40 %");
        assert_eq!(by_key("cupertino.datePicker")["kind"], "date-picker");
        assert_eq!(by_key("cupertino.timerPicker")["kind"], "timer-picker");
        // The promoted wrapper (keyed) and its state child (anon,
        // intrinsic rect) both emit at the picker kind.
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node["kind"] == "date-picker")
                .count(),
            2,
            "promoted wrapper plus state child: {nodes:#?}"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node["kind"] == "timer-picker")
                .count(),
            2,
            "promoted wrapper plus state child: {nodes:#?}"
        );

        // The scrim wrapper emits nothing and claims nothing: the
        // dialog surface hangs directly under the root, its title
        // text under it, and the scrim's own child text stands
        // alone under the root.
        let dialog_index = nodes
            .iter()
            .position(|node| node["kind"] == "dialog")
            .expect("dialog surface emits");
        assert_eq!(
            nodes[dialog_index]["parent"], 0,
            "dialog surface must hang under the root, not the scrim"
        );
        let title = nodes
            .iter()
            .find(|node| {
                node["text"] == "Dialog title"
                    && node["parent"].as_u64() == Some(dialog_index as u64)
            })
            .expect("dialog title leaf");
        assert_eq!(title["parent"].as_u64(), Some(dialog_index as u64));
        let scrim_child = nodes
            .iter()
            .find(|node| node["text"] == "Scrim child text")
            .expect("scrim child leaf");
        assert_eq!(scrim_child["kind"], "node");
        assert_eq!(scrim_child["parent"], 0);
    }

    #[test]
    fn collector_claiming_glyph_avatar_and_inner_scroll_symmetry() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy::ui::ScrollPosition;
        use bevy_ui_foundation::{DismissibleState, ScrollViewScrollbarTrack, ScrollViewState};
        use bevy_ui_material::components::actions::Md3ButtonMarker;
        use bevy_ui_material::components::communication::Md3CircleAvatar;
        use bevy_ui_material::components::text_inputs::Md3SearchState;
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "base".to_owned(),
            section: None,
            suite: "base_primitives".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();

        // Keyed dismissible (claiming composite): its inner text is
        // carried by the dismissible node, never a second leaf.
        let dismissible = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ParityKey("gallery-dismissible"),
                DismissibleState::default(),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(dismissible), Text::new("swipe me")));
        // The sibling caption of the same demo stays a text leaf.
        app.world_mut()
            .spawn((ChildOf(root), Text::new("swipe caption")));

        // Standalone icon glyph placeholder: suppressed; a real
        // caption and a glyph-carrying button root stay emitted.
        app.world_mut()
            .spawn((ChildOf(root), Text::new("\u{e87d}")));
        app.world_mut().spawn((ChildOf(root), Text::new("Caption")));
        app.world_mut()
            .spawn((ChildOf(root), Md3ButtonMarker, Text::new("\u{e145} Go")));

        // Circle avatar: root transparent, initials stand alone.
        let avatar = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3CircleAvatar::new().with_initials("AB").build(),
                Md3A11yMeta::new(Md3A11yRole::Image).with_label("AB"),
            ))
            .id();
        app.world_mut().spawn((ChildOf(avatar), Text::new("AB")));

        // Search leaf claims its hint text (Flutter `SearchBar`).
        let search = app
            .world_mut()
            .spawn((ChildOf(root), Md3SearchState::default()))
            .id();
        app.world_mut()
            .spawn((ChildOf(search), Text::new("Search hint")));

        // Inner unkeyed scroll preview with a scrollbar track:
        // viewport (no key) -> track node first, content texts
        // reparented onto the track like Flutter's Scrollbar wrap.
        let scroll = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ScrollViewState::default(),
                ScrollPosition::default(),
            ))
            .id();
        let track = app
            .world_mut()
            .spawn((ChildOf(scroll), ScrollViewScrollbarTrack))
            .id();
        let content = app
            .world_mut()
            .spawn((ChildOf(scroll), Node::default()))
            .id();
        app.world_mut()
            .spawn((ChildOf(content), Text::new("Standard-Zeile 1")));
        app.world_mut()
            .spawn((ChildOf(content), Text::new("Standard-Zeile 2")));

        // Track-less inner viewport (page-view demo): its texts stay
        // leaves under the viewport (no track to reparent onto).
        let page_scroll = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ScrollViewState::default(),
                ScrollPosition::default(),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(page_scroll), Text::new("Seite 2")));

        // Cupertino-style inner viewport: the content rows come
        // first and the scrollbar track is appended last (the
        // `CupertinoScrollbar` builder's spawn order). The track
        // still emits ahead of the viewport and the rows still
        // parent-align under it.
        use bevy_ui_cupertino::components::feedback::CupertinoScrollbarTrack;
        let cup_scroll = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ScrollViewState::default(),
                ScrollPosition::default(),
            ))
            .id();
        let cup_content = app
            .world_mut()
            .spawn((ChildOf(cup_scroll), Node::default()))
            .id();
        app.world_mut()
            .spawn((ChildOf(cup_content), Text::new("Scroll row 1")));
        app.world_mut()
            .spawn((ChildOf(cup_content), Text::new("Scroll row 2")));
        app.world_mut().spawn((
            ChildOf(cup_scroll),
            CupertinoScrollbarTrack { owner: cup_scroll },
        ));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let texts: Vec<Option<&str>> = nodes.iter().map(|node| node["text"].as_str()).collect();
        let has_text = |needle: &str| texts.iter().any(|text| *text == Some(needle));
        let count_text = |needle: &str| texts.iter().filter(|text| **text == Some(needle)).count();

        // Claimed under the keyed dismissible: no second leaf.
        assert_eq!(count_text("swipe me"), 1, "nodes: {nodes:#?}");
        assert_eq!(count_text("swipe caption"), 1);
        let caption = nodes
            .iter()
            .find(|node| node["text"] == "swipe caption")
            .expect("caption leaf");
        assert_eq!(caption["kind"], "node");

        // Glyph-only leaf gone; button root carrying a glyph
        // prefix plus real label text stays a button.
        assert!(!has_text("\u{e87d}"), "nodes: {nodes:#?}");
        assert!(has_text("Caption"));
        let button = nodes
            .iter()
            .find(|node| node["kind"] == "button")
            .expect("button root");
        assert_eq!(button["text"], "\u{e145} Go");

        // Avatar initials emit once as a text leaf; no image node.
        assert_eq!(count_text("AB"), 1, "nodes: {nodes:#?}");
        assert!(
            nodes.iter().all(|node| node["kind"] != "image"),
            "nodes: {nodes:#?}"
        );
        let initials = nodes
            .iter()
            .find(|node| node["text"] == "AB")
            .expect("initials leaf");
        assert_eq!(initials["kind"], "node");

        // Search hint claimed by the search leaf root.
        assert_eq!(count_text("Search hint"), 1, "nodes: {nodes:#?}");
        assert!(
            nodes
                .iter()
                .find(|node| node["text"] == "Search hint")
                .is_some_and(|node| node["kind"] == "search"),
            "nodes: {nodes:#?}"
        );

        // Inner-scroll rows parent onto the sibling track index.
        let track_index = nodes
            .iter()
            .position(|node| node["kind"] == "scrollbar")
            .expect("scrollbar track node");
        for row in ["Standard-Zeile 1", "Standard-Zeile 2"] {
            let row_node = nodes
                .iter()
                .find(|node| node["text"] == row)
                .unwrap_or_else(|| panic!("row {row} present: {nodes:#?}"));
            assert_eq!(
                row_node["parent"].as_u64(),
                Some(track_index as u64),
                "row {row} must hang under the scrollbar track"
            );
        }
        // Track-less inner viewport texts stay leaves under the
        // scroll node (Flutter emits the same page/row texts there;
        // only track-carrying previews reparent onto the track).
        let page_text = nodes
            .iter()
            .find(|node| node["kind"] == "node" && node["text"] == "Seite 2")
            .unwrap_or_else(|| panic!("page text leaf present: {nodes:#?}"));
        let page_scroll_index = nodes
            .iter()
            .position(|node| node["kind"] == "scroll" && node["text"] == "Seite 2")
            .expect("track-less scroll viewport node");
        assert_eq!(
            page_text["parent"].as_u64(),
            Some(page_scroll_index as u64),
            "page text must hang under its scroll viewport"
        );

        // Track-last viewport: track emits before both the viewport
        // and its rows, the viewport hangs under the track, and the
        // rows reparent onto the track exactly like the
        // track-first preview above.
        let cup_tracks: Vec<usize> = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node["kind"] == "scrollbar")
            .map(|(index, _)| index)
            .collect();
        assert_eq!(cup_tracks.len(), 2, "nodes: {nodes:#?}");
        let cup_track_index = cup_tracks[1];
        let cup_scroll_index = nodes
            .iter()
            .position(|node| {
                node["kind"] == "scroll" && node["text"] == "Scroll row 1 Scroll row 2"
            })
            .expect("cupertino-style scroll viewport node");
        assert!(
            cup_track_index < cup_scroll_index,
            "track must emit ahead of its viewport: {nodes:#?}"
        );
        assert_eq!(
            nodes[cup_scroll_index]["parent"].as_u64(),
            Some(cup_track_index as u64),
            "viewport must hang under its track"
        );
        for row in ["Scroll row 1", "Scroll row 2"] {
            let row_node = nodes
                .iter()
                .find(|node| node["text"] == row)
                .unwrap_or_else(|| panic!("row {row} present: {nodes:#?}"));
            assert_eq!(
                row_node["parent"].as_u64(),
                Some(cup_track_index as u64),
                "row {row} must hang under the late track"
            );
        }
        let _ = track;
        let _ = content;
        let _ = cup_content;
    }

    #[test]
    fn merged_label_and_toggle_mirror_helpers_follow_the_flutter_contract() {
        use super::tables::{
            is_toggle_mirror_kind, merge_label_fragments, toggled_from_debug_name,
        };

        // Headline/title own label equal to the first fragment merges
        // the remaining fragments once (no duplicate headline).
        assert_eq!(
            merge_label_fragments(
                Some("Headline".to_owned()),
                vec!["Headline".to_owned(), "Supporting".to_owned()],
            ),
            Some("Headline Supporting".to_owned())
        );
        // An accessible-name override matching no fragment wins alone.
        assert_eq!(
            merge_label_fragments(
                Some("Overview Tab 1 of 3".to_owned()),
                vec!["Overview".to_owned()],
            ),
            Some("Overview Tab 1 of 3".to_owned())
        );
        // No own label: fragments join; glyph-only fragments never merge.
        assert_eq!(
            merge_label_fragments(None, vec!["\u{e145}".to_owned(), "Wi-Fi".to_owned()],),
            Some("Wi-Fi".to_owned())
        );
        assert_eq!(merge_label_fragments(None, Vec::new()), None);
        // A later repeat of the headline is real content, kept.
        assert_eq!(
            merge_label_fragments(
                Some("News".to_owned()),
                vec!["News".to_owned(), "News".to_owned()],
            ),
            Some("News News".to_owned())
        );

        for kind in [
            "checkbox",
            "switch",
            "radio",
            "radiobutton",
            "checkboxlisttile",
            "switchlisttile",
            "radiolisttile",
        ] {
            assert!(is_toggle_mirror_kind(kind), "{kind} mirrors checked");
        }
        for kind in ["button", "tab", "listitem", "slider"] {
            assert!(!is_toggle_mirror_kind(kind), "{kind} must not mirror");
        }

        assert_eq!(toggled_from_debug_name("True"), Some(true));
        assert_eq!(toggled_from_debug_name("False"), Some(false));
        assert_eq!(toggled_from_debug_name("Mixed"), None);
        assert_eq!(toggled_from_debug_name(""), None);
    }

    #[test]
    fn collector_derives_merged_labels_and_semantics_sources() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::a11y::AccessibilityNode;
        use bevy::prelude::*;
        use bevy_ui_cupertino::components::containment::{
            CupertinoListTileChevron, CupertinoListTileRoot, CupertinoListTileText,
            CupertinoListTileTextRole, CupertinoListTileVariant, LIST_TILE_LEADING_SIZE_DP,
            LIST_TILE_LEADING_TO_TITLE_DP, TRANSPARENT_FILL,
        };
        use bevy_ui_foundation::SemanticsProperties;
        use bevy_ui_material::components::actions::Md3ButtonMarker;
        use bevy_ui_material::components::selection::Md3SwitchState;
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3A11yToggled};
        use bevy_ui_material::core::interaction::Md3InteractionState;
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "selection".to_owned(),
            section: None,
            suite: "selection".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();

        // List-item leaf: headline meta label merges the supporting
        // fragment (Flutter ListTile merged semantics).
        let item = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3A11yMeta::new(Md3A11yRole::ListItem).with_label("Headline"),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(item), Text::new("Headline")));
        app.world_mut()
            .spawn((ChildOf(item), Text::new("Supporting")));

        // Tab override label matches no fragment: wins alone.
        let tab = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3A11yMeta::new(Md3A11yRole::Tab).with_label("Overview Tab 1 of 3"),
            ))
            .id();
        app.world_mut().spawn((ChildOf(tab), Text::new("Overview")));

        // Interaction precedence: meta enabled/unselected, interaction
        // disabled/selected (the Md3 sync ORs them onto the node).
        app.world_mut().spawn((
            ChildOf(root),
            Md3ButtonMarker,
            Md3A11yMeta::new(Md3A11yRole::Button).with_label("Save"),
            Md3InteractionState {
                disabled: true,
                selected: true,
                ..Md3InteractionState::default()
            },
            Text::new("Save"),
        ));

        // Toggle-mirror guard: a checked switch reports
        // selected=false even though interaction.selected mirrors it.
        app.world_mut().spawn((
            ChildOf(root),
            Md3SwitchState {
                checked: true,
                show_icons: false,
                error: false,
                disabled: false,
            },
            Md3A11yMeta::new(Md3A11yRole::Switch).with_toggled(Md3A11yToggled::True),
            Md3InteractionState {
                selected: true,
                ..Md3InteractionState::default()
            },
        ));

        // Foundation properties as the only semantics source.
        app.world_mut().spawn((
            ChildOf(root),
            Md3ButtonMarker,
            SemanticsProperties {
                label: Some("Props".to_owned()),
                disabled: Some(true),
                selected: Some(true),
                numeric_value: Some(3.5),
                ..SemanticsProperties::default()
            },
            Text::new("Props"),
        ));

        // Cupertino list-tile carrier: title/subtitle leaves both
        // carry the merged tile label.
        let tile_root = app
            .world_mut()
            .spawn((
                ChildOf(root),
                CupertinoListTileRoot {
                    variant: CupertinoListTileVariant::Base,
                    enabled: true,
                    background: TRANSPARENT_FILL,
                    background_activated: TRANSPARENT_FILL,
                    on_tap: false,
                    tap_pending: false,
                    title_max_lines: None,
                    subtitle_max_lines: None,
                    additional_info_max_lines: None,
                    leading_size: LIST_TILE_LEADING_SIZE_DP,
                    leading_to_title: LIST_TILE_LEADING_TO_TITLE_DP,
                    padding: UiRect::new(Val::Px(20.0), Val::Px(14.0), Val::ZERO, Val::ZERO),
                },
                AccessibilityNode(
                    SemanticsProperties {
                        label: Some("Notifications".to_owned()),
                        ..SemanticsProperties::default()
                    }
                    .to_accesskit_node(),
                ),
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(tile_root),
            CupertinoListTileText {
                role: CupertinoListTileTextRole::Title,
            },
            Text::new("Notifications"),
        ));
        app.world_mut().spawn((
            ChildOf(tile_root),
            CupertinoListTileText {
                role: CupertinoListTileTextRole::Subtitle,
            },
            Text::new("Banners, sounds and badges"),
        ));
        // The chevron trailing gates the merge (the gallery's
        // tappable-tile shape; see `merge_carrier_label`).
        app.world_mut()
            .spawn((ChildOf(tile_root), CupertinoListTileChevron));

        // Empty generic wrapper around a button: wrapper suppressed,
        // button parents to the gallery root.
        let wrapper = app
            .world_mut()
            .spawn((ChildOf(root), Md3A11yMeta::new(Md3A11yRole::Generic)))
            .id();
        app.world_mut().spawn((
            ChildOf(wrapper),
            Md3ButtonMarker,
            Md3A11yMeta::new(Md3A11yRole::Button).with_label("Split"),
            Text::new("Split"),
        ));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let by_label = |label: &str| {
            nodes
                .iter()
                .find(|node| node["a11y"]["label"] == label)
                .unwrap_or_else(|| panic!("node with label {label:?} present: {nodes:#?}"))
        };

        let item_node = by_label("Headline Supporting");
        // An enabled list item is a tappable `ListTile` leaf on the
        // Flutter side, so it reports `listtile`, not the role name.
        assert_eq!(item_node["kind"], "listtile");
        assert_eq!(item_node["text"], "Headline Supporting");

        let tab_node = by_label("Overview Tab 1 of 3");
        assert_eq!(tab_node["kind"], "tab");
        assert_eq!(tab_node["text"], "Overview");

        let save = by_label("Save");
        assert_eq!(save["a11y"]["disabled"], true);
        assert_eq!(save["a11y"]["selected"], true);

        let switch = nodes
            .iter()
            .find(|node| node["kind"] == "switch")
            .expect("switch node");
        assert_eq!(switch["a11y"]["selected"], false);
        assert_eq!(switch["a11y"]["toggled"], true);
        assert_eq!(switch["value"], true);

        let props_button = by_label("Props");
        assert_eq!(props_button["kind"], "button");
        assert_eq!(props_button["a11y"]["disabled"], true);
        assert_eq!(props_button["a11y"]["selected"], true);
        assert_eq!(props_button["value"], 3.5);

        for text in ["Notifications", "Banners, sounds and badges"] {
            let leaf = nodes
                .iter()
                .find(|node| node["text"] == text)
                .unwrap_or_else(|| panic!("tile leaf {text:?} present: {nodes:#?}"));
            assert_eq!(
                leaf["a11y"]["label"], "Notifications Banners, sounds and badges",
                "tile leaf {text:?} carries the merged label"
            );
        }

        assert!(
            nodes.iter().all(|node| node["kind"] != "generic"),
            "empty generic wrapper must not emit: {nodes:#?}"
        );
        let split = by_label("Split");
        assert_eq!(split["kind"], "button");
        assert_eq!(split["parent"], 0, "button parents to the gallery root");
    }

    #[test]
    fn dropdown_join_puts_supporting_line_before_entry_labels_once() {
        use super::tables::join_dropdown_text;

        // Supporting line first, then every entry label exactly
        // once (the selection rides in `value`, never here).
        assert_eq!(
            join_dropdown_text(
                vec!["Helper text".to_owned()],
                &["Choice A".to_owned(), "Choice B".to_owned()],
            ),
            Some("Helper text Choice A Choice B".to_owned())
        );
        assert_eq!(
            join_dropdown_text(
                Vec::new(),
                &["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()],
            ),
            Some("Alpha Beta Gamma".to_owned())
        );
        // Glyph-only and empty fragments contribute nothing.
        assert_eq!(join_dropdown_text(vec!["\u{e145}".to_owned()], &[]), None);
        assert_eq!(join_dropdown_text(Vec::new(), &[]), None);
    }

    #[test]
    fn collector_merges_carrier_labels_by_painted_text_order() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy::ui::Display;
        use bevy_ui_material::components::actions::Md3ButtonMarker;
        use bevy_ui_material::components::communication::Md3SnackbarTransition;
        use bevy_ui_material::components::containment::Md3ExpansionTileState;
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "communication".to_owned(),
            section: None,
            suite: "communication".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();

        // Snackbar carrier: the message and the text-button action
        // label merge; the icon-only close button (glyph text, meta
        // label) contributes neither text nor label.
        let bar = app
            .world_mut()
            .spawn((ChildOf(root), Md3SnackbarTransition::default()))
            .id();
        app.world_mut()
            .spawn((ChildOf(bar), Text::new("Draft saved")));
        let undo = app
            .world_mut()
            .spawn((
                ChildOf(bar),
                Md3ButtonMarker,
                Md3A11yMeta::new(Md3A11yRole::Button).with_label("Undo"),
            ))
            .id();
        app.world_mut().spawn((ChildOf(undo), Text::new("Undo")));
        let close = app
            .world_mut()
            .spawn((
                ChildOf(bar),
                Md3ButtonMarker,
                Md3A11yMeta::new(Md3A11yRole::Button).with_label("Close"),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(close), Text::new("\u{e5cd}")));

        // Expansion carrier: the header meta label is the title
        // only; leading, title, and subtitle texts merge in DFS
        // order, the chevron glyph drops, and the collapsed
        // (`Display::None`) body row never joins.
        let tile = app
            .world_mut()
            .spawn((ChildOf(root), Md3ExpansionTileState::new(false)))
            .id();
        let header = app
            .world_mut()
            .spawn((
                ChildOf(tile),
                Md3A11yMeta::new(Md3A11yRole::Button).with_label("Leading icon"),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(header), Text::new("\u{25cf}")));
        app.world_mut()
            .spawn((ChildOf(header), Text::new("Leading icon")));
        app.world_mut()
            .spawn((ChildOf(header), Text::new("Supporting text")));
        app.world_mut()
            .spawn((ChildOf(header), Text::new("\u{e5cf}")));
        let body = app
            .world_mut()
            .spawn((
                ChildOf(tile),
                Node {
                    display: Display::None,
                    ..Node::default()
                },
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(body), Text::new("Leading row one")));

        // Cupertino text field: the entered value text is pruned
        // (it rides in `value`), but the placeholder hint joins the
        // text even though its paint is toggled `Display::None`
        // while the field has text — Flutter keeps the placeholder
        // in its element tree.
        use bevy_ui_cupertino::components::text_inputs::{
            CupertinoTextFieldPlaceholderText, CupertinoTextFieldState, CupertinoTextFieldValueText,
        };
        let field = app
            .world_mut()
            .spawn((ChildOf(root), CupertinoTextFieldState::new()))
            .id();
        app.world_mut().spawn((
            ChildOf(field),
            CupertinoTextFieldPlaceholderText { owner: field },
            Node {
                display: Display::None,
                ..Node::default()
            },
            Text::new("Type something"),
        ));
        app.world_mut().spawn((
            ChildOf(field),
            CupertinoTextFieldValueText { owner: field },
            Text::new("hello"),
        ));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let by_kind = |kind: &str| {
            nodes
                .iter()
                .find(|node| node["kind"] == kind)
                .unwrap_or_else(|| panic!("{kind} node present: {nodes:#?}"))
        };

        let snackbar = by_kind("snackbar");
        assert_eq!(snackbar["text"], "Draft saved Undo");
        assert_eq!(snackbar["a11y"]["label"], "Draft saved Undo");

        let expansion = by_kind("expansion-tile");
        assert_eq!(
            expansion["text"], "\u{25cf} Leading icon Supporting text",
            "collapsed body and chevron glyph stay out of the text"
        );
        assert_eq!(
            expansion["a11y"]["label"], "\u{25cf} Leading icon Supporting text",
            "subtitle merges after the title in DFS order"
        );

        let text_field = by_kind("text-field");
        assert_eq!(text_field["text"], "Type something");
        assert_eq!(text_field["a11y"]["label"], "Type something");
    }

    #[test]
    fn collector_text_and_label_joins_preserve_fragments_past_eight_up_to_forty_eight() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy_ui_material::components::communication::Md3SnackbarTransition;
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        // The fragment cap mirrors Flutter's `_kMaxTextPieces = 48`
        // (parity_snapshot.dart:396), applied per node join: a join of
        // more than the old 8 pieces keeps every piece (the vertical
        // stepper body joins 15), and pieces past 48 never join.
        assert_eq!(super::MAX_TEXT_FRAGMENTS, 48);

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "communication".to_owned(),
            section: None,
            suite: "communication".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();
        let carrier = |app: &mut App, prefix: &str, count: usize| {
            let bar = app
                .world_mut()
                .spawn((ChildOf(root), Md3SnackbarTransition::default()))
                .id();
            for index in 0..count {
                app.world_mut()
                    .spawn((ChildOf(bar), Text::new(format!("{prefix}{index:02}"))));
            }
            bar
        };
        carrier(&mut app, "f", 15);
        carrier(&mut app, "g", 55);

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let by_text = |text: &str| {
            nodes
                .iter()
                .find(|node| node["text"] == text)
                .unwrap_or_else(|| panic!("node with text {text:?}: {nodes:#?}"))
        };

        let expected_fifteen = (0..15)
            .map(|index| format!("f{index:02}"))
            .collect::<Vec<_>>()
            .join(" ");
        let fifteen = by_text(&expected_fifteen);
        assert_eq!(fifteen["a11y"]["label"], expected_fifteen);

        let expected_capped = (0..48)
            .map(|index| format!("g{index:02}"))
            .collect::<Vec<_>>()
            .join(" ");
        let capped = by_text(&expected_capped);
        assert_eq!(capped["a11y"]["label"], expected_capped);
    }

    #[test]
    fn collector_reports_chip_tile_sheet_and_menu_item_kinds() {
        use super::tables::chip_kind_for;
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy_ui_material::components::actions::Md3ButtonMarker;
        use bevy_ui_material::components::containment::{
            Md3SheetKind, Md3SheetMode, Md3SheetState,
        };
        use bevy_ui_material::components::selection::{
            Md3ChipKind, Md3ChipState, Md3RadioButtonState, Md3SwitchState,
        };
        use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3A11yToggled};
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        // The pure chip mapping mirrors the Flutter widget types:
        // assist/suggestion chips are action chips there.
        assert_eq!(chip_kind_for(Md3ChipKind::Assist), "actionchip");
        assert_eq!(chip_kind_for(Md3ChipKind::Suggestion), "actionchip");
        assert_eq!(chip_kind_for(Md3ChipKind::Filter), "filterchip");
        assert_eq!(chip_kind_for(Md3ChipKind::Choice), "choicechip");
        assert_eq!(chip_kind_for(Md3ChipKind::Input), "inputchip");
        assert_eq!(chip_kind_for(Md3ChipKind::Plain), "chip");

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "selection".to_owned(),
            section: None,
            suite: "selection".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        let root = app
            .world_mut()
            .spawn((ParityKey("md3-gallery-root"), Node::default()))
            .id();

        // Switch list tile: role-only row, control below a slot wrapper.
        let switch_row = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3A11yMeta::new(Md3A11yRole::Switch)
                    .with_label("Tile switch")
                    .with_toggled(Md3A11yToggled::True),
            ))
            .id();
        let slot = app.world_mut().spawn((ChildOf(switch_row),)).id();
        app.world_mut().spawn((
            ChildOf(slot),
            Md3SwitchState {
                checked: true,
                show_icons: false,
                error: false,
                disabled: false,
            },
        ));
        app.world_mut()
            .spawn((ChildOf(switch_row), Text::new("Tile switch")));

        // Radio list tile: role-only row with a radio control child.
        let radio_row = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3A11yMeta::new(Md3A11yRole::RadioButton).with_label("Tile radio"),
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(radio_row),
            Md3RadioButtonState {
                index: 0,
                dot_diameter: 8.0,
            },
        ));
        app.world_mut()
            .spawn((ChildOf(radio_row), Text::new("Tile radio")));

        // Filter chip (the chip state wins over the button marker) and
        // an assist chip, which reports the Flutter action-chip type.
        let mut filter_state = Md3ChipState::default();
        filter_state.kind = Md3ChipKind::Filter;
        let filter_chip = app
            .world_mut()
            .spawn((ChildOf(root), Md3ButtonMarker, filter_state))
            .id();
        app.world_mut()
            .spawn((ChildOf(filter_chip), Text::new("Filter")));
        let assist_chip = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3ChipState {
                    kind: Md3ChipKind::Assist,
                    ..Md3ChipState::default()
                },
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(assist_chip), Text::new("Assist")));

        // Bottom sheets report `bottomsheet`; side-sheet surfaces
        // emit nothing (Flutter builds them from a non-allowlisted
        // `Drawer`), so the title text surfaces directly instead.
        app.world_mut().spawn((
            ChildOf(root),
            Md3SheetState::new(Md3SheetKind::Bottom, Md3SheetMode::Standard),
        ));
        let side_sheet = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3SheetState::new(Md3SheetKind::Side, Md3SheetMode::Standard),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(side_sheet), Text::new("Side title")));

        // Menu-item role reports the Flutter widget type; a disabled
        // list item keeps the `listitem` role kind (static rows
        // surface through their text on the Flutter side, where
        // `ListTile` is a leaf only when tappable).
        app.world_mut().spawn((
            ChildOf(root),
            Md3A11yMeta::new(Md3A11yRole::MenuItem).with_label("Menu entry"),
        ));
        let disabled_item = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Md3A11yMeta::new(Md3A11yRole::ListItem)
                    .with_label("Disabled row")
                    .with_disabled(),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(disabled_item), Text::new("Disabled row")));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let kinds: Vec<&str> = nodes
            .iter()
            .filter_map(|node| node["kind"].as_str())
            .collect();
        for expected in [
            "switchlisttile",
            "radiolisttile",
            "filterchip",
            "actionchip",
            "bottomsheet",
            "menuitembutton",
            "listitem",
        ] {
            assert!(kinds.contains(&expected), "{expected} present: {nodes:#?}");
        }
        // The side-sheet surface is a transparent suppressed root:
        // no `sheet` node, and its title text surfaces as a leaf
        // under the root. The disabled row keeps its claiming
        // `listitem` node with the painted text carried by it.
        assert!(
            !kinds.contains(&"sheet"),
            "side-sheet surface emits nothing: {nodes:#?}"
        );
        let side_leaf = nodes
            .iter()
            .find(|node| node["text"] == "Side title")
            .expect("side title leaf present");
        assert_eq!(
            side_leaf["parent"], 0,
            "side title must hang under the root, not the suppressed surface"
        );
        // The tile-internal controls emit no nodes (the tile row
        // carries their state), mirroring Flutter's round-2 plumbing
        // suppression; no standalone switch/radio control exists here.
        assert!(
            !kinds.contains(&"switch") && !kinds.contains(&"radio"),
            "tile controls suppressed: {nodes:#?}"
        );
        assert!(
            !kinds.contains(&"button"),
            "chip state wins over the button marker: {nodes:#?}"
        );
    }

    #[test]
    fn collector_promotes_keyed_column_picker_card_menu_and_pageview_kinds() {
        use super::{PhaseSnapshotRequest, SnapshotCollector, collect_phase_snapshot};
        use crate::replay::{CallbackLog, ReplayState};
        use crate::scenario::{Action, DriverOptions, PhasePlan, ScenarioPlan};
        use bevy::prelude::*;
        use bevy::ui::{FlexDirection, ScrollPosition, Val};
        use bevy_ui_foundation::{PageSnap, ScrollViewState};
        use bevy_ui_material::components::selection::{
            Md3DatePickerMode, Md3DatePickerState, Md3Menu, Md3TimePickerState,
        };
        use bevy_ui_material::core::events::Md3Date;
        use material_design_3_examples::gallery::{GalleryFamily, ParityKey};
        use std::path::PathBuf;

        let phase = PhasePlan {
            id: "rest".to_owned(),
            slug: "rest".to_owned(),
            action: Action::Capture,
            target: None,
            to: None,
            move_by: None,
            start: None,
            steps: 0,
            step_ms: 0.0,
            duration_ms: 0.0,
            hold_ms: 0.0,
            delay_ms: 0.0,
            settle_ms: 0.0,
            capture: true,
            capture_before_release: None,
            timed: false,
            notches: 1,
            delta: 0.0,
            keys: Vec::new(),
            anchor: None,
            expect_callbacks: Vec::new(),
            has_expects: false,
        };
        let scenario = ScenarioPlan {
            id: "test-scenario".to_owned(),
            slug: "test_scenario".to_owned(),
            category: "selection".to_owned(),
            section: None,
            suite: "selection".to_owned(),
            path: PathBuf::new(),
            family: GalleryFamily::default(),
            section_filter: None,
            breakpoint_px: None,
            scroll_y: 0.0,
            reduced_motion: true,
            reveal: None,
            target: None,
            phases: vec![phase],
        };
        let options = DriverOptions {
            scenarios_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };

        let mut app = App::new();
        app.insert_resource(ReplayState::new(options, vec![scenario]))
            .insert_resource(CallbackLog::default())
            .insert_resource(SnapshotCollector::default())
            .add_systems(Update, collect_phase_snapshot);

        // The gallery-root furniture column keeps `node` (its
        // Flutter counterpart folds into the wildcard group).
        let root = app
            .world_mut()
            .spawn((
                ParityKey("md3-gallery-root"),
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .id();

        // Keyed plain column wrap (the tile-group containers).
        app.world_mut().spawn((
            ChildOf(root),
            ParityKey("selection-checkbox-tiles"),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ));

        // Keyed picker cards: the wrapper reports the Flutter
        // gallery card kind of its hosted picker.
        let date_card = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ParityKey("selection-date-docked"),
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
            ))
            .id();
        app.world_mut().spawn((
            ChildOf(date_card),
            Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 6, 15)),
        ));
        let range_card = app
            .world_mut()
            .spawn((ChildOf(root), ParityKey("selection-date-range")))
            .id();
        app.world_mut().spawn((
            ChildOf(range_card),
            Md3DatePickerState::new_range(
                Md3DatePickerMode::Modal,
                Md3Date::new(2026, 6, 10),
                Some(Md3Date::new(2026, 6, 18)),
            ),
        ));
        let time_card = app
            .world_mut()
            .spawn((ChildOf(root), ParityKey("selection-time-dial")))
            .id();
        app.world_mut()
            .spawn((ChildOf(time_card), Md3TimePickerState::new(10, 30, false)));

        // Keyed preview menu panel: opened and pinned to the
        // Flutter `SizedBox(width: 280)` width reports `sizedbox`;
        // a closed pinned panel keeps `menu`.
        app.world_mut().spawn((
            ChildOf(root),
            ParityKey("selection-menu-panel-Dropdown menu"),
            Md3Menu::new().opened().state(),
            Node {
                width: Val::Px(280.0),
                ..default()
            },
        ));
        app.world_mut().spawn((
            ChildOf(root),
            ParityKey("selection-menu-panel-Vibrant menu"),
            Md3Menu::new().state(),
            Node {
                width: Val::Px(280.0),
                ..default()
            },
        ));

        // Page-mode scroll view reports `pageview`; a plain scroll
        // view keeps `scroll`.
        let page_view = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ScrollViewState::default(),
                ScrollPosition::default(),
                PageSnap::from_viewport(),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(page_view), Text::new("Page row")));
        let plain_scroll = app
            .world_mut()
            .spawn((
                ChildOf(root),
                ScrollViewState::default(),
                ScrollPosition::default(),
            ))
            .id();
        app.world_mut()
            .spawn((ChildOf(plain_scroll), Text::new("Plain row")));

        {
            let mut state = app.world_mut().resource_mut::<ReplayState>();
            state.pending_snapshot = Some(PhaseSnapshotRequest {
                phase_index: 0,
                skipped: false,
            });
        }
        app.update();

        let collector = app.world().resource::<SnapshotCollector>();
        let nodes = collector.phases[0]["nodes"]
            .as_array()
            .expect("nodes array");
        let by_key = |key: &str| {
            nodes
                .iter()
                .find(|node| node["key"] == key)
                .unwrap_or_else(|| panic!("keyed node {key:?} present: {nodes:#?}"))
        };
        let by_text = |text: &str| {
            nodes
                .iter()
                .find(|node| node["text"] == text)
                .unwrap_or_else(|| panic!("node with text {text:?} present: {nodes:#?}"))
        };

        assert_eq!(by_key("md3-gallery-root")["kind"], "node");
        assert_eq!(by_key("selection-checkbox-tiles")["kind"], "column");
        assert_eq!(
            by_key("selection-date-docked")["kind"],
            "selectiondatepickercard"
        );
        assert_eq!(
            by_key("selection-date-range")["kind"],
            "selectiondaterangecard"
        );
        assert_eq!(
            by_key("selection-time-dial")["kind"],
            "selectiontimepickercard"
        );
        assert_eq!(
            by_key("selection-menu-panel-Dropdown menu")["kind"],
            "sizedbox"
        );
        assert_eq!(by_key("selection-menu-panel-Vibrant menu")["kind"], "menu");
        assert_eq!(by_text("Page row")["kind"], "pageview");
        assert_eq!(by_text("Plain row")["kind"], "scroll");
    }
}
