//! Per-entity snapshot node construction for the parity
//! collector, split out of `mod.rs` to keep that file under the
//! LOC limit.

use super::*;

/// Builds the snapshot JSON node for one entity.
///
/// Derives its key, text, accessibility flags, interaction state, bounds
/// and colours from the snapshot queries, using `kind` for the widget
/// family and `parent_index` for the snapshot parent.
pub(super) fn build_node(
    entity: Entity,
    parent_index: Option<usize>,
    queries: &SnapshotQueries,
    kind: &str,
) -> Value {
    let key = queries
        .keys
        .get(entity)
        .ok()
        .map(|key| Value::String(key.0.to_owned()))
        .unwrap_or(Value::Null);
    let meta = queries.a11y.get(entity).ok();
    // Dropdown container derivation (see the module contract): the
    // supporting line plus every entry label once, from the state
    // component — the trigger's field value and icon glyphs never
    // join, and the entry labels are counted once whether the menu
    // is open or closed (Flutter's widget-derived container text).
    let dropdown_text = (kind == "dropdown")
        .then(|| dropdown_container_text(entity, queries))
        .flatten();
    // Radio-kind nodes carry only their own `Text` (usually none):
    // Flutter reports `Radio` text/label as `null` because the label
    // is a sibling `Text` widget there, while Bevy paints it as a
    // child of the radio entity and stamps it as the meta label.
    let text = if kind == "radio" {
        own_text(entity, queries)
    } else if let Some(dropdown_text) = &dropdown_text {
        Some(dropdown_text.clone())
    } else {
        node_text(entity, queries)
    };
    let interaction = queries.interactions.get(entity).ok();
    let properties = queries.semantics_props.get(entity).ok();
    let access_node = queries.access_nodes.get(entity).ok();
    // A11y derivation precedence mirrors the widget-side sync systems
    // (`sync_md3_a11y_nodes_system`: meta OR interaction;
    // `sync_semantics_properties_system`: the explicit properties;
    // Cupertino stamps: the raw `AccessibilityNode`): disabled is
    // monotonic across all sources plus the kind's state component.
    // Selected is explicit-semantics only for toggle-mirror kinds
    // (checkbox/switch/radio keep `selected = false` in Flutter while
    // their interaction mirrors the checked state); the AccessKit
    // node is consulted only where no Md3 meta exists, since the Md3
    // sync overwrites it from meta+interaction (see
    // `is_toggle_mirror_kind`).
    let toggle_mirror = is_toggle_mirror_kind(kind);
    let disabled = meta.map_or(false, |meta| meta.disabled)
        || interaction.map_or(false, |state| state.disabled)
        || properties.map_or(false, |properties| properties.is_disabled())
        || state_disabled(entity, queries)
        || (meta.is_none() && access_node.is_some_and(|node| node.0.is_disabled()));
    let selected = meta.map_or(false, |meta| meta.selected)
        || properties.map_or(false, |properties| properties.selected == Some(true))
        || (!toggle_mirror
            && (interaction.map_or(false, |state| state.selected)
                || (meta.is_none()
                    && access_node.is_some_and(|node| node.0.is_selected() == Some(true)))));
    let toggled = toggled_bool(meta.and_then(|meta| meta.toggled))
        .or_else(|| {
            properties
                .and_then(|properties| properties.checked)
                .and_then(|checked| toggled_from_debug_name(&format!("{checked:?}")))
        })
        .or_else(|| properties.and_then(|properties| properties.toggled))
        .or_else(|| {
            access_node
                .and_then(|node| node.0.toggled())
                .and_then(|toggled| toggled_from_debug_name(&format!("{toggled:?}")))
        });
    let expanded = meta
        .and_then(|meta| meta.expanded)
        .or_else(|| properties.and_then(|properties| properties.expanded))
        .or_else(|| access_node.and_then(|node| node.0.is_expanded()));
    // Radio and text-field/search kinds follow the node's text
    // instead of any semantic label: on the Flutter side their
    // semantics label is `null` (the painted label/hint is decoration
    // owned by sibling or value text), so the differ's effective
    // label is the text on both sides. Leaf and claiming-composite
    // kinds resolve MergeSemantics-style: own label first, then
    // descendant fragments (see `merge_label_fragments`) — Flutter's
    // merged semantics node owns headline+supporting-style joins
    // that the builders' headline-only meta labels would truncate.
    // Standalone text leaves resolve their merge carrier's label
    // (Cupertino list-tile title/subtitle leaves both carry the
    // merged tile label in Flutter).
    let own_label = semantic_label_of(entity, queries);
    // Promoted keyed picker wrappers (sized boxes around a state
    // child, see `collect_nodes`) carry no picker state of their
    // own: like the pre-promotion `node` kind, their label is the
    // joined wheel text, not the state child's semantic date/time
    // label the composite merge below would pick up.
    let promoted_picker_wrapper = matches!(kind, "date-picker" | "timer-picker")
        && queries.keys.contains(entity)
        && !queries.cupertino_date_pickers.contains(entity)
        && !queries.cupertino_timer_pickers.contains(entity)
        && !queries.date_pickers.contains(entity)
        && !queries.time_pickers.contains(entity);
    let a11y_label = if let Some(dropdown_text) = &dropdown_text {
        // Explicit container join (Flutter leaves its composite
        // label null and the differ falls back to the same text).
        Some(dropdown_text.clone())
    } else if matches!(kind, "radio" | "text-field" | "search") || promoted_picker_wrapper {
        text.clone()
    } else if is_leaf_kind(kind) || is_claiming_composite_kind(kind) {
        let mut fragments: Vec<String> = Vec::new();
        let _returned =
            collect_label_fragments(entity, queries, 0, LabelCover::Open, &mut fragments);
        merge_label_fragments(own_label, fragments).or_else(|| text.clone())
    } else if queries.texts.contains(entity) {
        merge_carrier_label(entity, queries)
            .or(own_label)
            .or_else(|| text.clone())
    } else {
        own_label.or_else(|| text.clone())
    };
    // Cupertino text/search fields maintain focus in their own state
    // (synced from `InputFocus`); any `Md3InteractionState` on them
    // does not track it, so the state wins when present.
    let focused = queries
        .cupertino_text_fields
        .get(entity)
        .ok()
        .map(|state| state.focused)
        .or_else(|| interaction.map(|state| state.focused));
    // Bevy picking maintains `PickingInteraction` on cupertino
    // controls (the slider root and its inner track entity) whose
    // `Md3InteractionState` hover never updates; a hovered/pressed
    // picking state in the subtree is therefore authoritative for
    // `true`, never for `false`.
    let picking_hovered = subtree_picking_hovered(entity, queries, 3);
    let hovered = match (interaction.map(|state| state.hovered), picking_hovered) {
        (Some(hovered), Some(picking)) => Some(hovered || picking),
        (Some(hovered), None) => Some(hovered),
        (None, picking) => picking,
    };
    let bounds = node_bounds(entity, queries);
    // Flutter `visible`: laid out, intersecting the viewport, and no
    // invisible ancestor. A missing rect is never visible.
    let visible =
        effectively_visible(entity, queries) && bounds.is_some_and(rect_intersects_viewport);
    json!({
        "key": key,
        "kind": kind,
        "parent": parent_index.map_or(Value::Null, |index| json!(index)),
        "rect": bounds.map(rect_json).unwrap_or(Value::Null),
        "visible": visible,
        "text": text,
        "a11y": {
            "label": a11y_label,
            "disabled": disabled,
            "selected": selected,
            "toggled": toggled,
            "expanded": expanded,
        },
        "interaction": {
            "hovered": hovered,
            "pressed": interaction.map(|state| state.pressed),
            "focused": focused,
            "dragged": interaction.map(|state| state.dragged),
        },
        "value": value_for(entity, queries, meta),
        "bg": queries.backgrounds.get(entity).ok().map(|bg| color_hex(bg.0)),
        "fg": queries.foregrounds.get(entity).ok().map(|fg| color_hex(fg.0)),
        "radius": node_radius(entity, queries),
        "opacity": Value::Null,
    })
}
