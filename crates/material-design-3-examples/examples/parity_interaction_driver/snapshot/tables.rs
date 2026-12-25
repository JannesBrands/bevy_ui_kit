//! Ordered kind/value tables of the snapshot collector, split out
//! of `mod.rs` to keep that file under the LOC limit. `kind_for` is
//! the Bevy counterpart of the Flutter emitter's widget allowlist
//! (its `runtimeType` kind names); `value_for` mirrors the Flutter
//! `_valueOf` extraction tiers.

use bevy::prelude::{Entity, Visibility};
use bevy::ui::{Display, FlexDirection, FlexWrap, Val};
use serde_json::{Value, json};

use bevy_ui_cupertino::components::pickers::CupertinoWheelKind;
use bevy_ui_material::components::selection::{
    Md3CheckboxValue, Md3ChipKind, Md3DatePickerSelection,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

use super::{
    GALLERY_ROOT_KEY, MAX_ANCESTORS, MAX_TEXT_CHARS, MAX_TEXT_DEPTH, MAX_TEXT_FRAGMENTS,
    SnapshotQueries, is_pruned_text_fragment, normalize_opt, normalize_text, parent_of, round4,
    toggled_bool,
};

/// The ordered kind table: first hit wins. Names are lowercase component
/// names with `Md3`/`Cupertino` prefixes and `State`/`Marker` suffixes
/// stripped.
pub(crate) fn kind_for(
    entity: Entity,
    queries: &SnapshotQueries,
    meta: Option<&Md3A11yMeta>,
) -> String {
    let slider_kind = queries
        .sliders
        .get(entity)
        .map_or(false, |state| state.kind.is_range());
    let picker_kind = queries
        .cupertino_wheel_targets
        .get(entity)
        .is_ok_and(|target| target.kind == CupertinoWheelKind::Picker);
    // Bottom sheets report Flutter's `BottomSheet` widget type; side
    // sheets keep the generic `sheet` kind (Flutter has no side-sheet
    // widget node — its gallery stage builds the surface from a
    // `Drawer`, see the classification in the module docs of `mod.rs`;
    // the collector suppresses that surface root, so the kind only
    // drives the suppression detection there).
    let sheet_kind = queries.sheets.get(entity).map_or("", |state| {
        if state.kind.is_bottom() {
            "bottomsheet"
        } else {
            "sheet"
        }
    });
    // Chips also carry the button marker; their `Md3ChipState` kind is
    // the finer truth (the Flutter widget types are the `*Chip` leaves).
    let chip_kind = queries
        .chips
        .get(entity)
        .ok()
        .map(|state| chip_kind_for(state.kind));
    // Keyed preview menu panels report `sizedbox`: Flutter keys a
    // `SizedBox(width: 280)` around its inline menu previews
    // (`selection.dart:2515-2517`), and the gallery pins the same
    // 280 dp width on its opened preview panels. Popup/dropdown
    // menu surfaces stay unkeyed or unpinned and keep `menu`.
    let menu_preview = queries.menus.get(entity).is_ok_and(|state| state.open)
        && queries.keys.contains(entity)
        && queries
            .nodes
            .get(entity)
            .is_ok_and(|(node, _, _)| node.width == Val::Px(280.0));
    // Foundation scroll views in page mode report `pageview`
    // (Flutter's `PageView` composite, `parity_snapshot.dart:2132`):
    // the builder's `page_view`/`page_snap` configuration lands as
    // an enabled `PageSnap` component on the view root. Plain
    // views keep `scroll`.
    let scroll_kind = if queries.scroll_views.contains(entity) {
        if queries
            .page_snaps
            .get(entity)
            .is_ok_and(|snap| snap.enabled)
        {
            "pageview"
        } else {
            "scroll"
        }
    } else {
        ""
    };
    let rows: [(bool, &str); 43] = [
        (queries.switches.contains(entity), "switch"),
        (queries.cupertino_switches.contains(entity), "switch"),
        (queries.checkboxes.contains(entity), "checkbox"),
        (queries.cupertino_checkboxes.contains(entity), "checkbox"),
        (queries.radios.contains(entity), "radio"),
        (queries.cupertino_radios.contains(entity), "radio"),
        (queries.radio_groups.contains(entity), "radio-group"),
        // Badge state wins over the `status` a11y-role fallback its
        // builder stamps; other Status-role surfaces (banner/snackbar)
        // keep the role kind.
        (queries.badges.contains(entity), "badge"),
        (queries.dismissibles.contains(entity), "dismissible"),
        // SnackBar/MaterialBanner widgets: the preview bars carry
        // only a transition/banner state (no a11y role lands them in
        // the table otherwise), and Flutter reports the widget types.
        (queries.banners.contains(entity), "material-banner"),
        (queries.snackbars.contains(entity), "snackbar"),
        (picker_kind, "cupertino-picker"),
        (slider_kind, "range-slider"),
        (queries.sliders.contains(entity), "slider"),
        (queries.cupertino_sliders.contains(entity), "slider"),
        (queries.text_fields.contains(entity), "text-field"),
        (queries.cupertino_text_fields.contains(entity), "text-field"),
        (queries.searches.contains(entity), "search"),
        (queries.tabs.contains(entity), "tabbar"),
        (queries.cupertino_tab_bars.contains(entity), "tab-bar"),
        // The Flutter recorder names this widget by its type
        // (`NavigationBar`, normalized `navigationbar`); the bar
        // kind must match it or the bar and its destinations never
        // align with their Flutter counterparts.
        (queries.navigations.contains(entity), "navigation-bar"),
        (queries.nav_drawers.contains(entity), "navigation-drawer"),
        (queries.nav_rails.contains(entity), "navigation-rail"),
        (queries.nav_bars.contains(entity), "navigation-bar"),
        (queries.toolbars.contains(entity), "toolbar"),
        (queries.dropdowns.contains(entity), "dropdown"),
        (
            queries.menus.contains(entity),
            if menu_preview { "sizedbox" } else { "menu" },
        ),
        // Flutter reports the widget type `CarouselView`; the
        // differ folds both spellings' normalized forms onto
        // `carouselview`, so the Bevy kind adopts the Flutter name
        // (the keyed stage wrapper reports `sizedbox`, below).
        (queries.carousels.contains(entity), "carouselview"),
        (queries.data_tables.contains(entity), "data-table"),
        (queries.dialogs.contains(entity), "dialog"),
        (queries.cupertino_dialogs.contains(entity), "alert-dialog"),
        (
            queries.cupertino_action_sheets.contains(entity),
            "action-sheet",
        ),
        (!sheet_kind.is_empty(), sheet_kind),
        (queries.cupertino_sheets.contains(entity), "sheet"),
        (queries.steppers.contains(entity), "stepper"),
        (queries.expansion_tiles.contains(entity), "expansion-tile"),
        (
            queries.cupertino_expansions.contains(entity),
            "expansion-tile",
        ),
        (queries.tooltip_surfaces.contains(entity), "tooltip"),
        (queries.date_pickers.contains(entity), "date-picker"),
        (queries.time_pickers.contains(entity), "time-picker"),
        (
            queries.cupertino_date_pickers.contains(entity),
            "date-picker",
        ),
        (
            queries.cupertino_timer_pickers.contains(entity),
            "timer-picker",
        ),
        (queries.md3_scrollbars.contains(entity), "scrollbar"),
    ];
    for (hit, kind) in rows {
        if hit {
            return kind.to_owned();
        }
    }
    let extra: [(bool, &str); 13] = [
        (
            queries.cupertino_scrollbar_thumbs.contains(entity),
            "scrollbar",
        ),
        // The Cupertino track entity itself (spawned after the
        // viewport content, unlike the foundation track): the
        // collector emits it ahead of its scroll viewport so the
        // rows parent-align under the `scrollbar` wrapper node,
        // mirroring Flutter's `CupertinoScrollbar` > `ListView`
        // structure.
        (
            queries.cupertino_scrollbar_tracks.contains(entity),
            "scrollbar",
        ),
        (
            queries.cupertino_activities.contains(entity),
            "activity-indicator",
        ),
        (
            queries.cupertino_refresh.contains(entity),
            "refresh-control",
        ),
        (
            queries.cupertino_segmented.contains(entity),
            "segmented-control",
        ),
        (
            queries.cupertino_sliding.contains(entity),
            "sliding-segmented-control",
        ),
        (
            queries.segmented_buttons.contains(entity),
            "segmented-button",
        ),
        (chip_kind.is_some(), chip_kind.unwrap_or("")),
        (queries.buttons.contains(entity), "button"),
        (queries.cupertino_buttons.contains(entity), "button"),
        // Keyed gesture surfaces only: unkeyed `GestureDetector`
        // plumbing (button roots, menu anchors) never qualifies on
        // either side, and button roots above keep their button kind.
        (
            queries.keys.contains(entity) && queries.gesture_detectors.contains(entity),
            "gesture-detector",
        ),
        (!scroll_kind.is_empty(), scroll_kind),
        (false, "node"),
    ];
    for (hit, kind) in extra {
        if hit {
            return kind.to_owned();
        }
    }
    // Keyed plain containers the gallery wraps around a widget
    // family (the N4 key-wrapper shapes): a stage whose sole
    // carousel descendant carries the state reports `sizedbox`
    // (Flutter keys the `SizedBox` stage around `CarouselView`),
    // and one whose sole stepper descendant does reports
    // `keyedsubtree` (Flutter keys a `KeyedSubtree` around the
    // `Stepper`). A keyed wrapping row with no meta reports
    // `wrap` (the gallery's `spawn_row` sets `FlexWrap::Wrap`,
    // the Bevy counterpart of Flutter's `Wrap` in the selection
    // demos). Keyed-only throughout: none of these types is
    // allowlisted in Flutter, so unkeyed containers never emit
    // for them (rule 1 in the Flutter emitter header).
    if queries.keys.contains(entity) {
        // The gallery's sheet drag-handle pills are plain keyed nodes
        // carrying `Md3SheetDragHandle`; Flutter keys the same pill as a
        // `Container` (`_ContainmentDragHandle`, `containment.dart:1262`),
        // and the differ folds both spellings onto `container`.
        if queries.sheet_drag_handles.contains(entity) {
            return "container".to_owned();
        }
        // Keyed picker cards: the gallery keys a full-width card
        // around each Md3 picker preview while the picker state
        // lives on its child; Flutter keys the gallery-private
        // `_SelectionDatePickerCard`/`_SelectionTimePickerCard`
        // (and `_SelectionDateRangeCard` for ranges) on the same
        // wrapper (`selection.dart:1414-1426,1644,1789,1984`), so
        // the wrapper reports the card kind of its hosted picker.
        if let Some(card_kind) = keyed_picker_card_kind(entity, queries) {
            return card_kind.to_owned();
        }
        if sole_descendant_value(entity, queries, 0, |child, queries| {
            queries
                .carousels
                .get(child)
                .ok()
                .map(|state| state.active_index)
        })
        .is_some()
        {
            return "sizedbox".to_owned();
        }
        if sole_descendant_value(entity, queries, 0, |child, queries| {
            queries
                .steppers
                .get(child)
                .ok()
                .map(|state| state.current_step)
        })
        .is_some()
        {
            return "keyedsubtree".to_owned();
        }
        if meta.is_none()
            && queries
                .nodes
                .get(entity)
                .is_ok_and(|(node, _, _)| node.flex_wrap != FlexWrap::NoWrap)
        {
            return "wrap".to_owned();
        }
        // Keyed plain column wraps (the gallery's tile-group
        // `spawn_column` containers): Flutter keys a `Column` there
        // (the selection tile sections). The keyed gallery-root
        // furniture column keeps `node` (its Flutter counterpart is
        // the wildcard-folded `RepaintBoundary` root), text leaves
        // keep their text handling below, and keyed Cupertino
        // picker wrappers keep the `node` fallback the collector's
        // sole-picker promotion rewrites to the picker's kind.
        if meta.is_none()
            && !queries.texts.contains(entity)
            && sole_picker_child_kind(entity, queries).is_none()
            && !queries
                .keys
                .get(entity)
                .is_ok_and(|key| key.0 == GALLERY_ROOT_KEY)
            && queries
                .nodes
                .get(entity)
                .is_ok_and(|(node, _, _)| node.flex_direction == FlexDirection::Column)
        {
            return "column".to_owned();
        }
    }
    // Toggle list-tile rows: the row carries only the a11y role (the
    // builders stamp it on the row) while the state lives on the
    // embedded control below it, so the role-only shape with a matching
    // control descendant is the tile widget Flutter reports
    // (`SwitchListTile`/`CheckboxListTile`/`RadioListTile`).
    if let Some(meta) = meta
        && let Some(kind) = list_tile_kind_for(entity, queries, meta)
    {
        return kind.to_owned();
    }
    meta.map_or_else(
        || "node".to_owned(),
        |meta| match meta.role {
            // Menu rows are `MenuItemButton` widgets on the Flutter
            // side; the role name alone folds to a different family.
            Md3A11yRole::MenuItem => "menuitembutton".to_owned(),
            // Enabled list items are tappable records in Flutter
            // (`ListTile` is a leaf only with `onTap`/`onLongPress`);
            // a disabled item keeps the role kind because the Flutter
            // side surfaces static rows through their text instead.
            Md3A11yRole::ListItem if !meta.disabled => "listtile".to_owned(),
            role => format!("{role:?}").to_lowercase(),
        },
    )
}

/// The Flutter chip widget type for a Bevy chip kind.
///
/// Assist and suggestion chips are `ActionChip`: Flutter has no
/// `AssistChip`/`SuggestionChip` class, and the Flutter gallery builds exactly
/// those variants as action chips
/// (`tools/md3_gallery_flutter/lib/sections/selection.dart:764-766,813-837`).
/// Filter, choice and input map to their eponymous leaf widgets, and a plain
/// chip is `Chip`.
///
/// The enum is `#[non_exhaustive]`, so unknown future kinds fall back to the
/// generic chip name.
pub(crate) const fn chip_kind_for(kind: Md3ChipKind) -> &'static str {
    match kind {
        Md3ChipKind::Assist | Md3ChipKind::Suggestion => "actionchip",
        Md3ChipKind::Filter => "filterchip",
        Md3ChipKind::Choice => "choicechip",
        Md3ChipKind::Input => "inputchip",
        _ => "chip",
    }
}

/// Whether a descendant within five hierarchy levels satisfies `probe`
/// (a tile control sits below its row's slot wrapper, inside that
/// bound; the same bound as [`sole_descendant_value`]).
fn has_state_descendant(
    entity: Entity,
    queries: &SnapshotQueries,
    probe: &dyn Fn(Entity, &SnapshotQueries) -> bool,
) -> bool {
    /// Depth-bounded DFS over descendants; recursion stops once `depth`
    /// exceeds 4.
    fn walk(
        entity: Entity,
        queries: &SnapshotQueries,
        depth: usize,
        probe: &dyn Fn(Entity, &SnapshotQueries) -> bool,
    ) -> bool {
        if depth > 4 {
            return false;
        }
        let Ok(children) = queries.children.get(entity) else {
            return false;
        };
        children
            .iter()
            .copied()
            .any(|child| probe(child, queries) || walk(child, queries, depth + 1, probe))
    }
    walk(entity, queries, 0, probe)
}

/// The list-tile kind for a toggle-tile row entity, per its a11y role.
///
/// `Some` only for the role-only row shape (no state component matched the
/// table above, which is why this runs in the role fallback) with the matching
/// control state below it: the `Md3SwitchListTile` /
/// `Md3CheckboxListTile` / `Md3RadioListTile` spawn shapes, whose Flutter
/// counterparts are the eponymous tile widgets.
fn list_tile_kind_for(
    entity: Entity,
    queries: &SnapshotQueries,
    meta: &Md3A11yMeta,
) -> Option<&'static str> {
    match meta.role {
        Md3A11yRole::Switch if !queries.switches.contains(entity) => {
            has_state_descendant(entity, queries, &|child, queries| {
                queries.switches.contains(child) || queries.cupertino_switches.contains(child)
            })
            .then_some("switchlisttile")
        }
        Md3A11yRole::Checkbox if !queries.checkboxes.contains(entity) => {
            has_state_descendant(entity, queries, &|child, queries| {
                queries.checkboxes.contains(child) || queries.cupertino_checkboxes.contains(child)
            })
            .then_some("checkboxlisttile")
        }
        Md3A11yRole::RadioButton if !queries.radios.contains(entity) => {
            has_state_descendant(entity, queries, &|child, queries| {
                queries.radios.contains(child) || queries.cupertino_radios.contains(child)
            })
            .then_some("radiolisttile")
        }
        _ => None,
    }
}

/// The probed value of the sole bounded-depth descendant matching `probe`,
/// or `None` when zero or several descendants match.
///
/// The keyed-wrapper folds in [`kind_for`] (carousel stage, stepper wrapper)
/// key on exactly one descendant carrying the widget state, so a container
/// holding two carousels/steppers never folds.
pub(crate) fn sole_descendant_value(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
    mut probe: impl FnMut(Entity, &SnapshotQueries) -> Option<usize>,
) -> Option<usize> {
    /// Depth-bounded DFS collecting probe matches and their count.
    fn walk(
        entity: Entity,
        queries: &SnapshotQueries,
        depth: usize,
        probe: &mut impl FnMut(Entity, &SnapshotQueries) -> Option<usize>,
        found: &mut Option<usize>,
        matches: &mut usize,
    ) {
        if depth > 4 {
            return;
        }
        let Ok(children) = queries.children.get(entity) else {
            return;
        };
        for child in children.iter().copied() {
            if let Some(value) = probe(child, queries) {
                *found = Some(value);
                *matches += 1;
                continue;
            }
            walk(child, queries, depth + 1, probe, found, matches);
        }
    }
    let mut found = None;
    let mut matches = 0usize;
    walk(entity, queries, depth, &mut probe, &mut found, &mut matches);
    if matches == 1 { found } else { None }
}

/// Composite kinds that claim their subtree on the Flutter side.
///
/// `_isClaimingRoot`
/// (`tools/md3_gallery_flutter/test/parity_snapshot.dart:844-863`) claims every
/// allowlist composite except the scroll containers, `Scrollbar`/
/// `CupertinoScrollbar` and `MenuAnchor`, whose Bevy counterparts (`scroll`,
/// `scrollbar`, `menu`) therefore stay non-claiming here.
///
/// `dialog` also stays non-claiming: the Flutter `Dialog` widgets are not
/// allowlisted composites, and only the picker-dialog type names claim, mapped
/// by the `date-picker`/`time-picker` rows. `gesture-detector` is excluded
/// too: the Flutter `GestureDetector` is plumbing (header lines 72-73).
///
/// The list is the composite allowlist at `parity_snapshot.dart:1736-1768`
/// mapped onto Bevy [`kind_for`] kinds. `badge` sits here (composite line
/// 1767) as well as in the semantics-only list, so a keyed badge claims like a
/// keyed Flutter `Badge` instead of only an unkeyed one.
pub(crate) fn is_claiming_composite_kind(kind: &str) -> bool {
    matches!(
        kind,
        "segmented-button"
            | "segmented-control"
            | "sliding-segmented-control"
            | "radio-group"
            | "tabbar"
            | "tab-bar"
            | "navigation"
            | "navigation-bar"
            | "navigation-rail"
            | "navigation-drawer"
            | "dropdown"
            | "expansion-tile"
            | "data-table"
            | "stepper"
            | "carouselview"
            | "date-picker"
            | "time-picker"
            | "timer-picker"
            | "cupertino-picker"
            | "sheet"
            | "bottomsheet"
            | "snackbar"
            | "material-banner"
            | "dismissible"
            | "badge"
    )
}

/// Whether `text` is nothing but icon-font glyphs (Unicode private use,
/// U+E000..=U+F8FF) and whitespace.
///
/// The Flutter emitter suppresses the equivalent `Icon`/`RichText` glyph
/// surfaces:
///
/// - a bare `RichText` is not a text leaf (`parity_snapshot.dart:1687-1690`);
/// - an icon-glyph label alone does not make a semantics node important
///   (lines 801-803);
/// - text normalization strips the private-use range (lines 1821-1829).
///
/// So a Bevy standalone glyph `Text` leaf (the gallery's icon placeholders)
/// has no Flutter counterpart node.
pub(crate) fn is_icon_glyph_only_text(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{e000}'..='\u{f8ff}').contains(&ch))
        && text
            .chars()
            .all(|ch| ('\u{e000}'..='\u{f8ff}').contains(&ch) || ch.is_whitespace())
}

/// The final kind of a standalone text leaf: the table result, except that a
/// keyed `node`-fallback leaf reports `text` (the Flutter `Text` kind).
///
/// An unkeyed `node`-fallback leaf stays in the differ's wildcard group, where
/// the rescue pass pairs it with the Flutter `Text` leaf by unique text instead
/// of by sibling ordinal.
///
/// Reporting `text` for unkeyed leaves was tried (WP-B3a) and reverted (WP-B3c
/// fallback): Flutter's partially-visible virtual-list rows become root-group
/// orphans in the differ (their invisible container drops out and the visible
/// rows reparent to the gallery root), and Bevy's virtual windows do not mount
/// those rows.
///
/// Ordinal pairing in the shared root text group then cascades field
/// mismatches across every later catalog text.
///
/// Keyed leaves are immune to that cascade: the differ aligns them by key
/// (keyed nodes never join an anonymous ordinal group, and a keyed parent's
/// alignment id is `key:<key>` regardless of kind), so the rename only fixes
/// their strict-kind comparison.
///
/// A `Text`-role meta already resolves to `text` in [`kind_for`]; every other
/// kind is preserved verbatim.
pub(crate) fn resolve_text_leaf_kind(base_kind: &str, is_text_leaf: bool, keyed: bool) -> String {
    if keyed && is_text_leaf && base_kind == "node" {
        return "text".to_owned();
    }
    base_kind.to_owned()
}

/// The picker kind a sole state-carrying child of a keyed wrapper contributes.
///
/// Returns `Some(("date-picker"/"timer-picker", child))` when exactly one
/// direct child carries a Cupertino date/timer picker state and that child is
/// not itself keyed.
///
/// The gallery keys a full-width sized box around each Cupertino picker while
/// the state lives on the picker child (`cupertino_extra.rs`
/// `spawn_keyed_sized_box`); on the Flutter side the key sits on the
/// `CupertinoDatePicker`/`CupertinoTimerPicker` widget itself, whose rect is
/// the box rect.
///
/// The collector therefore promotes the wrapper's kind to the child's (see
/// `collect_nodes`).
pub(crate) fn sole_picker_child_kind(
    entity: Entity,
    queries: &SnapshotQueries,
) -> Option<(&'static str, Entity)> {
    let children = queries.children.get(entity).ok()?;
    let mut found: Option<(&'static str, Entity)> = None;
    for child in children.iter().copied() {
        let kind = if queries.cupertino_date_pickers.contains(child) {
            Some("date-picker")
        } else if queries.cupertino_timer_pickers.contains(child) {
            Some("timer-picker")
        } else {
            None
        };
        let Some(kind) = kind else {
            continue;
        };
        if found.is_some() || queries.keys.contains(child) {
            return None;
        }
        found = Some((kind, child));
    }
    found
}

/// The Flutter gallery card kind for a keyed picker-card wrapper (see the
/// call site in [`kind_for`]): `Some` when exactly one direct child carries an
/// Md3 date/time picker state.
///
/// A range date selection reports the range card Flutter keys around its
/// range preview (`selection.dart:1426,1789`); single dates and times report
/// their eponymous cards (`selection.dart:1414-1420, 1644,1984`).
///
/// The differ folds the leading underscore away, so the Bevy spellings drop it
/// like every other folded kind.
pub(crate) fn keyed_picker_card_kind(
    entity: Entity,
    queries: &SnapshotQueries,
) -> Option<&'static str> {
    let children = queries.children.get(entity).ok()?;
    let mut found: Option<&'static str> = None;
    for child in children.iter().copied() {
        let kind = if queries.time_pickers.contains(child) {
            Some("selectiontimepickercard")
        } else if queries
            .date_pickers
            .get(child)
            .is_ok_and(|state| matches!(state.selection, Md3DatePickerSelection::Range(..)))
        {
            Some("selectiondaterangecard")
        } else if queries.date_pickers.contains(child) {
            Some("selectiondatepickercard")
        } else {
            None
        };
        let Some(kind) = kind else {
            continue;
        };
        if found.is_some() {
            return None;
        }
        found = Some(kind);
    }
    found
}

/// Bounded value payload by known state component (mirrors the
/// SemanticTracker families). First hit wins; unknown -> `null`.
pub(crate) fn value_for(
    entity: Entity,
    queries: &SnapshotQueries,
    meta: Option<&Md3A11yMeta>,
) -> Value {
    if let Ok(state) = queries.switches.get(entity) {
        return json!(state.checked);
    }
    if let Ok(state) = queries.cupertino_switches.get(entity) {
        return json!(state.value);
    }
    if let Ok(state) = queries.checkboxes.get(entity) {
        return match state.value {
            Md3CheckboxValue::Checked => json!(true),
            Md3CheckboxValue::Unchecked => json!(false),
            // The tri-state middle value (and future variants) have
            // no bool representation.
            _ => Value::Null,
        };
    }
    if let Ok(state) = queries.cupertino_checkboxes.get(entity) {
        return json!(state.value);
    }
    if queries.radios.contains(entity) {
        return radio_value(meta);
    }
    if let Ok(state) = queries.cupertino_radios.get(entity) {
        return json!(state.selected);
    }
    if let Ok(state) = queries.radio_groups.get(entity) {
        return state
            .selected_index
            .map_or(Value::Null, |index| json!(index));
    }
    if let Ok(state) = queries.sliders.get(entity) {
        return if state.kind.is_range() {
            json!([round4(state.value), round4(state.range_end)])
        } else {
            json!(round4(state.value))
        };
    }
    if let Ok(state) = queries.cupertino_sliders.get(entity) {
        return json!(round4(state.value));
    }
    if let Ok(state) = queries.text_fields.get(entity) {
        return json!(state.value);
    }
    if let Ok(state) = queries.cupertino_text_fields.get(entity) {
        return json!(state.value);
    }
    if let Ok(state) = queries.searches.get(entity) {
        return json!(state.query);
    }
    if let Ok(state) = queries.navigations.get(entity) {
        return json!(state.selected_index);
    }
    if let Ok(state) = queries.tabs.get(entity) {
        return json!(state.selected_index);
    }
    if let Ok(state) = queries.cupertino_tab_bars.get(entity) {
        return json!(state.current_index);
    }
    if let Ok(state) = queries.cupertino_segmented.get(entity) {
        return json!(state.selected_index);
    }
    if let Ok(state) = queries.cupertino_sliding.get(entity) {
        return json!(state.selected_index);
    }
    if let Ok(state) = queries.segmented_buttons.get(entity) {
        return json!(sorted_selection(&state.selected));
    }
    if let Ok(state) = queries.dropdowns.get(entity) {
        // Mirror Flutter's `_dropdownMenuLabel` (`parity_snapshot.dart`):
        // the internal controller text (the selected entry's label,
        // written back on selection), falling back to the selected
        // entry when the text is empty. Not `state.label`: since
        // WP-8/DD2 that is the floating label, so a Beta pick would
        // still snapshot-report the pre-pick value.
        if !state.text.is_empty() {
            return json!(state.text);
        }
        return state
            .selected_index
            .and_then(|index| state.items.get(index))
            .map_or(Value::Null, |item| json!(item.label));
    }
    if let Ok(state) = queries.carousels.get(entity) {
        return json!(state.active_index);
    }
    if let Ok(state) = queries.data_tables.get(entity) {
        return state
            .sort_column
            .map_or(Value::Null, |column| json!(column));
    }
    if let Ok(state) = queries.steppers.get(entity) {
        return json!(state.current_step);
    }
    // Switch/checkbox list-tile rows have no state component (the
    // value lives on the inner control, handled above); the row's
    // toggled a11y meta is the tile's `value` on the Flutter side.
    // A mixed/indeterminate toggle has no bool form and stays null.
    if let Some(meta) = meta
        && matches!(meta.role, Md3A11yRole::Switch | Md3A11yRole::Checkbox)
        && let Some(toggled) = toggled_bool(meta.toggled)
    {
        return json!(toggled);
    }
    // Keyed containers inside a radio-group subtree (the gallery's
    // inner Wrap/Column under each group, whose Bevy group state lives
    // on the outer entity) carry the group's selected index —
    // mirroring the Flutter emitter's keyed-stage branch, which
    // reports the ancestor `RadioGroup` index on keyed descendants.
    // Unkeyed descendants (radio rows) keep their own branches above.
    if queries.keys.contains(entity)
        && let Some(value) = ancestor_radio_group_value(entity, queries)
    {
        return value;
    }
    // Keyed carousel stage wrappers (the `sizedbox` kind in
    // `kind_for`): the Flutter emitter reports the carousel index
    // on the keyed stage container as well as on the
    // `CarouselView` itself (see the carousel notes in the
    // Flutter emitter header), so propagate the sole descendant's
    // index through the same bounded walk. Stepper wrappers do
    // not propagate: Flutter reports the step only on the
    // `Stepper` body node, and a wrapper value would mismatch
    // its null.
    if queries.keys.contains(entity)
        && let Some(index) = sole_descendant_value(entity, queries, 0, |child, queries| {
            queries
                .carousels
                .get(child)
                .ok()
                .map(|state| state.active_index)
        })
    {
        return json!(index);
    }
    // Foundation `SemanticsProperties` fallback: no Md3/Cupertino
    // widget stamps it today (state lives in the components above),
    // but a foundation `Semantics` slider/text annotation carries its
    // value there instead — consulted only when no state component
    // claimed the entity above.
    if let Ok(properties) = queries.semantics_props.get(entity) {
        if let Some(value) = properties.numeric_value.filter(|value| value.is_finite()) {
            return json!(round4(value as f32));
        }
        if let Some(value) = properties
            .value
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            return json!(value);
        }
    }
    if let Ok((view, _position)) = queries.scroll_views.get(entity) {
        return json!(round4(view.offset.y));
    }
    Value::Null
}

/// Selected bool for an Md3 radio: Flutter `Radio` reports
/// `groupValue == value`, and the Bevy spawn stamps that selection in
/// the toggled a11y meta (its `selected` flag stays `false`), so the
/// toggled bool wins and `selected` is only the no-toggle fallback.
pub(crate) fn radio_value(meta: Option<&Md3A11yMeta>) -> Value {
    match meta {
        Some(meta) => toggled_bool(meta.toggled)
            .map_or_else(|| json!(meta.selected), |toggled| json!(toggled)),
        None => Value::Null,
    }
}

/// Selected index of the nearest ancestor radio group, when the entity
/// sits inside a group subtree (bounded walk).
fn ancestor_radio_group_value(entity: Entity, queries: &SnapshotQueries) -> Option<Value> {
    let mut current = parent_of(entity, queries);
    for _ in 0..MAX_ANCESTORS {
        let node = current?;
        if let Ok(state) = queries.radio_groups.get(node) {
            return Some(
                state
                    .selected_index
                    .map_or(Value::Null, |index| json!(index)),
            );
        }
        current = parent_of(node, queries);
    }
    None
}

/// Whether `kind`'s interaction `selected` mirrors its checked state rather
/// than an a11y-selected flag.
///
/// The checkbox/switch/radio builders stamp `Md3InteractionState.selected =
/// checked` while deliberately keeping `Md3A11yMeta.selected = false` (the
/// checked state rides in `toggled`/`value`). This matches Flutter, whose
/// checkbox/switch/radio semantics never report `selected`.
///
/// Snapshot selected derivation must therefore not consult the interaction (or
/// the AccessKit node the Md3 sync overwrites from it) for these kinds; only
/// explicit meta/`SemanticsProperties` selected counts.
///
/// The list-tile row kinds keep the same guard as their embedded controls:
/// Flutter's switch/checkbox tiles report `selected = false` with the checked
/// state in `toggled`/`value`, exactly like the bare controls.
pub(crate) fn is_toggle_mirror_kind(kind: &str) -> bool {
    // The list-tile row kinds keep the same guard as their embedded
    // controls: Flutter's switch/checkbox tiles report
    // `selected = false` with the checked state in `toggled`/`value`,
    // exactly like the bare controls.
    matches!(
        kind,
        "checkbox"
            | "switch"
            | "radio"
            | "radiobutton"
            | "checkboxlisttile"
            | "switchlisttile"
            | "radiolisttile"
    )
}

/// Maps an AccessKit `Toggled` debug name onto the schema's `bool|null`.
///
/// The examples crate has no direct `accesskit` dependency (its `Cargo.toml`
/// is out of this change's ownership), so the foundation/Cupertino `checked`
/// values arriving via `SemanticsProperties`/`AccessibilityNode` are read
/// through their stable `Debug` variant names (`True`/`False`/`Mixed`).
///
/// `Mixed` and anything unknown have no bool form.
pub(crate) fn toggled_from_debug_name(name: &str) -> Option<bool> {
    match name {
        "True" => Some(true),
        "False" => Some(false),
        _ => None,
    }
}

/// MergeSemantics-style label: `own` first, then the descendant label
/// fragments in DFS order, single-space joined.
///
/// Fragments that are icon-glyph-only never merge (Flutter `Icon` glyphs are
/// not semantics content).
///
/// When `own` matches no fragment it is an accessible-name override (e.g. a
/// tab's "Overview Tab 1 of 3" against its painted "Overview" text) and wins
/// alone. When it matches a fragment (the common headline/title case) that
/// first occurrence is skipped so it is not announced twice, mirroring the
/// foundation merge sync's covered-ancestor rule.
pub(crate) fn merge_label_fragments(own: Option<String>, fragments: Vec<String>) -> Option<String> {
    let mut parts: Vec<String> = fragments
        .into_iter()
        .filter(|fragment| !fragment.is_empty() && !is_icon_glyph_only_text(fragment))
        .collect();
    let Some(own) = own else {
        if parts.is_empty() {
            return None;
        }
        let joined = parts.join(" ");
        return Some(joined.chars().take(MAX_TEXT_CHARS).collect());
    };
    let Some(position) = parts.iter().position(|fragment| *fragment == own) else {
        return Some(own);
    };
    parts.remove(position);
    let mut merged = Vec::with_capacity(parts.len() + 1);
    merged.push(own);
    merged.extend(parts);
    let joined = merged.join(" ");
    Some(joined.chars().take(MAX_TEXT_CHARS).collect())
}

/// Disabled flag carried by the kind's own state component (the same
/// components [`value_for`] already queries).
///
/// Cupertino controls have no `Md3A11yMeta`, so this (plus the
/// `AccessibilityNode` fallback in the collector) is where their disabled
/// state surfaces; Md3 states mirror the meta flag the builders stamp
/// alongside.
pub(crate) fn state_disabled(entity: Entity, queries: &SnapshotQueries) -> bool {
    queries
        .switches
        .get(entity)
        .is_ok_and(|state| state.disabled)
        || queries
            .cupertino_switches
            .get(entity)
            .is_ok_and(|state| state.disabled)
        || queries
            .checkboxes
            .get(entity)
            .is_ok_and(|state| state.disabled)
        || queries
            .cupertino_checkboxes
            .get(entity)
            .is_ok_and(|state| state.disabled)
        || queries
            .sliders
            .get(entity)
            .is_ok_and(|state| state.disabled)
        || queries
            .cupertino_sliders
            .get(entity)
            .is_ok_and(|state| state.disabled)
        || queries
            .cupertino_segmented
            .get(entity)
            .is_ok_and(|state| state.disabled)
}

/// Sorted copy of a segmented button's selected indices (the
/// component keeps them ascending, but the Flutter emitter sorts its
/// selected set explicitly; mirror that here).
pub(crate) fn sorted_selection(selected: &[usize]) -> Vec<usize> {
    let mut sorted = selected.to_vec();
    sorted.sort_unstable();
    sorted
}

/// The entity's own semantic label, first hit wins: `SemanticsProperties`
/// label, then the synced `AccessibilityNode` label, then `Md3A11yMeta` label.
///
/// This is the foundation merge sync's order, with the Md3 meta as the final
/// source the Md3 sync would have written onto the node. The result is
/// normalized, and empty is `None`.
pub(crate) fn semantic_label_of(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    let from_properties = queries
        .semantics_props
        .get(entity)
        .ok()
        .and_then(|properties| normalize_opt(properties.label.as_deref()));
    let from_node = queries
        .access_nodes
        .get(entity)
        .ok()
        .and_then(|node| normalize_opt(node.0.label()));
    let from_meta = queries
        .a11y
        .get(entity)
        .ok()
        .and_then(|meta| normalize_opt(meta.label.as_deref()));
    from_properties.or(from_node).or(from_meta)
}

/// Whether a descendant subtree never contributes text/label fragments.
///
/// That covers editable value texts and clear-button glyphs, tooltip surfaces
/// (separate overlay roots when shown), and hidden/`Display::None` subtrees.
/// The latter are never painted, and Flutter's element tree likewise omits
/// them (for example a collapsed expansion body's rows or a closed dialog
/// surface).
pub(crate) fn is_pruned_descendant(entity: Entity, queries: &SnapshotQueries) -> bool {
    is_pruned_text_fragment(entity, queries)
        || queries.tooltip_surfaces.contains(entity)
        || queries
            .visibility
            .get(entity)
            .is_ok_and(|visibility| matches!(*visibility, Visibility::Hidden))
        || queries
            .nodes
            .get(entity)
            .is_ok_and(|(node, _, _)| node.display == Display::None)
}

/// Whether the entity or a bounded-depth descendant carries painted text that
/// is not icon-glyph-only (and not pruned).
///
/// Used to tell text buttons (visible label text) from icon-only buttons (a
/// glyph `Text` at most) without treating a meta label alone as content.
pub(crate) fn subtree_has_visible_text(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
) -> bool {
    let own_visible = !is_pruned_text_fragment(entity, queries)
        && queries
            .texts
            .get(entity)
            .ok()
            .and_then(|text| normalize_text(&text.0))
            .is_some_and(|text| !is_icon_glyph_only_text(&text));
    if own_visible || depth == 0 {
        return own_visible;
    }
    let Ok(children) = queries.children.get(entity) else {
        return false;
    };
    children.iter().copied().any(|child| {
        !is_pruned_descendant(child, queries) && subtree_has_visible_text(child, queries, depth - 1)
    })
}

/// Whether `entity` is an icon-only button: it resolves to the `button` kind
/// but its subtree carries no visible (non-glyph) text.
///
/// Icon-only buttons own their semantics in Flutter (the snackbar close
/// button's `Close` label announces itself, never the carrier), so they are
/// excluded from carrier label merges. Text buttons contribute their label
/// like any labelled descendant.
fn is_icon_only_button(entity: Entity, queries: &SnapshotQueries) -> bool {
    kind_for(entity, queries, queries.a11y.get(entity).ok()) == "button"
        && !subtree_has_visible_text(entity, queries, MAX_TEXT_DEPTH)
}

/// Cover state for [`collect_label_fragments`]: what an ancestor in
/// scope has already announced, so descendant fragments join in DFS
/// order without re-announcing the same content.
#[derive(Debug, Clone)]
pub(crate) enum LabelCover {
    /// No labelled descendant in scope: every painted text
    /// contributes a fragment.
    Open,
    /// Inside a labelled descendant whose label has not been emitted yet.
    ///
    /// The first painted text equal to the label emits it in place (its DFS
    /// position); distinct sibling texts (leading bullet, subtitle) keep their
    /// order around it. If no painted text matches, the label is inserted at
    /// the subtree start as an accessible-name override.
    Pending(String),
    /// The covering label was already emitted (in place or as an
    /// override at the subtree start): a painted text equal to it
    /// is the same announcement and is skipped, distinct texts
    /// still contribute.
    Emitted(String),
    /// Below an already-pushed plain text: span fragments under it
    /// never re-announce (the pushed text is the whole content).
    Text,
}

/// Descendant label fragments for the MergeSemantics-style join, DFS in
/// hierarchy order (the foundation `sync_merged_semantics` walk).
///
/// A descendant's own semantic label takes the position of its matching
/// painted text (see [`LabelCover::Pending`]), and an accessible-name override
/// matching no painted text is inserted at that descendant's subtree start.
///
/// Plain texts below a labelled descendant that differ from its label (an
/// expansion header's subtitle under its title-only meta label) are distinct
/// content and merge in DFS order.
///
/// Icon-only buttons are pruned whole (their labels never merge into a
/// carrier), and a nested merge root is pruned at its already-merged label.
/// Editable/clear fragments, tooltip surfaces, hidden subtrees and
/// icon-glyph-only texts never contribute.
///
/// Returns the cover state for the caller's scope after this subtree (a
/// pending label fulfilled below becomes [`LabelCover::Emitted`]).
pub(crate) fn collect_label_fragments(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
    cover: LabelCover,
    fragments: &mut Vec<String>,
) -> LabelCover {
    if depth > MAX_TEXT_DEPTH || fragments.len() >= MAX_TEXT_FRAGMENTS {
        return cover;
    }
    let Ok(children) = queries.children.get(entity) else {
        return cover;
    };
    let mut cover = cover;
    for child in children.iter().copied() {
        if fragments.len() >= MAX_TEXT_FRAGMENTS {
            return cover;
        }
        if is_pruned_descendant(child, queries) || is_icon_only_button(child, queries) {
            continue;
        }
        if let Some(label) = semantic_label_of(child, queries) {
            if queries.merge_roots.contains(child) {
                // Already-merged label: prune at it (its subtree is
                // the same announcement), unless the covering label
                // already emitted this exact label.
                let already_emitted =
                    matches!(&cover, LabelCover::Emitted(emitted) if *emitted == label);
                if !already_emitted {
                    fragments.push(label.clone());
                }
                if matches!(&cover, LabelCover::Pending(pending) if *pending == label) {
                    cover = LabelCover::Emitted(label);
                }
                continue;
            }
            let same_as_cover = matches!(
                &cover,
                LabelCover::Pending(covering) | LabelCover::Emitted(covering)
                    if *covering == label
            );
            let start = fragments.len();
            let inner_cover = if same_as_cover {
                cover.clone()
            } else {
                LabelCover::Pending(label.clone())
            };
            let returned =
                collect_label_fragments(child, queries, depth + 1, inner_cover, fragments);
            let emitted = matches!(&returned, LabelCover::Emitted(e) if *e == label);
            if !emitted && fragments.len() < MAX_TEXT_FRAGMENTS {
                // Accessible-name override: no painted text in the
                // subtree carries this label, so it announces at
                // the descendant's position ahead of its fragments.
                fragments.insert(start, label.clone());
            }
            if same_as_cover && matches!(cover, LabelCover::Pending(_)) {
                cover = LabelCover::Emitted(label);
            }
            continue;
        }
        if queries.merge_roots.contains(child) {
            continue;
        }
        if let Ok(text) = queries.texts.get(child)
            && let Some(normalized) = normalize_text(&text.0)
        {
            if is_icon_glyph_only_text(&normalized) {
                // Icon glyphs are not semantics content; their span
                // children are glyphs too.
                let _returned =
                    collect_label_fragments(child, queries, depth + 1, LabelCover::Text, fragments);
                continue;
            }
            match &cover {
                LabelCover::Text => {
                    // Span under an already-pushed text: covered.
                    let _returned = collect_label_fragments(
                        child,
                        queries,
                        depth + 1,
                        LabelCover::Text,
                        fragments,
                    );
                }
                LabelCover::Pending(pending) if *pending == normalized => {
                    // The covering label's matching painted text:
                    // emit the label here, in DFS position.
                    fragments.push(normalized);
                    cover = LabelCover::Emitted(cover_pending_label(&cover));
                    let _returned = collect_label_fragments(
                        child,
                        queries,
                        depth + 1,
                        LabelCover::Text,
                        fragments,
                    );
                }
                LabelCover::Emitted(emitted) if *emitted == normalized => {
                    // Painted copy of the already-emitted covering
                    // label: the same announcement, skip it.
                    let _returned = collect_label_fragments(
                        child,
                        queries,
                        depth + 1,
                        LabelCover::Text,
                        fragments,
                    );
                }
                _ => {
                    fragments.push(normalized);
                    let _returned = collect_label_fragments(
                        child,
                        queries,
                        depth + 1,
                        LabelCover::Text,
                        fragments,
                    );
                }
            }
            continue;
        }
        cover = collect_label_fragments(child, queries, depth + 1, cover, fragments);
    }
    cover
}

/// The label carried by a [`LabelCover::Pending`] cover (the pending
/// arm only; other covers yield their label or empty so the helper
/// stays total for the match arm above).
fn cover_pending_label(cover: &LabelCover) -> String {
    match cover {
        LabelCover::Pending(label) | LabelCover::Emitted(label) => label.clone(),
        LabelCover::Open | LabelCover::Text => String::new(),
    }
}

/// Supporting-line texts of a dropdown root: painted texts outside the trigger
/// (field value, leading/suffix icons) and outside the attached menu.
///
/// The helper/error line is what the builder spawns as a direct root child.
/// The selected value never contributes (it rides in `value`), mirroring
/// Flutter's pruned `EditableText`.
fn collect_dropdown_support_texts(
    entity: Entity,
    menu: Entity,
    queries: &SnapshotQueries,
    depth: usize,
    parts: &mut Vec<String>,
) {
    if depth > MAX_TEXT_DEPTH {
        return;
    }
    let Ok(children) = queries.children.get(entity) else {
        return;
    };
    for child in children.iter().copied() {
        if child == menu || is_pruned_descendant(child, queries) {
            continue;
        }
        // The trigger subtree resolves to the `button` kind (its
        // meta role); the supporting line is a plain text.
        if kind_for(child, queries, queries.a11y.get(child).ok()) == "button" {
            continue;
        }
        if let Ok(text) = queries.texts.get(child)
            && let Some(normalized) = normalize_text(&text.0)
        {
            if !is_icon_glyph_only_text(&normalized) {
                parts.push(normalized);
            }
            continue;
        }
        collect_dropdown_support_texts(child, menu, queries, depth + 1, parts);
    }
}

/// The dropdown container join (see the module contract in
/// `mod.rs`): supporting-line fragments first, then every entry
/// label from the state component exactly once — open or closed.
pub(crate) fn dropdown_container_text(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    let state = queries.dropdowns.get(entity).ok()?;
    let mut support: Vec<String> = Vec::new();
    collect_dropdown_support_texts(entity, state.menu, queries, 0, &mut support);
    let item_labels: Vec<String> = state.items.iter().map(|item| item.label.clone()).collect();
    join_dropdown_text(support, &item_labels)
}

/// Pure join behind [`dropdown_container_text`]: normalized,
/// non-glyph fragments in order, single-space joined and capped
/// like every other node text; `None` when nothing contributes.
pub(crate) fn join_dropdown_text(support: Vec<String>, item_labels: &[String]) -> Option<String> {
    let mut parts: Vec<String> = support
        .into_iter()
        .filter(|part| !part.is_empty() && !is_icon_glyph_only_text(part))
        .collect();
    parts.extend(
        item_labels
            .iter()
            .filter_map(|label| normalize_text(label))
            .filter(|label| !is_icon_glyph_only_text(label)),
    );
    if parts.is_empty() {
        return None;
    }
    normalize_text(&parts.join(" ")).map(|text| text.chars().take(MAX_TEXT_CHARS).collect())
}

/// Whether a bounded-depth descendant carries the chevron marker
/// (the gallery's tappable Cupertino tile shape, see
/// `merge_carrier_label`).
pub(crate) fn has_chevron_descendant(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
) -> bool {
    if depth == 0 {
        return false;
    }
    let Ok(children) = queries.children.get(entity) else {
        return false;
    };
    children.iter().copied().any(|child| {
        queries.cupertino_tile_chevrons.contains(child)
            || has_chevron_descendant(child, queries, depth - 1)
    })
}

/// Merged label for a standalone text leaf inside a merge carrier.
///
/// Mirrors Flutter's leaf resolution walking up to the merged semantics
/// ancestor: the nearest `MergeSemanticsNode` ancestor (or a Cupertino
/// list-tile root that is tappable in Flutter terms) contributes its own label
/// plus its subtree's label fragments.
///
/// For a list tile, the `GestureDetector` semantics container merges
/// title+subtitle, so both text leaves carry the joined label.
///
/// The gallery's tappable subtitle tile is the chevron-trailing one; the
/// icon-trailing sibling tile reports own-text labels in Flutter, so the
/// chevron gates the merge.
pub(crate) fn merge_carrier_label(entity: Entity, queries: &SnapshotQueries) -> Option<String> {
    let mut current = parent_of(entity, queries);
    for _ in 0..16 {
        let node = current?;
        let is_carrier = queries.merge_roots.contains(node)
            || (queries.cupertino_list_tiles.contains(node)
                && has_chevron_descendant(node, queries, 4));
        if is_carrier {
            let own = semantic_label_of(node, queries);
            let mut fragments: Vec<String> = Vec::new();
            let _returned =
                collect_label_fragments(node, queries, 0, LabelCover::Open, &mut fragments);
            return merge_label_fragments(own, fragments);
        }
        current = parent_of(node, queries);
    }
    None
}

/// Whether a bounded-depth descendant resolves to the `button` kind
/// (used to recognise passthrough generic wrappers, see
/// `collect_nodes`).
pub(crate) fn has_button_descendant(
    entity: Entity,
    queries: &SnapshotQueries,
    depth: usize,
) -> bool {
    if depth == 0 {
        return false;
    }
    let Ok(children) = queries.children.get(entity) else {
        return false;
    };
    children.iter().copied().any(|child| {
        kind_for(child, queries, queries.a11y.get(child).ok()) == "button"
            || has_button_descendant(child, queries, depth - 1)
    })
}

/// Whether an entity carries no semantic content of its own: no
/// label and no flags on its Md3 meta or foundation properties.
pub(crate) fn has_no_semantic_content(entity: Entity, queries: &SnapshotQueries) -> bool {
    let meta_empty = queries.a11y.get(entity).map_or(true, |meta| {
        meta.label.is_none()
            && !meta.disabled
            && !meta.selected
            && meta.toggled.is_none()
            && meta.expanded.is_none()
    });
    let props_empty = queries
        .semantics_props
        .get(entity)
        .map_or(true, |properties| {
            properties.label.is_none()
                && !properties.is_disabled()
                && properties.selected != Some(true)
                && properties.checked.is_none()
                && properties.expanded.is_none()
        });
    meta_empty && props_empty
}
