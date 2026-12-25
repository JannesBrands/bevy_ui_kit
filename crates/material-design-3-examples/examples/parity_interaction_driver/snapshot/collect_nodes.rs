//! Whole-tree snapshot node collection for the parity
//! collector, split out of `mod.rs` to keep that file under the
//! LOC limit.

use super::*;

/// DFS over every hierarchy root (window/gallery roots and separate
/// overlay-portal roots alike, so dialogs/menus/tooltips appear),
/// emitting snapshot entities in document order.
///
/// Scoping: on the gallery-root chain, only the path down to the
/// `PreviewFrame` (and everything below it) is traversed. The header /
/// control-bar chrome above the preview is gallery furniture, not widget
/// parity, and the Flutter collector scopes identically.
///
/// Overlay roots outside the gallery root are traversed fully. The gallery
/// root itself is kept (both sides key it `md3-gallery-root`) so preview
/// nodes share the same snapshot parent.
pub(super) fn collect_nodes(queries: &SnapshotQueries) -> Vec<Value> {
    let preview = queries.previews.iter().next();
    // The preview's own scroller is a snapshot node even when it carries
    // none of the predicate components: it is the shared scroll context
    // every section node hangs under, and the Flutter side emits its
    // `SingleChildScrollView` counterpart. In the gallery hierarchy the
    // scroller is an *ancestor* of the `PreviewFrame` (root → page
    // scroller → preview frame → content), so walk up from the preview
    // to the first `ScrollViewState`.
    let preview_scroller = preview.and_then(|preview_entity| {
        let mut current = parent_of(preview_entity, queries);
        let mut hops = 0usize;
        while let Some(entity) = current {
            if hops >= MAX_ANCESTORS {
                return None;
            }
            hops += 1;
            if queries.scroll_views.get(entity).is_ok() {
                return Some(entity);
            }
            current = parent_of(entity, queries);
        }
        None
    });
    // Ancestor chain of the preview frame, root first.
    let mut path_to_preview: HashSet<Entity> = HashSet::new();
    if let Some(mut current) = preview {
        loop {
            path_to_preview.insert(current);
            match queries.parents.get(current) {
                Ok(parent) => current = parent.0,
                Err(_) => break,
            }
        }
    }
    let mut roots: Vec<Entity> = queries
        .all
        .iter()
        .filter(|entity| queries.parents.get(*entity).is_err())
        .collect();
    roots.sort_by_key(|entity| entity.to_bits());
    let mut nodes: Vec<Value> = Vec::new();
    let mut visited: HashSet<Entity> = HashSet::new();
    // Snapshot index by entity (inner-scroll remapping below) and,
    // per inner unkeyed scroll viewport, its scrollbar-track child
    // entity when it has one (`None` = page-view style viewport).
    let mut node_index_by_entity: HashMap<Entity, usize> = HashMap::new();
    let mut inner_scroll_tracks: HashMap<Entity, Option<Entity>> = HashMap::new();
    // Stack of (entity, nearest snapshot ancestor index, nearest
    // snapshot ancestor entity, in_preview, scoped_to_path,
    // inside_claiming_widget). Children are pushed reversed so the
    // stack pops them in insertion order.
    let mut stack: Vec<(Entity, Option<usize>, Option<Entity>, bool, bool, bool)> = roots
        .into_iter()
        .rev()
        .map(|root| {
            (
                root,
                None,
                None,
                Some(root) == preview,
                preview.is_some() && path_to_preview.contains(&root),
                false,
            )
        })
        .collect();
    while let Some((entity, parent_index, parent_entity, in_preview, scoped, inside_claiming)) =
        stack.pop()
    {
        if !visited.insert(entity) {
            continue;
        }
        // (Picker-state children of promoted keyed wrappers still
        // emit below: the wrapper carries the keyed kind/rect the
        // Flutter keyed node reports, while the child keeps its
        // own intrinsic-rect node — suppressing it would turn the
        // wrapper into a text leaf and expose its joined wheel
        // text to the differ's leaf-text comparison.)
        // Widget-root detection mirrors the Flutter allowlist: an entity
        // whose primary component maps to a known family (`kind_for`
        // beyond the `node` fallback) is a snapshot node even without a
        // key/meta/interaction component — many gallery widget builders
        // attach those only to some roots. Standalone `Text` entities
        // outside a claiming widget root (captions, labels) are nodes
        // too; text *inside* a widget root is carried by that root's
        // text field, mirroring the Flutter suppression.
        let base_kind = kind_for(entity, queries, queries.a11y.get(entity).ok());
        let keyed = queries.keys.contains(entity);
        let is_text_leaf = !inside_claiming && queries.texts.get(entity).is_ok();
        let kind = resolve_text_leaf_kind(&base_kind, is_text_leaf, keyed);
        // Keyed Cupertino picker wrappers: the gallery keys a
        // full-width sized box while the date/timer state lives on
        // its sole picker child (see `sole_picker_child_kind`); on
        // the Flutter side the key sits on the picker widget
        // itself, so the wrapper reports the child's kind (both
        // fold to `picker` in the differ). The wrapper keeps its
        // own rect — the keyed Flutter node's rect is the box
        // rect too — and the state child still emits its own
        // intrinsic-rect node beneath it (see the suppression
        // note at the loop head).
        let kind = if keyed
            && base_kind == "node"
            && let Some((picker_kind, _picker_child)) = sole_picker_child_kind(entity, queries)
        {
            picker_kind.to_owned()
        } else {
            kind
        };
        // Tooltip-kind entities are surfaces only (`kind_for` maps
        // just `Md3TooltipSurface` to `tooltip`); emit one only while
        // its tooltip is actually painted, never per configured
        // trigger. A shown surface is an overlay boundary: its
        // children (message text, rich-tooltip actions) stand alone
        // instead of inheriting the trigger's claiming subtree.
        let tooltip_shown = kind == "tooltip" && resolve_tooltip_shown(entity, queries);
        let suppressed = is_suppressed_under_claim(&kind, keyed, inside_claiming);
        // Circle avatars are transparent on the Flutter side
        // (`CircleAvatar` is in no allowlist category, so its
        // initials `Text` stands alone); the Bevy crate avatar
        // root's `image` role must not become a node either, or
        // the initials leave the text group the Flutter `Text`
        // aligns in. Keyed avatars still emit (Flutter rule 1).
        let suppressed_avatar = !keyed && queries.circle_avatars.contains(entity);
        // Standalone icon-glyph leaves (gallery icon placeholders)
        // mirror the suppressed Flutter `Icon` surfaces; widget
        // roots carrying their own glyph text keep their kind.
        let suppressed_glyph = !keyed
            && is_text_leaf
            && matches!(base_kind.as_str(), "node" | "text")
            && queries
                .texts
                .get(entity)
                .is_ok_and(|text| is_icon_glyph_only_text(&text.0));
        // A role-resolved `text` leaf under a claiming ancestor is
        // the same carried label as a fallback text leaf — claimed
        // like Flutter `Text` under a claiming root.
        let suppressed_claimed_text =
            inside_claiming && !keyed && kind == "text" && queries.texts.get(entity).is_ok();
        // Empty passthrough generic wrappers around buttons (split-
        // button, button-group and FAB-menu roots carry a bare
        // `Generic` meta with no label/flags): Flutter has no node
        // for the wrapper — the buttons parent-align directly under
        // the enclosing snapshot ancestor — so suppress the wrapper
        // (it also must not claim, which would suppress the buttons
        // under it as internal duplicates). Mirrors the Flutter
        // pure-`MergeSemantics`-around-a-leaf suppression.
        let suppressed_empty_generic = !keyed
            && kind == "generic"
            && has_no_semantic_content(entity, queries)
            && has_button_descendant(entity, queries, 4);
        // Modal scrims are plumbing on the Flutter side:
        // `ModalBarrier` is in no allowlist category
        // (`_allowlistCategory`, `parity_snapshot.dart:1683-1771`)
        // and no expected snapshot carries a scrim node, so the
        // generic scrim wrapper around a dialog/sheet surface
        // emits nothing and claims nothing — the surface (and its
        // content) parent-aligns directly under the enclosing
        // snapshot ancestor (the keyed stage in the gallery
        // previews). The dialog surfaces themselves still emit:
        // suppressing them too would leave their keyed stage a
        // filtered leaf and expose its truncated descendant-join
        // text to the differ's leaf-text comparison.
        let suppressed_scrim = !keyed && kind == "generic" && queries.modal_scrims.contains(entity);
        // The control embedded in a toggle list tile is the tile's
        // internal build: the Flutter emitter suppresses the internal
        // `ListTile` + control inside `CheckboxListTile` /
        // `SwitchListTile` / `RadioListTile` because the tile node
        // already carries the title text and the control state
        // (`parity_snapshot.dart:171-184,1085-1095`, round-2 plumbing).
        // Mirror that here: an unkeyed switch/checkbox/radio whose
        // nearest snapshot ancestor is the matching tile row emits
        // nothing (its subtree still claims like the leaf it is).
        // Keyed controls always emit.
        let suppressed_tile_control = !keyed
            && matches!(kind.as_str(), "switch" | "checkbox" | "radio")
            && parent_entity.is_some_and(|parent| {
                let parent_kind = kind_for(parent, queries, queries.a11y.get(parent).ok());
                matches!(
                    (kind.as_str(), parent_kind.as_str()),
                    ("switch", "switchlisttile")
                        | ("checkbox", "checkboxlisttile")
                        | ("radio", "radiolisttile")
                )
            });
        // Side-sheet surfaces are plumbing on the Flutter side: the
        // gallery builds them from a `Drawer`
        // (`containment.dart:1168-1201`), which is in no allowlist
        // category (`_allowlistCategory`, `parity_snapshot.dart:
        // 2116-2149` — only `NavigationDrawer` qualifies), so the
        // drag-handle `Container` and title `Text` surface directly
        // under the keyed stage. Mirror that here: an unkeyed
        // side-sheet root emits nothing and claims nothing (unlike
        // bottom sheets, whose `BottomSheet` composite claims).
        // The side-sheet suppression is a transparent root: its
        // children parent-align to the enclosing snapshot ancestor
        // and keep their own qualification (the claim override in
        // `child_inside_claiming` below). Disabled list rows and
        // Cupertino expansion tiles keep their claiming roots for
        // now: surfacing their texts regressed the normal diff
        // (the surfaced leaves pair worse than the claiming root
        // they replace — see the commit notes).
        let suppressed_side_sheet = !keyed && kind == "sheet" && queries.sheets.contains(entity);
        // Scroll hosts built inside a Cupertino dialog for content
        // overflow are plumbing on the Flutter side
        // (`parity_snapshot.dart:194-200`): the recorder emits only
        // the dialog container, whose text already carries the
        // scrolled content. Mirror that here: an unkeyed
        // scroll/scrollbar whose nearest snapshot ancestor is the
        // dialog emits nothing (its content stays claimed by the
        // dialog, exactly as under the viewport).
        let suppressed_dialog_scroll = !keyed
            && matches!(kind.as_str(), "scroll" | "scrollbar")
            && parent_entity.is_some_and(|parent| {
                matches!(
                    kind_for(parent, queries, queries.a11y.get(parent).ok()).as_str(),
                    "alert-dialog" | "action-sheet"
                )
            });
        // Inner unkeyed scroll previews (not the gallery preview
        // scroller, not keyed virtual lists): Flutter wraps the
        // viewport in a non-claiming `Scrollbar`/`CupertinoScrollbar`
        // (or a `PageView`), so row texts parent-align to that
        // wrapper, while Bevy's transparent `scroll` kind would
        // collapse them into the gallery-root text group and shift
        // every later sibling's ordinal. Mirror the wrapper: emit
        // the sibling scrollbar-track node ahead of the viewport
        // (below) and reparent the row texts onto it when the
        // preview spawns one. Track-less inner viewports (the
        // foundation `ScrollView` previews and the page-view demo
        // post-merge) keep their texts as leaves under the scroll
        // node: Flutter emits the same row/page texts as `Text`
        // nodes there, and the differ's scroll transparency aligns
        // both to the enclosing group — suppressing them only
        // unpaired Flutter texts.
        let inner_track =
            parent_entity.and_then(|parent| inner_scroll_tracks.get(&parent).copied());
        let is_inner_scroll_text = inner_track.is_some()
            && is_text_leaf
            && !keyed
            && matches!(base_kind.as_str(), "node" | "text");
        let effective_parent_index = if is_inner_scroll_text {
            inner_track
                .flatten()
                .and_then(|track| node_index_by_entity.get(&track).copied())
                .or(parent_index)
        } else {
            parent_index
        };
        // Emit an inner viewport's scrollbar-track child ahead of
        // the viewport itself, mirroring Flutter's
        // `Scrollbar`/`CupertinoScrollbar` wrapper element around
        // the scrollable: the viewport then parent-aligns under
        // the `scrollbar` node (instead of duplicating the page
        // scroller's anonymous `scroll` alignment), and the row
        // remapping above finds the track index already emitted
        // no matter where the track sits among the viewport's
        // children (the foundation builder spawns it first, the
        // Cupertino builder appends it after the content). The
        // track is marked visited here; its own children are
        // pushed now and visited after the viewport subtree (the
        // thumb carries no rect and drops out of the diff either
        // way). Suppressed viewports emit no wrapper.
        let mut emitted_track: Option<usize> = None;
        if kind == "scroll"
            && Some(entity) != preview_scroller
            && !keyed
            && !suppressed
            && !suppressed_avatar
            && !suppressed_claimed_text
            && !suppressed_empty_generic
            && !suppressed_dialog_scroll
        {
            let mut track: Option<Entity> = None;
            if let Ok(children) = queries.children.get(entity) {
                for child in children.iter() {
                    if !queries.keys.contains(child)
                        && kind_for(child, queries, queries.a11y.get(child).ok()) == "scrollbar"
                    {
                        track = Some(child);
                        break;
                    }
                }
            }
            inner_scroll_tracks.insert(entity, track);
            if let Some(track) = track
                && visited.insert(track)
            {
                let track_index = nodes.len();
                node_index_by_entity.insert(track, track_index);
                nodes.push(build_node(track, parent_index, queries, "scrollbar"));
                emitted_track = Some(track_index);
                let track_now_in_preview = in_preview || Some(entity) == preview;
                if let Ok(track_children) = queries.children.get(track) {
                    for child in track_children.iter().rev() {
                        if scoped && !track_now_in_preview && !path_to_preview.contains(&child) {
                            continue;
                        }
                        stack.push((
                            child,
                            Some(track_index),
                            Some(track),
                            track_now_in_preview,
                            scoped,
                            inside_claiming,
                        ));
                    }
                }
            }
        }
        // Meta/interaction components alone do not qualify an entity:
        // hover-tracking surfaces (section cards, ink wells) carry
        // `Md3InteractionState` without being widgets, and including
        // them would insert alignment levels the Flutter side (which
        // excludes `InkWell`/`GestureDetector` wrappers) never emits.
        let is_node = !suppressed
            && !suppressed_avatar
            && !suppressed_glyph
            && !suppressed_claimed_text
            && !suppressed_empty_generic
            && !suppressed_scrim
            && !suppressed_tile_control
            && !suppressed_side_sheet
            && !suppressed_dialog_scroll
            && (keyed
                || Some(entity) == preview_scroller
                || (kind != "node" && (kind != "tooltip" || tooltip_shown))
                || is_text_leaf);
        let child_parent = if is_node {
            let index = nodes.len();
            node_index_by_entity.insert(entity, index);
            // A viewport whose track was just emitted hangs under
            // the track (see above); every other node keeps its
            // effective parent.
            let emission_parent = emitted_track.or(effective_parent_index);
            nodes.push(build_node(entity, emission_parent, queries, &kind));
            Some(index)
        } else {
            parent_index
        };
        let child_parent_entity = if is_node { Some(entity) } else { parent_entity };
        // Claiming follows the Flutter rule: leaf and
        // claiming-composite kinds claim type-based (see
        // `claims_subtree`), emitted text leaves claim, and a
        // shown tooltip surface (overlay boundary) resets instead
        // of inheriting the trigger's claiming subtree.
        let child_inside_claiming = if tooltip_shown {
            false
        } else if suppressed_side_sheet {
            // The transparent suppressed side-sheet surface claims
            // nothing beyond what the enclosing snapshot ancestor
            // already claims, so its texts surface as leaves.
            inside_claiming
        } else {
            inside_claiming || (is_node && is_text_leaf) || claims_subtree(&kind, is_node, keyed)
        };
        let now_in_preview = in_preview || Some(entity) == preview;
        if let Ok(children) = queries.children.get(entity) {
            for child in children.iter().rev() {
                if scoped && !now_in_preview && !path_to_preview.contains(&child) {
                    continue;
                }
                stack.push((
                    child,
                    child_parent,
                    child_parent_entity,
                    now_in_preview,
                    scoped,
                    child_inside_claiming,
                ));
            }
        }
    }
    nodes
}
