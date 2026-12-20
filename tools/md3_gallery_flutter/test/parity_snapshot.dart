// Canonical object snapshot (`parity.snapshot/v1`) collection for the
// parity interaction driver.
//
// One snapshot document is written per scenario as `snapshot.json` next to
// the driver's `manifest.json`. The document is assembled over the
// scenario's phases; nodes are collected at the same settled point where
// the driver measures ROIs (after the action and the expectations), so a
// node describes the post-action state both backends should agree on.
//
// Schema (all keys are always present; absence of a value is `null`):
//   {"schema":"parity.snapshot/v1","backend":"flutter","suite":str,
//    "scenario":str,"section":str|null,
//    "viewport":{"width":1280,"height":900,"device_pixel_ratio":1},
//    "scroll_y":num,
//    "phases":[{"phase":str,"action":str,"nodes":[Node],
//               "callbacks":[{"event":str,"widget":str|null,"key":str|null,
//                              "value":any}]}]}
//   Node: {"key":str|null,"kind":str,"parent":int|null,
//          "rect":{"x":n,"y":n,"w":n,"h":n}|null,"visible":bool,
//          "text":str|null,
//          "a11y":{"label":str|null,"disabled":bool,"selected":bool,
//                  "toggled":bool|null,"expanded":bool|null},
//          "interaction":{"hovered":bool|null,"pressed":bool|null,
//                         "focused":bool|null,"dragged":bool|null},
//          "value":any|null,"bg":str|null,"fg":str|null,
//          "radius":number|[n,n,n,n]|null,"opacity":number|null}
//
// Rules that are part of this implementation (the schema itself carries
// no per-node provenance fields):
//   * Nodes are in DFS document order starting at the `MaterialApp`
//     element. Traversal is scoped to the `_GalleryPreview` subtree
//     (plus the path from the root down to it, so the keyed gallery
//     root stays the shared ancestor) and to `Overlay` subtrees
//     (dialogs/menus/tooltips), mirroring the Bevy collector: the
//     header/control-bar chrome above the preview is gallery furniture,
//     not parity surface. `parent` is the index of the nearest
//     snapshot-node ancestor, or null.
//   * Geometric numbers (rect, scroll_y, viewport) are rounded to 2dp.
//     Slider-style values are rounded to 4dp (see `_valueOf`).
//   * Text is normalized (trim + collapse whitespace, icon-font
//     private-use glyphs dropped); empty becomes null.
//   * Colours are "#RRGGBBAA" uppercase sRGB, or null.
//   * Skipped phases (e.g. Cupertino targets the showcase cannot mount)
//     still emit a phase entry with `nodes: []` and `callbacks: []`;
//     the schema has no "skipped" field to record the reason in.
//   * `interaction.pressed` and `interaction.dragged` are always null:
//     snapshots are post-action (post-release) states, so no widget is
//     pressed or being dragged at collection time, and inventing a
//     value would be worse than reporting "unknown".
//   * `a11y.toggled` mapping: checked (CheckedState.isTrue) -> true,
//     unchecked (isFalse, only when a checked state exists at all) ->
//     false, mixed -> null, no checked state -> fall back to the
//     `isToggled` tristate, otherwise null. The widget-level tristate
//     (e.g. a null-valued Checkbox) stays in `value`, not here.
//
// Node predicate (an element becomes a snapshot node iff any holds):
//   1. Its widget key is a `ValueKey<String>` (the parity keys shared
//      with the Rust gallery). Keyed nodes are never suppressed by any
//      rule below (claiming, plumbing or semantics), mirroring Bevy's
//      `keys.contains(entity)` disjunct.
//   2. Its widget type is in the interactive allowlist implemented by
//      `_allowlistCategory`. Leaf widgets (buttons, switches, sliders,
//      text fields, tabs, list tiles, chips, ...) are the interactive
//      surfaces; composite widgets (tab bars, navigation bars/rails,
//      segmented buttons, scrollables, pickers, tables, steppers, ...)
//      are containers whose children carry the per-item state. `Text`
//      is a text-bearing leaf (a bare `RichText` surfaces only via a
//      `Text` ancestor or its own semantics, so icon-glyph RichTexts
//      do not become empty nodes). Deliberately excluded:
//      `Tooltip` (a trigger wrapper; the trigger child carries the
//      semantics), `InkWell` (internal ripple surface of buttons),
//      `GestureDetector`/`MouseRegion`/`Builder` (framework plumbing
//      present hundreds of times per page; keyed instances still
//      qualify via rule 1), `Icon` (glyph only) and `EditableText`
//      inside a text field (implementation detail of the field widget,
//      which is the snapshot node and carries the controller text).
//      Private subclasses of allowlisted widgets (e.g.
//      `_IconButtonM3 extends IconButton`) are suppressed under a
//      snapshot ancestor for the same reason, as is the internal
//      `Scrollable` inside a public scroll container
//      (`SingleChildScrollView`, `ListView`, ...).
//   3. It has semantics: the element is a render-object element whose
//      `renderObject.debugSemantics` node is accessibility-important
//      (not merged into a parent, not route-scoping, and carrying
//      content, a meaningful flag, or an action — mirroring
//      `SemanticsController._isImportantForAccessibility` in
//      flutter_test). `_ScrollSemantics` wrappers are excluded: they
//      are scroll plumbing and the enclosing `Scrollable` snapshot
//      node already reports the scroll offset in `value`. Private
//      framework widgets (`_IconButtonM3`, segment internals) are
//      also excluded here: they are the implementation of an
//      enclosing public widget and would duplicate its node.
//
// Claiming roots (symmetric with the Bevy predicate): on the Bevy
// side a widget root whose `kind_for` kind is neither `node` nor
// `scroll` claims its subtree — a standalone `Text` entity inside it
// is not a node and its text is carried on the claiming root
// (`node_text` descendant join). The Flutter mirror is type-based
// (independent of snapshot status, so a claiming widget family that
// is itself suppressed still claims): every allowlist leaf, every
// allowlist composite except the scroll containers (`Scrollable`,
// `SingleChildScrollView`, `ListView`, `GridView`,
// `CustomScrollView`, `PageView` — Bevy `scroll`, non-claiming) and
// except the scroll/anchor furniture that wraps content it does not
// own in the element tree (`Scrollbar`, `CupertinoScrollbar`,
// `MenuAnchor`), plus the picker dialog families and the gallery
// time-picker preview card (`TimePickerDialog`, `DatePickerDialog`,
// `_SelectionTimePickerCard` by type name) whose Bevy counterparts
// are the claiming `time-picker`/`date-picker` roots. A `Text`
// widget inside a claiming root does not become a node (keyed `Text`
// widgets still do, rule 1); outside claiming roots (preview
// scroller, plain scroll content, layout-demo `Wrap`/`Column`
// subtrees) standalone `Text` stays a text-leaf node, matching
// Bevy's `node` text leaves — section headings included. Claiming
// is monotonic down the subtree, exactly like Bevy's
// `inside_claiming`.
//
// Pure `MergeSemantics` wrappers: an unkeyed `MergeSemantics` that
// wraps an allowlisted leaf descendant (`Tab` in a tab bar, the
// segment `TextButton` in a segmented button, a `MenuItemButton` in
// a menu panel) is not a node — Bevy has no equivalent entity, and
// the leaf resolves the merged semantics itself (see below), so the
// wrapper only inserted a spurious alignment level. A
// `MergeSemantics` with no allowlisted leaf descendant is retained:
// there the wrapper is the only carrier of the merged label/flags
// (navigation-bar destinations, Cupertino dialog actions have no
// public leaf widget in the element tree), so suppressing it would
// lose the node entirely rather than deduplicate it.
//
// Internal plumbing of claiming composites is likewise not emitted,
// mirroring the internal-`Scrollable` and picker-column rules: the
// `SingleChildScrollView` tab strip inside a scrollable `TabBar`,
// the month `PageView`/`GridView` inside a `CalendarDatePicker`,
// the `CustomScrollView` sliver host inside a `CarouselView`, and
// the framework `RadioGroup` inside a Cupertino segmented control
// are implementation detail of their enclosing composite node.
//
// Round-2 internal plumbing (div5-n5; evidence from the I4 Bevy
// snapshots at `target/parity-i4/bevy`): non-keyed descendants that
// are the framework build of a single gallery-authored widget are
// not nodes when the Bevy side represents the enclosing widget as
// one claiming node whose text/label/value already carry the
// descendant's data (keyed descendants always stay, rule 1). The
// suppressed internals are also transparent to descendant-text
// collection, so the enclosing node's `text` keeps their labels:
//   * Everything inside a `DropdownMenu` (`MenuAnchor`, internal
//     `TextField`, suffix/leading `IconButton`s, entry
//     `MenuItemButton`s and their internal buttons): Bevy's keyed
//     `dropdown` node reports the supporting line plus every entry
//     label once in `text`/`label` (open or closed) and the
//     selection only in `value`; its `menu`/`menuitem` children are
//     zero-rect (differ-invisible) in the closed phases, and the
//     open-menu entries sit under the keyed dropdown node there too
//     (so the differ skips the container text/label while open).
//   * The internal button built by a `MenuItemButton` (same
//     rect/label): Bevy has a single `menuitem` node. Transparency
//     gives the `MenuItemButton` its label text, which is what
//     lets the differ rescue-pair panel menu items against
//     Bevy's `menuitem` nodes.
//   * Segment buttons inside a `SegmentedButton`: Bevy emits
//     only the `segmented-button` container (joined segment
//     labels in `text`, selected indices in `value`).
//   * Action buttons and the internal `Dismissible` inside
//     `SnackBar`/`MaterialBanner`: Bevy's `snackbar`/
//     `material-banner` text and label include the text-button
//     action labels ('Draft saved Undo', 'You are offline Retry');
//     the icon-only close button contributes nothing (its child is
//     an `Icon`, not a `Text`, and its `Close` semantics label is
//     suppressed with the plumbing). There are no separate Bevy
//     button nodes for them.
//   * The header `ListTile` inside an `ExpansionTile`, and the
//     internal `ListTile` + control (`Checkbox`/`Switch`/`Radio`)
//     inside `CheckboxListTile`/`SwitchListTile`/`RadioListTile`:
//     the tile is one gallery-authored widget; Bevy's tile node
//     carries the title text/label and the tile's `value` carries
//     the control state. (Round 2 supersedes round 1's decision
//     to keep the `Radio` inside a `RadioListTile`: in the I4
//     snapshots that control is an unmatched extra next to an
//     unmatched Bevy control node whose parent alignment differs
//     by the tile-kind alias, and suppressing it loses no label
//     or value — both live on the tile node. If the differ or
//     the Bevy emitter later folds the `radiobutton` tile kind,
//     restoring the control is a one-line revert of this rule;
//     see the contract note at `_isInternalPlumbingContext`.)
//   * The internal `TextField` inside a `SearchBar` (the bar's
//     controller text is its `value`), the
//     previous/next-month `IconButton`s inside a
//     `CalendarDatePicker`, and the OK/Cancel buttons inside the
//     picker dialog families and gallery picker cards
//     (`TimePickerDialog`, `DatePickerDialog`,
//     `_SelectionTimePickerCard`, `_SelectionDatePickerCard`):
//     Bevy's single `search`/`date-picker`/`time-picker` node
//     absorbs them.
//   * Scroll hosts (`CupertinoScrollbar`/`Scrollbar`/
//     `SingleChildScrollView`/`ListView`/...) built inside
//     `CupertinoAlertDialog`/`CupertinoActionSheet` for content
//     overflow, like the TabBar strip above: Bevy emits only the
//     `alert-dialog`/`action-sheet` container. The dialogs'
//     `MergeSemantics` action wrappers are NOT suppressed (see
//     the retained-patterns note below).
//   * The `ListView` host inside a `Stepper` or
//     `NavigationDrawer` (the composite's own step/destination
//     list scroller): Bevy emits only the `stepper`/`navigation`
//     container there.
//   * Action buttons inside a gallery dialog stage
//     (`_ContainmentStage` whose key names a dialog): Bevy's
//     `dialog` node text includes the action labels
//     ('Close Save', 'Cancel Confirm').
//
// Deliberately NOT suppressed (kept; Bevy-side counterparts or
// no-claiming-ancestor evidence in the I4 snapshots):
//   * `MergeSemantics` wrappers under `NavigationBar`
//     destinations and `CupertinoDialogAction`s: Bevy emits no
//     destination/action nodes today, the wrapper is the only
//     semantics carrier, and the round-1 leaf-descendant test
//     (depth bound `_kMaxTextDepth`) correctly retains them —
//     there is no public leaf below a navigation destination.
//     The navigation container carries the destination labels
//     (joined `text`) and the selection (`value`), so if a
//     future Bevy emitter adds destination nodes these wrappers
//     become suppressible by the round-1 rule. Retained-pattern
//     classification for the coordinator (div5-n5): 60
//     navigation extras (5 bars x 3-5 destinations x phases) and
//     10 Cupertino dialog-action extras in the I4 report.
//   * Toolbar/top-app-bar `IconButton`s: Bevy emits `toolbar` +
//     per-button `button` nodes whose labels (menu/search/edit/
//     share) no Flutter claiming ancestor carries. They are
//     gallery content, not plumbing; the missing Flutter
//     `toolbar` container node is an allowlist question for the
//     coordinator/WP-N3 reconciliation, not a suppression.
//   * `ListView`/`Scrollbar` subject pairs in the
//     scrollbar-subject demos: Bevy emits `scroll`/`scrollbar`
//     counterparts, so the Flutter subject nodes stay.
//
// Semantics resolution for a11y/interaction extraction mirrors
// `SemanticsController.find` (flutter_test): start at
// `element.findRenderObject()`, take its `debugSemantics`, and walk up
// render-object parents while the node is null or merged into its
// parent. This is what makes a `Checkbox` report the merged label and
// checked flag owned by its `MergeSemantics` ancestor. Leaf and text
// nodes use that full resolution; composite and key-only container
// nodes only use semantics attached to their own render object (if
// any), so a `SegmentedButton` does not inherit its first segment's
// label/selected state (round 2 suppresses the segment buttons
// themselves as internal plumbing; see above).
//
// Claiming (semantics): a leaf/text/semantics-only snapshot node
// also "claims" its resolved semantics node id for its subtree.
// Descendants whose only qualification would be that same (merged)
// semantics node are suppressed — this keeps the merged node from
// reappearing as a `RichText` child of every button. Allowlist/key
// qualification is never suppressed by semantics claiming. (The
// control inside a `*ListTile` is suppressed by the round-2
// plumbing rule above, not by semantics claiming.) (The
// widget-family claiming roots described above are
// the stronger, Bevy-mirroring suppression for `Text` descendants:
// they apply whether or not the claiming ancestor resolved a
// semantics node at all.)
//
// Text/label derivation contract (div6-l1; mirrored verbatim in the
// Bevy emitter header `snapshot/mod.rs` — change both together):
//   * `text` is the painted descendant-`Text` join in DFS order
//     (normalized; icon-font PUA glyphs dropped). It never includes
//     editable values (those ride in `value`), unbuilt subtrees
//     (collapsed expansion bodies; placeholder hints stay in the
//     element tree and do join), or the non-visible slots of an
//     `IndexedStack` (the
//     painted slot only — see `_collectDescendantTexts`). Repeated
//     texts from distinct siblings are real content and are never
//     deduplicated (the multiple `Draft saved` snackbars under the
//     communication section each keep their own copy).
//   * `a11y.label` is the resolved semantics label (full resolution
//     for leaf/text nodes — Flutter's `MergeSemantics` join —
//     own-node only for composites/keyed containers). The differ
//     compares the *effective* label `label ?? text`, so a composite
//     with no own semantics label (dropdown, expansion tile,
//     snackbar) effectively labels by its container `text`, and
//     Bevy may either emit that join explicitly or leave it null.
//   * Dropdowns: `text` (and Bevy's explicit label) is the
//     supporting line (helper/error, when present) followed by
//     every entry label exactly once, open or closed; the selected
//     entry rides only in `value`. The element tree's duplicate
//     entry copies (invisible sizing menu + visible overlay menu)
//     never join twice.
//   * SnackBar/MaterialBanner: message plus text-button action
//     labels (`Draft saved Undo`); icon-only action buttons (the
//     close `IconButton`) contribute nothing — no `Text`, and their
//     semantics label does not merge into the carrier.
//   * ExpansionTile: leading/title/subtitle header texts plus the
//     body rows only while expanded (a collapsed body is not in the
//     element tree with `maintainState: false`, and its Bevy
//     `Display::None` counterpart is likewise pruned).
//   * Leaf buttons/tabs/list tiles (MergeSemantics): the label is
//     the merged descendant join in DFS order — a descendant's own
//     semantics label takes the position of its matching painted
//     text, distinct sibling texts (subtitle, leading) follow in
//     order, and an accessible-name override matching no painted
//     text wins alone. Icon-glyph-only fragments never merge.
//
// Field extraction tiers: `key`/`kind`/`rect`/`visible`/`text`/a11y/
// interaction are tier 1. `value` is tier 2 by widget type (bounded
// switch in `_valueOf`, including a few direct analogues of the
// specified cases: `Stepper.currentStep`, `TabBar` controller index,
// chip `selected`, radio-group value). `bg`/`fg`/`radius`/`opacity`
// are tier 2 and read only from the node's own widget (DecoratedBox/
// Container decoration, Material/Card colour, Text style colour,
// Opacity) — inherited theme values are not resolved. Anything not
// cheaply available on the element itself stays null rather than
// being guessed.
//
// `value` encodings mirror the Bevy emitter's `value_for` families
// (contract assumptions for the parallel Bevy-side work — if Bevy
// changes an encoding, change the matching branch here):
//   * Segmented buttons: selected *indices* (MD3: sorted index list
//     derived from segment order, not the raw segment values;
//     Cupertino segmented/sliding: the single selected index).
//     Bevy currently emits null for the MD3 button (its
//     `SegmentedButton.selected: Vec<usize>` is the same index list)
//     and the selected index for the Cupertino controls.
//   * Carousel: the leading item index. Read from the
//     `CarouselController` scroll pixels divided by the fixed
//     `itemExtent` (the gallery carousels all use fixed extents),
//     on both the `CarouselView` node and the keyed stage container
//     that wraps it (the key the Bevy carousel entity carries).
//     Weighted carousels (`itemExtent == null`) and reversed
//     carousels fall back to the stage's published semantics value
//     (`Item X of Y`) when present, and otherwise stay null: the
//     material_ui leading-item computation is private
//     (`_CarouselPosition.leadingItem`) and not reachable from the
//     element tree without private-member access.
//   * Data table: `sortColumnIndex` only. The direction
//     (`sortAscending`) is readable on the widget but Bevy's
//     `value_for` emits only the column, so it is intentionally not
//     encoded (would need a matching Bevy change first).
//   * Radio groups: the selected *index* among the group's radios
//     (Bevy `selected_index`), on the `RadioGroup` node and on a
//     keyed container directly under a `RadioGroup` (the keyed
//     `Wrap`/`Column` the gallery keys and Bevy's radio-group entity
//     carries). Raw `groupValue` is only a fallback when no
//     descendant radio matches it. Individual radios keep the
//     boolean encoding (Bevy radio `value` is its selected flag).
//   * Dropdowns: the selected entry *label* (Bevy dropdown `value`
//     is `Md3DropdownMenuState.label`). `DropdownMenu` labels come
//     from the internal text controller text mapped through
//     `dropdownMenuEntries` (falling back to the entry matching
//     `initialSelection` when the controller text is empty);
//     `DropdownButton` labels come from the matching item's child
//     text, falling back to the raw value when the child carries no
//     readable text. A dropdown with no selection stays null.
//   * Intentionally still null: `ExpansionTile` (no synchronous
//     expanded value on the widget; see `_valueOf`), weighted/
//     reversed carousels without a semantics value (above), and
//     every widget family with no `value_for` counterpart on the
//     Bevy side. One-sided nulls that remain (e.g. MD3 segmented
//     and switch-tile values, which Flutter reads but Bevy does not
//     emit yet) are Bevy-side gaps, not Flutter-side guesses.
//
// This file intentionally does not import the driver test (which has
// `main`); the small helpers it needs (rounding, scroll pixels,
// colour formatting) are reimplemented here in miniature.

import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui show CheckedState, Tristate;

// ignore: deprecated_member_use
import 'package:flutter/cupertino.dart';
import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

/// Schema identifier written at the top of every snapshot document.
const String paritySnapshotSchema = 'parity.snapshot/v1';

/// Backend tag for Flutter-produced snapshots.
const String paritySnapshotBackend = 'flutter';

/// Maximum element-edge depth searched below a node when looking
/// for descendant leaves/editable fields (the `MergeSemantics`
/// wrapper test and the `value` probes). Tab leaves sit ~26 levels
/// below their wrapper, so 40 stays well above wrapper depth.
const int _kMaxTextDepth = 40;

/// Maximum element-edge depth searched below a node when joining
/// descendant `Text` widgets into its `text` field. Deeper than
/// [_kMaxTextDepth] because framework-internal build chains nest
/// labels far below the public widget (a `DropdownMenu`'s internal
/// field and entry labels, a `MenuItemButton`'s label inside its
/// internal button, `SnackBar` action labels — all past depth 40;
/// round-2 suppressions made these internals transparent to this
/// walk, and 40 collected nothing through them). The piece cap
/// below still bounds whole-subtree walks from large containers.
const int _kMaxTextCollectDepth = 160;

/// Maximum number of descendant text pieces joined into one node's
/// `text` field (keeps container nodes from embedding the whole page).
const int _kMaxTextPieces = 48;

/// Collects the snapshot nodes for one settled phase.
///
/// [root] is the `MaterialApp` element; traversal is depth-first over
/// `visitChildren`, which includes `Overlay` entries. [lastPointerPosition]
/// is the driver's last pointer position, or null when no pointer has
/// moved yet (then `interaction.hovered` is null for every node).
List<Map<String, dynamic>> collectParitySnapshotNodes({
  required Element root,
  required Size viewportSize,
  Offset? lastPointerPosition,
}) {
  return _ParitySnapshotCollector(
    viewportSize: viewportSize,
    lastPointerPosition: lastPointerPosition,
  ).collect(root);
}

/// Builds one phase entry of a snapshot document.
Map<String, dynamic> buildParitySnapshotPhase({
  required String phase,
  required String action,
  required List<Map<String, dynamic>> nodes,
  required List<Map<String, dynamic>> callbacks,
}) {
  return <String, dynamic>{
    'phase': phase,
    'action': action,
    'nodes': nodes,
    'callbacks': callbacks,
  };
}

/// Builds the top-level `parity.snapshot/v1` document.
Map<String, dynamic> buildParitySnapshotDocument({
  required String suite,
  required String scenario,
  required String? section,
  required Size viewportSize,
  required double devicePixelRatio,
  required double scrollY,
  required List<Map<String, dynamic>> phases,
}) {
  return <String, dynamic>{
    'schema': paritySnapshotSchema,
    'backend': paritySnapshotBackend,
    'suite': suite,
    'scenario': scenario,
    'section': section,
    'viewport': <String, dynamic>{
      'width': _wholeNumber(viewportSize.width),
      'height': _wholeNumber(viewportSize.height),
      'device_pixel_ratio': _wholeNumber(devicePixelRatio),
    },
    'scroll_y': _round2(scrollY),
    'phases': phases,
  };
}

/// Writes [document] as indented JSON to [path] (next to manifest.json).
void writeParitySnapshot(String path, Map<String, dynamic> document) {
  File(path)
      .writeAsStringSync(const JsonEncoder.withIndent('  ').convert(document));
}

/// Maps the driver's expectation-verified callback events for one phase
/// to snapshot callbacks.
///
/// [phaseCallbackEvents] is the manifest-shaped slice appended for this
/// phase (each entry has `event`/`value`/`phase`/`raw`); events are in
/// expectation order. [rawExpectations] and [entries] are the parallel
/// lists the driver evaluated for the phase ('passed' flags in
/// `entries`); the k-th passed expectation with a `callback` name owns
/// the k-th event, which is how the event's `key` is recovered from the
/// expectation's target map (`target['key']`, else null). `widget` is
/// always null: manifest events do not carry a widget name, and the
/// shared schema mapping for this backend fixes it to null. Leftover
/// events that cannot be aligned (should not happen) are appended
/// with a null key rather than dropped.
List<Map<String, dynamic>> paritySnapshotCallbacksForPhase({
  required List<Map<String, dynamic>> phaseCallbackEvents,
  required List<dynamic> rawExpectations,
  required List<Map<String, dynamic>> entries,
}) {
  final List<Map<String, dynamic>> mapped = <Map<String, dynamic>>[];
  var cursor = 0;

  String? keyOfTarget(Map<String, dynamic> expectation) {
    final dynamic target = expectation['target'];
    if (target is Map) {
      final dynamic key = target['key'];
      if (key is String) {
        return key;
      }
    }
    return null;
  }

  for (var index = 0; index < rawExpectations.length; index++) {
    if (cursor >= phaseCallbackEvents.length) {
      break;
    }
    final dynamic raw = rawExpectations[index];
    if (raw is! Map) {
      continue;
    }
    final Map<String, dynamic> expectation = raw.cast<String, dynamic>();
    final dynamic callback = expectation['callback'];
    if (callback is! String || callback.isEmpty) {
      continue;
    }
    if (index >= entries.length || entries[index]['passed'] != true) {
      continue;
    }
    final Map<String, dynamic> event = phaseCallbackEvents[cursor++];
    mapped.add(<String, dynamic>{
      'event': '${event['event']}',
      'widget': null,
      'key': keyOfTarget(expectation),
      'value': _jsonSafe(event['value']),
    });
  }
  while (cursor < phaseCallbackEvents.length) {
    final Map<String, dynamic> event = phaseCallbackEvents[cursor++];
    mapped.add(<String, dynamic>{
      'event': '${event['event']}',
      'widget': null,
      'key': null,
      'value': _jsonSafe(event['value']),
    });
  }
  return mapped;
}

// ---------------------------------------------------------------------------
// Collector
// ---------------------------------------------------------------------------

/// Allowlist categories. `leaf` widgets claim their resolved semantics
/// node; `composite` containers do not claim semantics (their children
/// stand alone), but most composites are widget-family claiming roots
/// for `Text` suppression (see `_isClaimingRoot`); `text` widgets are
/// suppressed under a claiming root or a semantics-claimed ancestor.
enum _Category { leaf, composite, text, none }

/// Semantics-derived a11y/interaction fields for one node.
class _SemanticsInfo {
  const _SemanticsInfo({
    this.label,
    this.disabled = false,
    this.selected = false,
    this.toggled,
    this.expanded,
    this.focused,
  });

  /// Defaults when no semantics node is present: not disabled, not
  /// selected, and unknown (null) toggled/expanded/focused — never
  /// invented values.
  static const _SemanticsInfo none = _SemanticsInfo();

  final String? label;
  final bool disabled;
  final bool selected;
  final bool? toggled;
  final bool? expanded;
  final bool? focused;
}

class _ParitySnapshotCollector {
  _ParitySnapshotCollector({
    required Size viewportSize,
    required this._lastPointerPosition,
  }) : _viewport = Offset.zero & viewportSize;

  final Rect _viewport;
  final Offset? _lastPointerPosition;
  final List<Map<String, dynamic>> _nodes = <Map<String, dynamic>>[];

  Element? _previewElement;
  List<Element> _previewPath = const <Element>[];

  List<Map<String, dynamic>> collect(Element root) {
    // Scope traversal to the preview subtree (see the file header):
    // find the `_GalleryPreview` element and remember the ancestor
    // path from [root] down to it. Overlay subtrees are exempt.
    final List<Element> path = <Element>[];
    bool found = false;
    void search(Element element) {
      if (found) {
        return;
      }
      path.add(element);
      if (element.widget.runtimeType.toString() == '_GalleryPreview') {
        found = true;
        return;
      }
      element.visitChildren(search);
      if (!found) {
        path.removeLast();
      }
    }

    search(root);
    if (found) {
      _previewElement = path.last;
      _previewPath = List<Element>.unmodifiable(path);
    }
    _visit(
      root,
      null,
      const <int>{},
      false,
      false,
      false,
      false,
      false,
      false,
      false,
      false,
      false,
    );
    return _nodes;
  }

  bool _onPreviewPath(Element element) =>
      _previewPath.any((Element candidate) => identical(candidate, element));

  /// DFS visit. [claimedSemanticsIds] are the semantics node ids
  /// claimed by snapshot-node ancestors in scope; [insideField] tracks
  /// text-field containers for the `EditableText` suppression,
  /// [insideScrollable] tracks public scroll containers for the
  /// internal `Scrollable` suppression, [insideClaiming] tracks
  /// Bevy-mirroring claiming roots for `Text` suppression, and
  /// [insideTabBar]/[insideCarousel]/[insideCupertinoSegmented]/
  /// [insideCalendarDatePicker] track internal-plumbing suppression
  /// for those composites (see the file header).
  void _visit(
    Element element,
    int? parentIndex,
    Set<int> claimedSemanticsIds,
    bool insideField,
    bool insideScrollable,
    bool inPreview,
    bool insidePicker,
    bool insideClaiming,
    bool insideTabBar,
    bool insideCarousel,
    bool insideCupertinoSegmented,
    bool insideCalendarDatePicker,
  ) {
    final bool effectiveInPreview =
        inPreview ||
        (_previewElement != null && identical(element, _previewElement));
    final Widget widget = element.widget;
    final String? key = _stringKey(widget);
    final _Category category = _allowlistCategory(widget);

    SemanticsNode? ownSemantics;
    if (element is RenderObjectElement) {
      ownSemantics = _debugSemanticsOf(element.renderObject);
    }
    final bool ownImportant =
        ownSemantics != null &&
        _isImportantSemantics(ownSemantics) &&
        !_isScrollSemanticsWrapper(widget);

    var isSnapshot = false;
    // `Semantics`/`IndexedSemantics` wrappers under a snapshot ancestor
    // only re-announce that ancestor's label/flags; the ancestor node
    // already carries them. The per-column `CupertinoPicker`s inside a
    // date/timer picker are likewise implementation detail of the
    // keyed picker root (the Bevy side has no per-column nodes).
    final String typeName = widget.runtimeType.toString();
    final bool isSemanticsWrapper =
        widget is Semantics || widget is IndexedSemantics;
    final bool isPickerColumn = typeName == 'CupertinoPicker' && insidePicker;
    // Wheel item texts inside a date/timer picker are the column
    // implementation detail (the Bevy picker root carries the joined
    // labels instead); suppress them like the columns themselves.
    final bool isPickerItemText = category == _Category.text && insidePicker;
    // A pure `MergeSemantics` wrapper around an allowlisted leaf
    // (`Tab`, segment `TextButton`, `MenuItemButton`, ...) only
    // duplicates that leaf: the leaf resolves the merged semantics
    // itself and Bevy has no wrapper entity. Keyed wrappers and
    // wrappers with no such leaf descendant (navigation
    // destinations, Cupertino dialog actions) are retained — there
    // the merge is the only semantics carrier.
    final bool isMergeWrapperAroundLeaf =
        key == null &&
        widget is MergeSemantics &&
        _hasAllowlistedLeafDescendant(element);
    // Internal plumbing widgets of a claiming composite (see the
    // file header): scroll hosts built by TabBar/CarouselView/
    // CalendarDatePicker and the framework RadioGroup built by the
    // Cupertino segmented controls.
    final bool isInternalPlumbing =
        key == null &&
        ((insideTabBar && widget is SingleChildScrollView) ||
            (insideCarousel && _isScrollContainerWidget(widget)) ||
            (insideCalendarDatePicker &&
                (widget is PageView || widget is GridView)) ||
            (insideCupertinoSegmented && widget is RadioGroup<dynamic>));
    // Round-2 plumbing (see the file header): framework builds of a
    // single gallery-authored widget under a claiming ancestor whose
    // Bevy counterpart is one node. Keyed nodes are never suppressed.
    final bool isSuppressedInternal =
        key == null && _isSuppressedInternalDescendant(element, widget);
    if ((isSemanticsWrapper && parentIndex != null) ||
        isPickerColumn ||
        isPickerItemText ||
        isMergeWrapperAroundLeaf ||
        isInternalPlumbing ||
        isSuppressedInternal) {
      isSnapshot = false;
    } else if (key != null) {
      isSnapshot = true;
    } else if (category == _Category.leaf) {
      // EditableText inside a flutter/material text field is the
      // field's implementation detail; the field node carries it.
      // Private leaf subclasses (`_IconButtonM3 extends IconButton`)
      // are likewise the implementation of an enclosing public
      // snapshot widget and would duplicate it (same rect/label), so
      // they are suppressed whenever a snapshot ancestor exists.
      isSnapshot =
          !(widget is EditableText && insideField) &&
          !(_isPrivateFrameworkWidget(widget) && parentIndex != null);
    } else if (category == _Category.composite) {
      // The internal Scrollable of a public scroll container is its
      // implementation detail (the container node reports the same
      // offset); a bare Scrollable outside one still qualifies.
      isSnapshot = !(widget is Scrollable && insideScrollable);
    } else if (category == _Category.text) {
      // Standalone text outside a claiming root becomes a node
      // (section headings, layout-demo labels, scroll content);
      // text inside a claiming root — or under a semantics-claimed
      // leaf (button label, tab label, list-tile title, ...) — is
      // already carried by that ancestor's text/label fields,
      // mirroring Bevy's `is_text_leaf` outside claiming roots.
      isSnapshot = !insideClaiming && claimedSemanticsIds.isEmpty;
    } else if (ownImportant &&
        !_isPrivateFrameworkWidget(widget) &&
        !claimedSemanticsIds.contains(ownSemantics.id) &&
        !(insideClaiming && widget is RichText)) {
      isSnapshot = true;
    }

    var childClaimed = claimedSemanticsIds;
    int? childParent = parentIndex;
    if (isSnapshot) {
      final SemanticsNode? resolved = _resolvedSemantics(
        element,
        category,
        ownSemantics,
        ownImportant,
      );
      final int index = _nodes.length;
      _nodes.add(
        _nodeOf(
          element: element,
          widget: widget,
          key: key,
          parentIndex: parentIndex,
          resolvedSemantics: resolved,
        ),
      );
      childParent = index;
      // Only leaf/text/semantics-only nodes claim their semantics
      // node (see the file header). Composite and key-only container
      // nodes never claim, so their children stay independent.
      final bool claims =
          category == _Category.leaf ||
          category == _Category.text ||
          (category == _Category.none && key == null);
      if (claims && resolved != null) {
        childClaimed = <int>{...claimedSemanticsIds, resolved.id};
      }
    }

    final bool childInsideField = insideField || _isFieldContainer(widget);
    final bool childInsideScrollable =
        insideScrollable || _isPublicScrollableContainer(widget);
    final bool childInsidePicker =
        insidePicker ||
        typeName == 'CupertinoDatePicker' ||
        typeName == 'CupertinoTimerPicker';
    // Claiming is type-based and monotonic (Bevy
    // `child_inside_claiming`), independent of whether this element
    // itself became a snapshot node.
    final bool childInsideClaiming =
        insideClaiming || _isClaimingRoot(widget, category, typeName);
    final bool childInsideTabBar = insideTabBar || widget is TabBar;
    final bool childInsideCarousel = insideCarousel || widget is CarouselView;
    final bool childInsideCupertinoSegmented =
        insideCupertinoSegmented ||
        widget is CupertinoSegmentedControl<dynamic> ||
        widget is CupertinoSlidingSegmentedControl<dynamic>;
    final bool childInsideCalendarDatePicker =
        insideCalendarDatePicker || widget is CalendarDatePicker;
    element.visitChildren((Element child) {
      // Preview scoping: on the path down to `_GalleryPreview` only the
      // next path element is descended into (plus `Overlay` subtrees,
      // which hold dialogs/menus/tooltips and are traversed fully).
      // Inside the preview everything is visited. Without a preview
      // element (fallback) nothing is pruned.
      if (_previewElement != null &&
          !effectiveInPreview &&
          child.widget.runtimeType.toString() != 'Overlay' &&
          !_onPreviewPath(child)) {
        return;
      }
      _visit(
        child,
        childParent,
        childClaimed,
        childInsideField,
        childInsideScrollable,
        effectiveInPreview,
        childInsidePicker,
        childInsideClaiming,
        childInsideTabBar,
        childInsideCarousel,
        childInsideCupertinoSegmented,
        childInsideCalendarDatePicker,
      );
    });
  }

  Map<String, dynamic> _nodeOf({
    required Element element,
    required Widget widget,
    required String? key,
    required int? parentIndex,
    required SemanticsNode? resolvedSemantics,
  }) {
    final _SemanticsInfo info = _semanticsInfoOf(resolvedSemantics);
    final _RectInfo rect = _rectInfoOf(element);
    final Offset? pointer = _lastPointerPosition;
    final bool? hovered = pointer == null || rect.rect == null
        ? null
        : rect.rect!.contains(pointer);
    return <String, dynamic>{
      'key': key,
      'kind': widget.runtimeType.toString(),
      'parent': parentIndex,
      'rect': rect.json,
      'visible':
          rect.rect != null &&
          _intersectsViewport(rect.rect!) &&
          !_hasInvisibleAncestor(element),
      'text': _textOf(element, widget),
      // pressed/dragged are structurally null: collection happens
      // after the action completes (post-release/post-drag).
      'a11y': <String, dynamic>{
        'label': info.label,
        'disabled': info.disabled,
        'selected': info.selected,
        'toggled': info.toggled,
        'expanded': info.expanded,
      },
      'interaction': <String, dynamic>{
        'hovered': hovered,
        'pressed': null,
        'focused': info.focused,
        'dragged': null,
      },
      'value': _valueOf(element, widget),
      'bg': _backgroundOf(widget),
      'fg': _foregroundOf(widget),
      'radius': _radiusOfWidget(widget),
      'opacity': widget is Opacity ? _round2(widget.opacity) : null,
    };
  }

  bool _intersectsViewport(Rect rect) => !rect.intersect(_viewport).isEmpty;

  /// Cheap ancestor check: an `Offstage` (offstage:true), a hidden
  /// `Visibility`, or a fully transparent `Opacity` ancestor hides the
  /// node. Everything else is approximated by attached+intersects.
  bool _hasInvisibleAncestor(Element element) {
    var hidden = false;
    element.visitAncestorElements((Element ancestor) {
      final Widget ancestorWidget = ancestor.widget;
      if (ancestorWidget is Offstage && ancestorWidget.offstage) {
        hidden = true;
        return false;
      }
      if (ancestorWidget is Visibility && !ancestorWidget.visible) {
        hidden = true;
        return false;
      }
      if (ancestorWidget is Opacity && ancestorWidget.opacity == 0) {
        hidden = true;
        return false;
      }
      return true;
    });
    return hidden;
  }

  /// Resolves the semantics node that owns [element]'s a11y data.
  ///
  /// Leaf/text/semantics-only nodes use the `SemanticsController.find`
  /// algorithm (representative render object, then walk up while the
  /// node is null or merged into its parent). Composite and key-only
  /// nodes only honour semantics on their own render object.
  SemanticsNode? _resolvedSemantics(
    Element element,
    _Category category,
    SemanticsNode? ownSemantics,
    bool ownImportant,
  ) {
    final bool fullResolution =
        category == _Category.leaf ||
        category == _Category.text ||
        (category == _Category.none && ownImportant);
    if (!fullResolution) {
      return ownSemantics;
    }
    try {
      RenderObject? renderObject = element.findRenderObject();
      SemanticsNode? result = _debugSemanticsOf(renderObject);
      while (renderObject != null &&
          (result == null || result.isMergedIntoParent)) {
        renderObject = renderObject.parent;
        result = _debugSemanticsOf(renderObject);
      }
      return result ?? ownSemantics;
    } on Object {
      return ownSemantics;
    }
  }

  SemanticsNode? _debugSemanticsOf(RenderObject? renderObject) {
    if (renderObject == null) {
      return null;
    }
    try {
      return renderObject.debugSemantics;
    } on Object {
      return null;
    }
  }

  /// Mirrors `SemanticsController._isImportantForAccessibility`:
  /// merged-into-parent and route-scoping nodes never count, and a
  /// node needs content, a meaningful flag, or an action.
  bool _isImportantSemantics(SemanticsNode node) {
    if (node.isMergedIntoParent) {
      return false;
    }
    try {
      final SemanticsData data = node.getSemanticsData();
      final SemanticsFlags flags = data.flagsCollection;
      if (flags.scopesRoute) {
        return false;
      }
      // Content is judged after text normalization: an icon glyph
      // (private-use codepoint) as the whole label does not make a
      // bare `Icon`'s RichText an accessibility-important node.
      final bool hasContent =
          _normalizeText(data.label) != null ||
          _normalizeText(data.hint) != null ||
          _normalizeText(data.value) != null ||
          _normalizeText(data.tooltip) != null;
      final bool hasFlag =
          flags.isChecked != ui.CheckedState.none ||
          flags.isToggled != ui.Tristate.none ||
          flags.isEnabled != ui.Tristate.none ||
          flags.isSelected != ui.Tristate.none ||
          flags.isExpanded != ui.Tristate.none ||
          flags.isFocused != ui.Tristate.none ||
          flags.isButton ||
          flags.isTextField ||
          flags.isSlider ||
          flags.isInMutuallyExclusiveGroup;
      return hasContent || hasFlag || data.actions != 0;
    } on Object {
      return false;
    }
  }

  bool _isScrollSemanticsWrapper(Widget widget) =>
      widget.runtimeType.toString() == '_ScrollSemantics';

  /// Private framework widgets (`_IconButtonM3`, segment internals,
  /// ...) are the implementation of an enclosing public widget. When
  /// such an element carries its own important semantics node it would
  /// duplicate the public widget's node (same rect, same label) under
  /// a kind name the other backend cannot produce, so semantics-only
  /// qualification skips it. Keyed/allowlisted qualification is not
  /// affected (those checks run earlier and never match privates).
  bool _isPrivateFrameworkWidget(Widget widget) =>
      widget.runtimeType.toString().startsWith('_');

  /// Whether [widget] is a Bevy-mirroring claiming root (see the file
  /// header): its subtree's `Text` widgets are carried by the root
  /// instead of becoming standalone text-leaf nodes. Type-based, so
  /// it also applies when the widget itself is not a snapshot node
  /// (suppressed plumbing, non-allowlisted picker dialogs).
  bool _isClaimingRoot(Widget widget, _Category category, String typeName) {
    if (typeName == 'TimePickerDialog' ||
        typeName == 'DatePickerDialog' ||
        typeName == '_SelectionTimePickerCard') {
      return true;
    }
    if (category == _Category.leaf) {
      return true;
    }
    if (category == _Category.composite) {
      // Scroll containers are Bevy `scroll` (non-claiming), and the
      // scrollbar/menu-anchor furniture wraps scrollable/trigger
      // content it does not own in the element tree.
      return !_isScrollContainerWidget(widget) &&
          widget is! Scrollbar &&
          widget is! CupertinoScrollbar &&
          widget is! MenuAnchor;
    }
    return false;
  }

  /// Round-2 internal plumbing (see the file header): whether
  /// [widget] at [element] is a non-keyed framework build of an
  /// enclosing gallery-authored widget whose Bevy counterpart is a
  /// single claiming node. Ancestor-based (element tree), guarded:
  /// any failure reports "not plumbing" and keeps the node.
  ///
  /// Contract assumptions for the parallel Bevy-emitter work
  /// (WP-N3): Bevy keeps absorbing these subtrees into the
  /// enclosing node (`dropdown`, `menuitem`, `segmented-button`,
  /// `snackbar`/`material-banner`, `expansion-tile`, tile
  /// checkbox/switch/radiobutton, `search`, `date-picker`,
  /// `time-picker`, `alert-dialog`/`action-sheet`, `stepper`,
  /// `navigation`, `dialog`). If Bevy starts emitting separate
  /// visible nodes for any of them (e.g. navigation destinations
  /// or tile-kind aliases folding in the differ), the matching
  /// branch here must be reverted in the same change.
  bool _isSuppressedInternalDescendant(Element element, Widget widget) {
    try {
      var found = false;
      element.visitAncestorElements((Element ancestor) {
        if (_isInternalPlumbingContext(ancestor.widget, widget)) {
          found = true;
          return false;
        }
        return true;
      });
      return found;
    } on Object {
      return false;
    }
  }

  /// One ancestor/descendant pair of the round-2 plumbing rules
  /// (see the file header for the per-pattern Bevy evidence).
  bool _isInternalPlumbingContext(Widget ancestor, Widget widget) {
    // Everything inside a DropdownMenu is its internal build
    // (anchor, field, icon buttons, closed/open entry buttons).
    if (ancestor is DropdownMenu<dynamic>) {
      return true;
    }
    // The button a MenuItemButton builds internally (same
    // rect/label) duplicates the public menu item node.
    if (ancestor is MenuItemButton &&
        widget is! MenuItemButton &&
        _isButtonLeafWidget(widget)) {
      return true;
    }
    // Segment buttons are SegmentedButton's internal build; Bevy
    // emits only the segmented-button container.
    if (ancestor is SegmentedButton<dynamic> && _isButtonLeafWidget(widget)) {
      return true;
    }
    // SnackBar/MaterialBanner actions (and SnackBar's internal
    // Dismissible wrapper) are absorbed into Bevy's snackbar/
    // material-banner node, whose text/label include the action
    // labels. A standalone Dismissible keeps its node.
    if ((ancestor is SnackBar || ancestor is MaterialBanner) &&
        _isButtonLeafWidget(widget)) {
      return true;
    }
    if (ancestor is SnackBar && widget is Dismissible) {
      return true;
    }
    // ExpansionTile's header ListTile is its internal build.
    if (ancestor is ExpansionTile && widget is ListTile) {
      return true;
    }
    // *ListTile builds an internal ListTile plus its control; the
    // tile node carries the title text/label and the value.
    if ((ancestor is CheckboxListTile ||
            ancestor is SwitchListTile ||
            ancestor is RadioListTile<dynamic>) &&
        (widget is ListTile ||
            widget is Checkbox ||
            widget is Switch ||
            widget is Radio<dynamic>)) {
      return true;
    }
    // SearchBar's internal field duplicates the bar node (value is
    // the controller text).
    if (ancestor is SearchBar &&
        (widget is TextField || widget is TextFormField)) {
      return true;
    }
    // CalendarDatePicker's month navigation buttons are absorbed
    // into Bevy's date-picker node.
    if (ancestor is CalendarDatePicker && widget is IconButton) {
      return true;
    }
    // OK/Cancel buttons of the picker dialog families and the
    // gallery picker preview cards (type-name families, mirroring
    // `_isClaimingRoot`).
    final String ancestorType = ancestor.runtimeType.toString();
    if ((ancestorType == 'TimePickerDialog' ||
            ancestorType == 'DatePickerDialog' ||
            ancestorType == '_SelectionTimePickerCard' ||
            ancestorType == '_SelectionDatePickerCard') &&
        _isButtonLeafWidget(widget)) {
      return true;
    }
    // Overflow scroll hosts built inside Cupertino dialogs are
    // framework plumbing of the alert-dialog/action-sheet node.
    if ((ancestor is CupertinoAlertDialog ||
            ancestor is CupertinoActionSheet) &&
        _isScrollHostWidget(widget)) {
      return true;
    }
    // The step/destination list scroller a Stepper or
    // NavigationDrawer builds internally.
    if ((ancestor is Stepper || ancestor is NavigationDrawer) &&
        widget is ListView) {
      return true;
    }
    // Action buttons of a gallery dialog stage: Bevy's dialog
    // node text includes their labels.
    if (ancestorType == '_ContainmentStage' &&
        (_stringKey(ancestor)?.contains('dialog') ?? false) &&
        _isButtonLeafWidget(widget)) {
      return true;
    }
    return false;
  }

  /// Public button surfaces built internally by another widget.
  bool _isButtonLeafWidget(Widget widget) =>
      widget is ButtonStyleButton ||
      widget is IconButton ||
      widget is FloatingActionButton ||
      widget is CupertinoButton;

  /// Scroll hosts a composite builds for its own overflow content.
  bool _isScrollHostWidget(Widget widget) =>
      widget is CupertinoScrollbar ||
      widget is Scrollbar ||
      widget is SingleChildScrollView ||
      widget is CustomScrollView ||
      widget is ListView ||
      widget is GridView ||
      widget is PageView;

  /// Bounded DFS below [element] for a public allowlisted leaf
  /// widget (`Tab`, `TextButton`, `MenuItemButton`, ...). Used to
  /// recognise a pure `MergeSemantics` wrapper around such a leaf.
  /// Guarded: any failure reports "no leaf" and keeps the wrapper.
  bool _hasAllowlistedLeafDescendant(Element element) {
    try {
      var found = false;
      void search(Element current, int depthRemaining) {
        if (found || depthRemaining < 0) {
          return;
        }
        current.visitChildren((Element child) {
          if (found) {
            return;
          }
          final Widget childWidget = child.widget;
          if (_allowlistCategory(childWidget) == _Category.leaf &&
              childWidget is! EditableText &&
              !_isPrivateFrameworkWidget(childWidget)) {
            found = true;
            return;
          }
          search(child, depthRemaining - 1);
        });
      }

      // Tab leaves sit ~26 element levels below their
      // `MergeSemantics` (InkWell/Focus/Semantics/GestureDetector/
      // _TabStyle plumbing first), so the bound stays at
      // `_kMaxTextDepth` — deliberately shallower than the
      // descendant-text collection depth (which must reach through
      // internal build chains to labels): a deeper leaf search
      // could find incidental leaves under wrappers that must be
      // retained (navigation destinations, dialog actions).
      search(element, _kMaxTextDepth);
      return found;
    } on Object {
      return false;
    }
  }

  _SemanticsInfo _semanticsInfoOf(SemanticsNode? node) {
    if (node == null) {
      return _SemanticsInfo.none;
    }
    try {
      final SemanticsData data = node.getSemanticsData();
      final SemanticsFlags flags = data.flagsCollection;
      final String? label =
          _normalizeText(data.label) ??
          _normalizeText(data.hint) ??
          _normalizeText(data.tooltip);
      bool? toggled;
      if (flags.isChecked == ui.CheckedState.isTrue) {
        toggled = true;
      } else if (flags.isChecked == ui.CheckedState.isFalse) {
        toggled = false;
      } else if (flags.isChecked == ui.CheckedState.mixed) {
        toggled = null;
      } else if (flags.isToggled == ui.Tristate.isTrue) {
        toggled = true;
      } else if (flags.isToggled == ui.Tristate.isFalse) {
        toggled = false;
      }
      return _SemanticsInfo(
        label: label,
        disabled: flags.isEnabled == ui.Tristate.isFalse,
        selected: flags.isSelected == ui.Tristate.isTrue,
        toggled: toggled,
        expanded: flags.isExpanded == ui.Tristate.none
            ? null
            : flags.isExpanded == ui.Tristate.isTrue,
        focused: flags.isFocused == ui.Tristate.none
            ? null
            : flags.isFocused == ui.Tristate.isTrue,
      );
    } on Object {
      return _SemanticsInfo.none;
    }
  }

  _RectInfo _rectInfoOf(Element element) {
    RenderObject? renderObject;
    try {
      renderObject = element.findRenderObject();
    } on Object {
      return const _RectInfo(null, null);
    }
    if (renderObject is! RenderBox || !renderObject.attached) {
      return const _RectInfo(null, null);
    }
    try {
      final Offset origin = renderObject.localToGlobal(Offset.zero);
      final Size size = renderObject.size;
      final Rect rect = Rect.fromLTWH(
        origin.dx,
        origin.dy,
        size.width,
        size.height,
      );
      return _RectInfo(rect, <String, dynamic>{
        'x': _round2(rect.left),
        'y': _round2(rect.top),
        'w': _round2(rect.width),
        'h': _round2(rect.height),
      });
    } on Object {
      return const _RectInfo(null, null);
    }
  }

  String? _textOf(Element element, Widget widget) {
    if (widget is Text) {
      return _normalizeText(
        widget.data ?? widget.textSpan?.toPlainText() ?? '',
      );
    }
    if (widget is RichText) {
      return _normalizeText(widget.text.toPlainText());
    }
    if (widget is EditableText) {
      // The controller text is reported in `value`, not duplicated here.
      return null;
    }
    final List<String> pieces = <String>[];
    if (widget is DropdownMenu<dynamic>) {
      // Dropdown container text is widget-derived, not element-tree
      // derived (see the text/label contract in the file header):
      // the supporting line(s) come from the field decoration in DFS
      // order, then every entry label once. The entry `MenuItemButton`
      // subtrees are pruned during the walk because the element tree
      // holds each entry twice when the menu is open (the invisible
      // sizing menu in `_DropdownMenuBody` plus the visible overlay
      // menu) and once when closed (sizing menu only); the selected
      // value stays in `value` (its `EditableText` is pruned anyway).
      _collectDescendantTexts(
        element,
        _kMaxTextCollectDepth,
        pieces,
        insideDropdownMenu: true,
      );
      for (final dynamic entry in widget.dropdownMenuEntries) {
        final String? piece = entry.labelWidget != null
            ? (_widgetText(entry.labelWidget as Widget) ??
                  _normalizeText('${entry.label}'))
            : _normalizeText('${entry.label}');
        if (piece != null) {
          pieces.add(piece);
        }
      }
    } else {
      _collectDescendantTexts(element, _kMaxTextCollectDepth, pieces);
    }
    if (pieces.isEmpty) {
      return null;
    }
    return _normalizeText(pieces.join(' '));
  }

  /// Joins descendant `Text` widgets (bounded depth/pieces), pruning
  /// nested leaf snapshot widgets (a nested button owns its label) and
  /// editable text (reported through `value` instead). Composite and
  /// key-only containers are transparent to the search.
  ///
  /// `IndexedStack` subtrees contribute only their visible slot
  /// ([keepIndexedSlot] carries the stack's index down to the private
  /// `_RawIndexedStack` element, whose children are the slots):
  /// framework code such as `CupertinoSlidingSegmentedControl`'s
  /// `_Segment` mounts the same child twice in an `IndexedStack` (the
  /// painted child plus a sizing proxy), and the painted tree — like
  /// the semantics tree — holds only the visible slot, so collecting
  /// every slot would duplicate each segment label. Sibling slots
  /// under one container (repeated snackbars/banners) are unaffected:
  /// they are not stack slots and are never deduplicated.
  ///
  /// With [insideDropdownMenu] every `MenuItemButton` subtree is
  /// pruned (see the `DropdownMenu` branch in `_textOf`).
  void _collectDescendantTexts(
    Element element,
    int depthRemaining,
    List<String> pieces, {
    int? keepIndexedSlot,
    bool insideDropdownMenu = false,
  }) {
    if (depthRemaining < 0 || pieces.length >= _kMaxTextPieces) {
      return;
    }
    // The slot filter is consumed here: descend only into the visible
    // slot of the stack whose index [keepIndexedSlot] carries.
    if (keepIndexedSlot != null &&
        element.widget.runtimeType.toString() == '_RawIndexedStack') {
      var slot = 0;
      element.visitChildren((Element child) {
        final int currentSlot = slot++;
        if (currentSlot != keepIndexedSlot) {
          return;
        }
        _collectDescendantTexts(
          child,
          depthRemaining - 1,
          pieces,
          keepIndexedSlot: null,
          insideDropdownMenu: insideDropdownMenu,
        );
      });
      return;
    }
    element.visitChildren((Element child) {
      if (pieces.length >= _kMaxTextPieces) {
        return;
      }
      final Widget childWidget = child.widget;
      if (childWidget is Text) {
        final String? piece = _normalizeText(
          childWidget.data ?? childWidget.textSpan?.toPlainText() ?? '',
        );
        if (piece != null) {
          pieces.add(piece);
        }
        return;
      }
      if (childWidget is RichText) {
        final String? piece = _normalizeText(childWidget.text.toPlainText());
        if (piece != null) {
          pieces.add(piece);
        }
        return;
      }
      if (childWidget is EditableText) {
        return;
      }
      if (insideDropdownMenu && childWidget is MenuItemButton) {
        return;
      }
      // Public nested leaves own their text; private leaf internals
      // (suppressed as nodes) are transparent so the enclosing
      // segment/button node still collects its label. Round-2
      // suppressed internals (segment buttons, `*ListTile` header
      // `ListTile`s, banner/snackbar actions, `DropdownMenu`
      // internals, ...) are transparent for the same reason: the
      // claiming ancestor's `text` carries their labels, mirroring
      // Bevy's descendant-joined container text.
      if (_allowlistCategory(childWidget) == _Category.leaf &&
          !_isPrivateFrameworkWidget(childWidget) &&
          !_isSuppressedInternalDescendant(child, childWidget)) {
        return;
      }
      _collectDescendantTexts(
        child,
        depthRemaining - 1,
        pieces,
        // An `IndexedStack` arms the slot filter for its subtree; any
        // other widget passes an armed filter through untouched until
        // the `_RawIndexedStack` element consumes it.
        keepIndexedSlot: childWidget is IndexedStack
            ? childWidget.index
            : keepIndexedSlot,
        insideDropdownMenu: insideDropdownMenu,
      );
    });
  }

  /// Tier-2 `value` extraction by widget type. Unknown/unavailable
  /// values stay null; every branch is guarded so one exotic widget
  /// cannot abort the phase.
  dynamic _valueOf(Element element, Widget widget) {
    try {
      return _valueOfUnchecked(element, widget);
    } on Object {
      return null;
    }
  }

  dynamic _valueOfUnchecked(Element element, Widget widget) {
    if (widget is Switch) {
      return widget.value;
    }
    if (widget is CupertinoSwitch) {
      return widget.value;
    }
    if (widget is Checkbox) {
      return widget.value;
    }
    if (widget is CheckboxListTile) {
      return widget.value;
    }
    if (widget is SwitchListTile) {
      return widget.value;
    }
    if (widget is RadioListTile<dynamic>) {
      final dynamic groupValue = _radioGroupValueOf(element);
      return groupValue == null ? null : groupValue == widget.value;
    }
    if (widget is Radio<dynamic>) {
      final dynamic groupValue = _radioGroupValueOf(element);
      if (groupValue != null) {
        return groupValue == widget.value;
      }
      // Fall back to the widget's own (deprecated) groupValue when no
      // RadioGroup ancestor manages this radio.
      // ignore: deprecated_member_use
      final dynamic ownGroupValue = widget.groupValue;
      return ownGroupValue == widget.value;
    }
    if (widget is RadioGroup<dynamic>) {
      // Bevy emits the selected *index*, not the raw group value.
      return _radioSelectedIndex(element, widget.groupValue) ??
          _normalizeValue(widget.groupValue);
    }
    if (widget is Slider) {
      return _round4(widget.value);
    }
    if (widget is CupertinoSlider) {
      return _round4(widget.value);
    }
    if (widget is RangeSlider) {
      return <double>[_round4(widget.values.start), _round4(widget.values.end)];
    }
    if (widget is TextField) {
      return widget.controller?.text ?? _editableTextBelow(element);
    }
    if (widget is TextFormField) {
      return widget.controller?.text ?? _editableTextBelow(element);
    }
    if (widget is CupertinoTextField) {
      return widget.controller?.text ?? _editableTextBelow(element);
    }
    if (widget is CupertinoSearchTextField) {
      return widget.controller?.text ?? _editableTextBelow(element);
    }
    if (widget is EditableText) {
      return widget.controller.text;
    }
    if (widget is SearchBar) {
      return widget.controller?.text ?? _editableTextBelow(element);
    }
    if (widget is SearchAnchor) {
      return widget.searchController?.text ?? _editableTextBelow(element);
    }
    if (widget is DropdownMenu<dynamic>) {
      return _dropdownMenuLabel(element, widget);
    }
    if (widget is DropdownButton<dynamic>) {
      return _dropdownButtonLabel(widget);
    }
    if (widget is NavigationBar) {
      return widget.selectedIndex;
    }
    if (widget is NavigationRail) {
      return widget.selectedIndex;
    }
    if (widget is NavigationDrawer) {
      return widget.selectedIndex;
    }
    if (widget is TabBar) {
      try {
        return DefaultTabController.of(element).index;
      } on Object {
        return null;
      }
    }
    if (widget is CupertinoTabBar) {
      return widget.currentIndex;
    }
    if (widget is SegmentedButton<dynamic>) {
      // Selected *indices* in segment order (Bevy
      // `SegmentedButton.selected: Vec<usize>`), not the raw segment
      // values: the two coincide only when values are indices.
      final List<int> indices = <int>[];
      var allFound = true;
      for (final dynamic item in widget.selected) {
        final int index = widget.segments.indexWhere(
          (segment) => segment.value == item,
        );
        if (index >= 0) {
          indices.add(index);
        } else {
          allFound = false;
        }
      }
      if (allFound) {
        indices.sort();
        return indices;
      }
      final List<dynamic> selected = <dynamic>[
        for (final dynamic item in widget.selected) _normalizeValue(item),
      ];
      selected.sort(_compareNormalized);
      return selected;
    }
    if (widget is CupertinoSegmentedControl<dynamic>) {
      return _cupertinoSegmentedIndex(
        widget.groupValue,
        widget.children.keys.toList(),
      );
    }
    if (widget is CupertinoSlidingSegmentedControl<dynamic>) {
      return _cupertinoSegmentedIndex(
        widget.groupValue,
        widget.children.keys.toList(),
      );
    }
    if (widget is FilterChip) {
      return widget.selected;
    }
    if (widget is ChoiceChip) {
      return widget.selected;
    }
    if (widget is Stepper) {
      return widget.currentStep;
    }
    if (widget is DataTable) {
      // Bevy `value_for` emits only the sort column; the direction
      // (`sortAscending`, readable here) is intentionally not
      // encoded — see the file header.
      return widget.sortColumnIndex;
    }
    if (widget is CarouselView) {
      return _carouselLeadingIndex(element, widget);
    }
    if (widget is RefreshProgressIndicator) {
      final double? value = widget.value;
      return value == null ? null : _round4(value);
    }
    if (widget is SingleChildScrollView) {
      return _scrollControllerPixels(widget.controller, element);
    }
    if (widget is Scrollable) {
      return _scrollablePixelsOfElement(element) ??
          _descendantScrollablePixels(element);
    }
    if (widget is ListView) {
      return _scrollControllerPixels(widget.controller, element);
    }
    if (widget is GridView) {
      return _scrollControllerPixels(widget.controller, element);
    }
    if (widget is CustomScrollView) {
      return _scrollControllerPixels(widget.controller, element);
    }
    if (widget is PageView) {
      return _scrollControllerPixels(widget.controller, element);
    }
    // Keyed stage containers wrap the real widget whose Bevy entity
    // carries the parity key: a keyed carousel stage (`SizedBox`)
    // around a `CarouselView`, and the keyed `Wrap`/`Column` directly
    // under a `RadioGroup` that the gallery keys (Bevy's radio-group
    // entity carries that key, the Flutter `RadioGroup` carries a
    // `-group` suffixed one). Report the wrapped widget's value on
    // the keyed node; unkeyed wrappers keep the honest null.
    if (_stringKey(widget) != null) {
      final int? carouselIndex = _keyedCarouselIndex(element);
      if (carouselIndex != null) {
        return carouselIndex;
      }
      final Element? groupElement = _radioGroupAncestorElement(element);
      if (groupElement != null) {
        final RadioGroup<dynamic> group =
            groupElement.widget as RadioGroup<dynamic>;
        return _radioSelectedIndex(groupElement, group.groupValue) ??
            _normalizeValue(group.groupValue);
      }
    }
    // ExpansionTile has no synchronous expanded value on the widget
    // (its state owns it), and material_ui's ExpansionTile does not
    // set the Semantics expanded flag either (it conveys the state
    // via a hint label and content visibility), so both `value` and
    // `a11y.expanded` honestly stay null for it. Everything else is
    // unknown.
    return null;
  }

  /// The `groupValue` of the nearest `RadioGroup` ancestor, or null
  /// when this radio is unmanaged (also the value for an empty group,
  /// which `Radio` handles via the deprecated fallback only when the
  /// ancestor search found no group at all — gallery radios always
  /// sit inside a group, so null is the honest answer there).
  dynamic _radioGroupValueOf(Element element) {
    dynamic result;
    element.visitAncestorElements((Element ancestor) {
      final Widget ancestorWidget = ancestor.widget;
      if (ancestorWidget is RadioGroup<dynamic>) {
        result = ancestorWidget.groupValue;
        return false;
      }
      return true;
    });
    return result;
  }

  /// First descendant `EditableText` controller text (bounded DFS),
  /// used when a field widget has no controller of its own (internal
  /// fields of `DropdownMenu`, controller-less text fields, ...).
  String? _editableTextBelow(Element element) =>
      _searchBelow<String>(element, _kMaxTextDepth, (Element candidate) {
        final Widget candidateWidget = candidate.widget;
        return candidateWidget is EditableText
            ? candidateWidget.controller.text
            : null;
      });

  /// The nearest `RadioGroup` ancestor element, or null.
  Element? _radioGroupAncestorElement(Element element) {
    Element? result;
    element.visitAncestorElements((Element ancestor) {
      if (ancestor.widget is RadioGroup<dynamic>) {
        result = ancestor;
        return false;
      }
      return true;
    });
    return result;
  }

  /// Index of [groupValue] among the descendant radios of
  /// [groupElement] (document order), or null when the group is
  /// unselected or no descendant radio carries the value. A
  /// `RadioListTile` counts once (its internal `Radio` is the same
  /// option) and nested groups are not descended into.
  int? _radioSelectedIndex(Element groupElement, dynamic groupValue) {
    if (groupValue == null) {
      return null;
    }
    final List<dynamic> values = <dynamic>[];
    void collect(Element current, int depthRemaining) {
      if (depthRemaining < 0) {
        return;
      }
      current.visitChildren((Element child) {
        final Widget childWidget = child.widget;
        if (childWidget is RadioGroup<dynamic>) {
          return;
        }
        if (childWidget is RadioListTile<dynamic>) {
          values.add(childWidget.value);
          return;
        }
        if (childWidget is Radio<dynamic>) {
          values.add(childWidget.value);
          return;
        }
        collect(child, depthRemaining - 1);
      });
    }

    collect(groupElement, 24);
    final int index = values.indexWhere((dynamic value) => value == groupValue);
    return index >= 0 ? index : null;
  }

  /// Selected index of a Cupertino segmented control, derived from
  /// segment order; the normalized raw value is the fallback when
  /// the group value is not one of the segment keys.
  dynamic _cupertinoSegmentedIndex(dynamic groupValue, List<dynamic> keys) {
    if (groupValue == null) {
      return null;
    }
    final int index = keys.indexOf(groupValue);
    return index >= 0 ? index : _normalizeValue(groupValue);
  }

  /// Selected entry label of a `DropdownMenu` (Bevy's dropdown
  /// `value` is the label): the internal text controller's current
  /// text mapped through the entries, falling back to the entry
  /// matching `initialSelection` when the controller text is empty
  /// or unreachable. Null when nothing is selected.
  String? _dropdownMenuLabel(Element element, DropdownMenu<dynamic> menu) {
    String? text = _normalizeText(menu.controller?.text ?? '');
    text ??= _normalizeText(_firstEditableTextBelow(element) ?? '');
    if (text != null) {
      for (final dynamic entry in menu.dropdownMenuEntries) {
        if (entry.value?.toString() == text || entry.label == text) {
          return _normalizeText('${entry.label}') ?? text;
        }
      }
      return text;
    }
    final dynamic initial = menu.initialSelection;
    if (initial != null) {
      for (final dynamic entry in menu.dropdownMenuEntries) {
        if (entry.value == initial) {
          return _normalizeText('${entry.label}');
        }
      }
      return _normalizeValue(initial)?.toString();
    }
    return null;
  }

  /// First non-empty editable text below [element]: an
  /// `EditableText` controller text, or a descendant `TextField`
  /// controller text (the `DropdownMenu` internal field may surface
  /// either depending on the widget construction path).
  String? _firstEditableTextBelow(Element element) => _searchBelow<String>(
    element,
    _kMaxTextDepth,
    (Element candidate) {
      final Widget candidateWidget = candidate.widget;
      if (candidateWidget is EditableText) {
        return _normalizeText(candidateWidget.controller.text);
      }
      if (candidateWidget is TextField && candidateWidget.controller != null) {
        return _normalizeText(candidateWidget.controller!.text);
      }
      return null;
    },
  );

  /// Selected item label of a `DropdownButton`: the matching item's
  /// child text when readable, else the raw value (previous
  /// behaviour). Null when nothing is selected.
  String? _dropdownButtonLabel(DropdownButton<dynamic> button) {
    final dynamic value = button.value;
    if (value == null) {
      return null;
    }
    final List<dynamic>? items = button.items;
    if (items != null) {
      for (final dynamic item in items) {
        if (item.value == value) {
          final String? label = _widgetText(item.child as Widget);
          if (label != null) {
            return label;
          }
          break;
        }
      }
    }
    return value.toString();
  }

  /// Readable text of a plain widget tree fragment (direct `Text` /
  /// `RichText` children only; composite children are not walked).
  String? _widgetText(Widget widget) {
    if (widget is Text) {
      return _normalizeText(
        widget.data ?? widget.textSpan?.toPlainText() ?? '',
      );
    }
    if (widget is RichText) {
      return _normalizeText(widget.text.toPlainText());
    }
    return null;
  }

  /// Leading carousel item index for a `CarouselView` element:
  /// scroll pixels over the fixed item extent, with the published
  /// `Item X of Y` semantics value as fallback (see the file header
  /// for the weighted/reversed cases that stay null).
  int? _carouselLeadingIndex(Element element, CarouselView carousel) {
    if (!carousel.reverse) {
      final double? extent = carousel.itemExtent;
      if (extent != null && extent > 0) {
        double? pixels;
        final CarouselController? controller = carousel.controller;
        if (controller != null && controller.hasClients) {
          try {
            pixels = controller.position.pixels;
          } on Object {
            pixels = null;
          }
        }
        pixels ??= _descendantScrollablePixels(element);
        if (pixels != null) {
          var index = (pixels / extent).round();
          final int count = carousel.itemCount ?? carousel.children.length;
          if (count > 0 && index >= count) {
            index = count - 1;
          }
          if (index < 0) {
            index = 0;
          }
          return index;
        }
      }
    }
    return _carouselIndexFromSemantics(element);
  }

  /// Leading index of the first `CarouselView` at or below
  /// [element] (the keyed carousel stage container), or null when
  /// there is none within the search bound.
  int? _keyedCarouselIndex(Element element) {
    final Element? carouselElement = _searchBelow<Element>(
      element,
      8,
      (Element candidate) =>
          candidate.widget is CarouselView ? candidate : null,
    );
    if (carouselElement == null) {
      return null;
    }
    return _carouselLeadingIndex(
      carouselElement,
      carouselElement.widget as CarouselView,
    );
  }

  /// Parses a `Item X of Y` semantics value published by an ancestor
  /// `Semantics` widget (the gallery carousel stage tracks its
  /// leading index there for assistive technology).
  int? _carouselIndexFromSemantics(Element element) {
    int? result;
    element.visitAncestorElements((Element ancestor) {
      final Widget ancestorWidget = ancestor.widget;
      if (ancestorWidget is Semantics &&
          ancestorWidget.properties.value != null) {
        final RegExpMatch? match = RegExp(r'Item (\d+) of \d+')
            .firstMatch(ancestorWidget.properties.value!);
        if (match != null) {
          final int? oneBased = int.tryParse(match.group(1)!);
          if (oneBased != null && oneBased > 0) {
            result = oneBased - 1;
            return false;
          }
        }
      }
      return true;
    });
    return result;
  }

  double? _scrollControllerPixels(
    ScrollController? controller,
    Element element,
  ) {
    if (controller != null && controller.hasClients) {
      try {
        return _round2(controller.position.pixels);
      } on Object {
        // Fall through to the descendant Scrollable probe.
      }
    }
    return _descendantScrollablePixels(element);
  }

  double? _scrollablePixelsOfElement(Element element) {
    if (element is StatefulElement) {
      final State<StatefulWidget> state = element.state;
      if (state is ScrollableState) {
        try {
          return _round2(state.position.pixels);
        } on Object {
          return null;
        }
      }
    }
    return null;
  }

  /// Scroll offset of the first descendant `Scrollable` (bounded DFS),
  /// mirroring the driver's `scrollOffset` probe.
  double? _descendantScrollablePixels(Element element) {
    return _searchBelow<double>(element, 8, (Element candidate) {
      if (candidate.widget is! Scrollable) {
        return null;
      }
      return _scrollablePixelsOfElement(candidate);
    });
  }

  /// Bounded pre-order search below [element]; returns the first
  /// non-null result of [probe], or null.
  T? _searchBelow<T>(
    Element element,
    int depthRemaining,
    T? Function(Element candidate) probe,
  ) {
    if (depthRemaining < 0) {
      return null;
    }
    T? found;
    element.visitChildren((Element child) {
      if (found != null) {
        return;
      }
      found = probe(child);
      if (found != null) {
        return;
      }
      found = _searchBelow<T>(child, depthRemaining - 1, probe);
    });
    return found;
  }

  String? _backgroundOf(Widget widget) {
    try {
      if (widget is DecoratedBox) {
        final Decoration decoration = widget.decoration;
        if (decoration is BoxDecoration) {
          final Color? color = decoration.color;
          return color == null ? null : _hexColor(color);
        }
        return null;
      }
      if (widget is Container) {
        final Color? ownColor = widget.color;
        if (ownColor != null) {
          return _hexColor(ownColor);
        }
        final Decoration? decoration = widget.decoration;
        if (decoration is BoxDecoration) {
          final Color? color = decoration.color;
          return color == null ? null : _hexColor(color);
        }
        return null;
      }
      if (widget is Material) {
        final Color? color = widget.color;
        return color == null ? null : _hexColor(color);
      }
      if (widget is Card) {
        final Color? color = widget.color;
        return color == null ? null : _hexColor(color);
      }
      return null;
    } on Object {
      return null;
    }
  }

  String? _foregroundOf(Widget widget) {
    try {
      if (widget is Text) {
        Color? color = widget.style?.color;
        color ??= _textSpanColor(widget.textSpan);
        return color == null ? null : _hexColor(color);
      }
      if (widget is RichText) {
        final Color? color = _textSpanColor(widget.text);
        return color == null ? null : _hexColor(color);
      }
      if (widget is Icon) {
        final Color? color = widget.color;
        return color == null ? null : _hexColor(color);
      }
      return null;
    } on Object {
      return null;
    }
  }

  Color? _textSpanColor(InlineSpan? span) {
    if (span is TextSpan) {
      return span.style?.color;
    }
    return null;
  }

  dynamic _radiusOfWidget(Widget widget) {
    try {
      BorderRadiusGeometry? borderRadius;
      if (widget is DecoratedBox && widget.decoration is BoxDecoration) {
        borderRadius = (widget.decoration as BoxDecoration).borderRadius;
      } else if (widget is Container && widget.decoration is BoxDecoration) {
        borderRadius = (widget.decoration as BoxDecoration).borderRadius;
      }
      if (borderRadius == null) {
        return null;
      }
      // The gallery is never driven RTL by the parity driver, so the
      // LTR resolution is the rendered one.
      final BorderRadius resolved = borderRadius.resolve(TextDirection.ltr);
      final List<Radius> corners = <Radius>[
        resolved.topLeft,
        resolved.topRight,
        resolved.bottomRight,
        resolved.bottomLeft,
      ];
      final double firstX = corners.first.x;
      final bool uniform = corners.every(
        (Radius corner) => corner.x == firstX && corner.y == firstX,
      );
      if (uniform) {
        return _round2(firstX);
      }
      // Non-uniform radii report the x component per corner (the
      // schema's [tl,tr,br,bl] list), rounded to 2dp.
      return <double>[for (final Radius corner in corners) _round2(corner.x)];
    } on Object {
      return null;
    }
  }
}

/// Unrounded rect plus its rounded JSON form (null when detached or
/// not a `RenderBox`).
class _RectInfo {
  const _RectInfo(this.rect, this.json);

  final Rect? rect;
  final Map<String, dynamic>? json;
}

// ---------------------------------------------------------------------------
// Node predicate helpers
// ---------------------------------------------------------------------------

String? _stringKey(Widget widget) {
  final Key? key = widget.key;
  return key is ValueKey<String> ? key.value : null;
}

/// Interactive allowlist. See the file header for the rationale and
/// the deliberate exclusions (Tooltip/InkWell/GestureDetector/Icon).
_Category _allowlistCategory(Widget widget) {
  if (widget is Text) {
    return _Category.text;
  }
  // A bare RichText is not a text leaf: it surfaces via its Text
  // ancestor (which claims it) or via its own semantics when that
  // semantics is important. This keeps icon-glyph RichTexts (from
  // Icon) out of the snapshot.
  if (widget is EditableText) {
    return _Category.leaf;
  }
  // Leaf interactive surfaces.
  if (widget is ButtonStyleButton ||
      widget is MenuItemButton ||
      widget is IconButton ||
      widget is FloatingActionButton ||
      widget is CupertinoButton ||
      widget is Switch ||
      widget is CupertinoSwitch ||
      widget is Checkbox ||
      widget is CheckboxListTile ||
      widget is SwitchListTile ||
      widget is Radio<dynamic> ||
      widget is RadioListTile<dynamic> ||
      widget is Slider ||
      widget is RangeSlider ||
      widget is CupertinoSlider ||
      widget is FilterChip ||
      widget is ChoiceChip ||
      widget is InputChip ||
      widget is ActionChip ||
      widget is Tab ||
      widget is DropdownButton<dynamic> ||
      widget is TextField ||
      widget is TextFormField ||
      widget is CupertinoTextField ||
      widget is CupertinoSearchTextField ||
      widget is SearchBar ||
      widget is SearchAnchor ||
      widget is CircularProgressIndicator ||
      widget is LinearProgressIndicator ||
      widget is CupertinoActivityIndicator ||
      widget is RefreshProgressIndicator) {
    return _Category.leaf;
  }
  if (widget is ListTile) {
    // Only tappable list tiles are interactive surfaces; static rows
    // surface through their text/semantics descendants instead.
    return (widget.onTap != null || widget.onLongPress != null)
        ? _Category.leaf
        : _Category.none;
  }
  // Composite containers whose children carry per-item state.
  if (widget is SegmentedButton<dynamic> ||
      widget is CupertinoSegmentedControl<dynamic> ||
      widget is CupertinoSlidingSegmentedControl<dynamic> ||
      widget is RadioGroup<dynamic> ||
      widget is TabBar ||
      widget is CupertinoTabBar ||
      widget is NavigationBar ||
      widget is NavigationRail ||
      widget is NavigationDrawer ||
      widget is DropdownMenu<dynamic> ||
      widget is MenuAnchor ||
      widget is Scrollable ||
      widget is SingleChildScrollView ||
      widget is ListView ||
      widget is GridView ||
      widget is CustomScrollView ||
      widget is PageView ||
      widget is Scrollbar ||
      widget is CupertinoScrollbar ||
      widget is ExpansionTile ||
      widget is DataTable ||
      widget is Stepper ||
      widget is CarouselView ||
      widget is CalendarDatePicker ||
      widget is CupertinoPicker ||
      widget is CupertinoDatePicker ||
      widget is CupertinoTimerPicker ||
      widget is BottomSheet ||
      widget is SnackBar ||
      widget is MaterialBanner ||
      widget is Dismissible ||
      widget is Badge) {
    return _Category.composite;
  }
  return _Category.none;
}

/// Widgets that host an `EditableText` implementation which should not
/// become a separate snapshot node.
bool _isFieldContainer(Widget widget) =>
    widget is TextField ||
    widget is TextFormField ||
    widget is CupertinoTextField ||
    widget is CupertinoSearchTextField ||
    widget is SearchBar ||
    widget is SearchAnchor ||
    widget is DropdownMenu<dynamic> ||
    widget is EditableText;

/// Public scroll containers whose internal `Scrollable` is an
/// implementation detail of the container node.
bool _isPublicScrollableContainer(Widget widget) =>
    widget is SingleChildScrollView ||
    widget is ListView ||
    widget is GridView ||
    widget is CustomScrollView ||
    widget is PageView;

/// Scroll containers (Bevy `scroll`, non-claiming). The public
/// containers plus the bare internal `Scrollable`.
bool _isScrollContainerWidget(Widget widget) =>
    _isPublicScrollableContainer(widget) || widget is Scrollable;

// ---------------------------------------------------------------------------
// Scalar helpers
// ---------------------------------------------------------------------------

double _round2(double value) {
  final double rounded = (value * 100).round() / 100;
  return rounded == 0 ? 0 : rounded;
}

double _round4(double value) {
  final double rounded = (value * 10000).round() / 10000;
  return rounded == 0 ? 0 : rounded;
}

/// Whole numbers are emitted as ints (1280, not 1280.0); everything
/// else falls back to 2dp rounding.
num _wholeNumber(double value) =>
    value == value.roundToDouble() ? value.toInt() : _round2(value);

/// Icon-font glyphs live in the Unicode private-use area; they are
/// pictograms, not text content, so normalization drops them (an
/// `Icon` inside a label would otherwise join as a stray glyph).
final RegExp _kIconGlyphPattern = RegExp(
  '[${String.fromCharCode(0xE000)}-${String.fromCharCode(0xF8FF)}]',
);

String? _normalizeText(String value) {
  final String stripped = value.replaceAll(_kIconGlyphPattern, '');
  final String normalized = stripped.trim().replaceAll(RegExp(r'\s+'), ' ');
  return normalized.isEmpty ? null : normalized;
}

/// "#RRGGBBAA" uppercase from a 32-bit ARGB colour.
String _hexColor(Color color) {
  final int argb = color.toARGB32();
  String byte(int shift) =>
      ((argb >> shift) & 0xFF).toRadixString(16).padLeft(2, '0').toUpperCase();
  return '#${byte(16)}${byte(8)}${byte(0)}${byte(24)}';
}

dynamic _normalizeValue(dynamic value) {
  if (value == null || value is num || value is bool || value is String) {
    return value;
  }
  if (value is Enum) {
    return value.name;
  }
  if (value is DateTime) {
    return value.toIso8601String().split('T').first;
  }
  return value.toString();
}

int _compareNormalized(dynamic a, dynamic b) {
  if (a is num && b is num) {
    return a.compareTo(b);
  }
  return '$a'.compareTo('$b');
}

/// Deep-copies [value] into JSON-encodable data (the driver's callback
/// values are already JSON-shaped; this is a defensive funnel for
/// anything unexpected).
dynamic _jsonSafe(dynamic value) {
  if (value == null || value is num || value is bool || value is String) {
    return value;
  }
  if (value is Map) {
    return <String, dynamic>{
      for (final MapEntry<dynamic, dynamic> entry in value.entries)
        '${entry.key}': _jsonSafe(entry.value),
    };
  }
  if (value is Iterable) {
    return <dynamic>[for (final dynamic item in value) _jsonSafe(item)];
  }
  return _normalizeValue(value);
}
