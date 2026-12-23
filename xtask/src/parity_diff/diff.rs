//! Snapshot-to-snapshot diff and node alignment for the parity
//! diff, split out of `mod.rs` to keep that file smaller; the CLI,
//! schema types, and tree driving stay in `mod.rs`, reporting in
//! `report.rs`.

use super::{
    Callback, HashMap, HashSet, Mismatch, Node, OPACITY_TOL, Phase, Reporter, SCROLL_VALUE_TOL,
    Snapshot, VALUE_TOL, Value, VecDeque, callback_to_value, colors_equal, json, node_to_value,
    opt_bool_value, opt_string_value, radii_equal, rect_to_value, rects_equal, values_equal,
};

// ── Snapshot diff ───────────────────────────────────────────────────────────

/// Diffs two snapshots, returning the mismatches and the number of left
/// nodes compared.
pub(super) fn diff_snapshots(
    file: &str,
    left: &Snapshot,
    right: &Snapshot,
    rect_eps: f64,
) -> Result<(Vec<Mismatch>, usize), String> {
    let mut mismatches = Vec::new();
    let mut reporter = Reporter::new(file, &mut mismatches);
    let mut nodes = 0usize;
    let mut right_queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (index, phase) in right.phases.iter().enumerate() {
        right_queues
            .entry(phase.phase.clone())
            .or_default()
            .push_back(index);
    }
    let mut matched_right = vec![false; right.phases.len()];
    for left_phase in &left.phases {
        let right_index = right_queues
            .get_mut(&left_phase.phase)
            .and_then(VecDeque::pop_front);
        if let Some(index) = right_index {
            matched_right[index] = true;
            diff_phase(
                &mut reporter,
                left_phase,
                &right.phases[index],
                rect_eps,
                &mut nodes,
            )?;
        } else {
            reporter.phase = Some(left_phase.phase.clone());
            reporter.node = None;
            let value = Value::String(left_phase.phase.clone());
            reporter.push(
                "missing_phase",
                Some("phase".to_owned()),
                value,
                Value::Null,
            );
        }
    }
    for (index, right_phase) in right.phases.iter().enumerate() {
        if !matched_right[index] {
            reporter.phase = Some(right_phase.phase.clone());
            reporter.node = None;
            let value = Value::String(right_phase.phase.clone());
            reporter.push(
                "missing_phase",
                Some("phase".to_owned()),
                Value::Null,
                value,
            );
        }
    }
    Ok((mismatches, nodes))
}

/// One node's alignment identity plus its normalized kind and text keys.
#[derive(Debug, Clone)]
pub(super) struct AlignedNode {
    alignment: String,
    parent_alignment: String,
    kind_norm: String,
    text_norm: String,
    label_norm: String,
}

impl AlignedNode {
    /// Text identity for content pairing: the normalized text, falling
    /// back to the normalized a11y label when the node carries no text
    /// (mirrors the effective-label fallback in `compare_matched_nodes`).
    /// Empty for fully-empty (textless, label-less) nodes.
    fn identity_norm(&self) -> &str {
        if self.text_norm.is_empty() {
            &self.label_norm
        } else {
            &self.text_norm
        }
    }
}

/// Matches the nodes of one phase and reports every mismatch.
fn diff_phase(
    reporter: &mut Reporter<'_>,
    left: &Phase,
    right: &Phase,
    rect_eps: f64,
    nodes: &mut usize,
) -> Result<(), String> {
    reporter.phase = Some(left.phase.clone());
    let left_aligned = compute_alignments(&left.nodes)?;
    let right_aligned = compute_alignments(&right.nodes)?;
    *nodes += left.nodes.len();

    let left_parents: HashSet<usize> = left.nodes.iter().filter_map(|node| node.parent).collect();
    let right_parents: HashSet<usize> = right.nodes.iter().filter_map(|node| node.parent).collect();
    let mut matched_left: Vec<Option<usize>> = vec![None; left.nodes.len()];
    let mut rescued_left = vec![false; left.nodes.len()];
    let mut matched_right = vec![false; right.nodes.len()];
    let mut right_queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (index, aligned) in right_aligned.iter().enumerate() {
        right_queues
            .entry(aligned.alignment.clone())
            .or_default()
            .push_back(index);
    }
    // Phase 1: key matches (exact `key:` alignment). Anonymous ordinal
    // matches run in phase 3, after the text-first phase.
    for (left_index, aligned) in left_aligned.iter().enumerate() {
        if !aligned.alignment.starts_with("key:") {
            continue;
        }
        let right_index = right_queues
            .get_mut(&aligned.alignment)
            .and_then(VecDeque::pop_front);
        if let Some(index) = right_index {
            matched_left[left_index] = Some(index);
            matched_right[index] = true;
        }
    }
    // Phase 2: text-bearing leaves pair by content within the same
    // parent alignment and kind, before the ordinal fallback can pair
    // them with empty phantom siblings (see `text_first_matches`).
    text_first_matches(
        &left_aligned,
        &right_aligned,
        &left_parents,
        &right_parents,
        &mut matched_left,
        &mut matched_right,
    );
    // Phase 3: ordinal fallback for the remaining exact alignments.
    // Right nodes claimed by the text-first phase are skipped in their
    // alignment queue.
    for (left_index, aligned) in left_aligned.iter().enumerate() {
        if matched_left[left_index].is_some() {
            continue;
        }
        let Some(queue) = right_queues.get_mut(&aligned.alignment) else {
            continue;
        };
        while let Some(index) = queue.pop_front() {
            if !matched_right[index] {
                matched_left[left_index] = Some(index);
                matched_right[index] = true;
                break;
            }
        }
    }
    // Phase 4: cross-kind rescue for whatever is left.
    rescue_matches(
        &left_aligned,
        &right_aligned,
        &mut matched_left,
        &mut rescued_left,
        &mut matched_right,
    );
    for (left_index, left_node) in left.nodes.iter().enumerate() {
        let aligned = &left_aligned[left_index];
        reporter.node = Some(aligned.alignment.clone());
        match matched_left[left_index] {
            Some(right_index) => compare_matched_nodes(
                reporter,
                left_node,
                &right.nodes[right_index],
                &aligned.kind_norm,
                &right_aligned[right_index].kind_norm,
                rescued_left[left_index],
                left_parents.contains(&left_index),
                right_parents.contains(&right_index),
                rect_eps,
            ),
            None => reporter.push("missing_node", None, node_to_value(left_node), Value::Null),
        }
    }
    for (right_index, right_node) in right.nodes.iter().enumerate() {
        if !matched_right[right_index] {
            reporter.node = Some(right_aligned[right_index].alignment.clone());
            reporter.push("extra_node", None, Value::Null, node_to_value(right_node));
        }
    }
    compare_callbacks(reporter, &left.callbacks, &right.callbacks);
    Ok(())
}

/// Pairs unmatched leaf nodes by parent alignment, normalized kind, and a
/// unique non-empty text identity on both sides.
///
/// Runs before the ordinal fallback so a fully-empty sibling (a phantom
/// widget one backend mounts ahead of its text-bearing siblings) cannot
/// steal the ordinal pairing of the node whose text matches. The empty node
/// then pairs ordinally only if a counterpart remains, or stays
/// missing/extra.
///
/// Pairs are same-kind by construction, so unlike rescue pairs they are not
/// reported as `kind` mismatches.
///
/// Leaves only: container text is a truncated descendant join, and pairing
/// containers out of ordinal order would orphan their children's parent
/// alignments (which embed the container's ordinal).
fn text_first_matches(
    left: &[AlignedNode],
    right: &[AlignedNode],
    left_parents: &HashSet<usize>,
    right_parents: &HashSet<usize>,
    matched_left: &mut [Option<usize>],
    matched_right: &mut [bool],
) {
    /// Groups unmatched leaf nodes by parent alignment, kind, and text
    /// identity.
    fn groups(
        aligned: &[AlignedNode],
        matched: &[bool],
        parents: &HashSet<usize>,
    ) -> HashMap<(String, String, String), Vec<usize>> {
        let mut groups: HashMap<(String, String, String), Vec<usize>> = HashMap::new();
        for (index, entry) in aligned.iter().enumerate() {
            let identity = entry.identity_norm();
            if !matched[index] && !identity.is_empty() && !parents.contains(&index) {
                let key = (
                    entry.parent_alignment.clone(),
                    entry.kind_norm.clone(),
                    identity.to_owned(),
                );
                groups.entry(key).or_default().push(index);
            }
        }
        groups
    }

    let left_matched: Vec<bool> = matched_left.iter().map(Option::is_some).collect();
    let left_groups = groups(left, &left_matched, left_parents);
    let right_groups = groups(right, matched_right, right_parents);
    for (key, left_group) in &left_groups {
        let [left_index] = left_group.as_slice() else {
            continue;
        };
        let Some(right_group) = right_groups.get(key) else {
            continue;
        };
        let [right_index] = right_group.as_slice() else {
            continue;
        };
        matched_left[*left_index] = Some(*right_index);
        matched_right[*right_index] = true;
    }
}

/// Pairs leftover nodes sharing a parent alignment and unique non-empty
/// normalized text on both sides; such pairs are later reported as
/// `kind` mismatches instead of missing + extra nodes.
fn rescue_matches(
    left: &[AlignedNode],
    right: &[AlignedNode],
    matched_left: &mut [Option<usize>],
    rescued_left: &mut [bool],
    matched_right: &mut [bool],
) {
    /// Groups unmatched nodes by parent alignment and normalized text.
    fn groups(aligned: &[AlignedNode], matched: &[bool]) -> HashMap<(String, String), Vec<usize>> {
        let mut groups: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (index, entry) in aligned.iter().enumerate() {
            if !matched[index] && !entry.text_norm.is_empty() {
                let key = (entry.parent_alignment.clone(), entry.text_norm.clone());
                groups.entry(key).or_default().push(index);
            }
        }
        groups
    }

    let left_matched: Vec<bool> = matched_left.iter().map(Option::is_some).collect();
    let right_matched: Vec<bool> = matched_right.to_vec();
    let left_groups = groups(left, &left_matched);
    let right_groups = groups(right, &right_matched);
    for (key, left_group) in &left_groups {
        let [left_index] = left_group.as_slice() else {
            continue;
        };
        let Some(right_group) = right_groups.get(key) else {
            continue;
        };
        let [right_index] = right_group.as_slice() else {
            continue;
        };
        matched_left[*left_index] = Some(*right_index);
        rescued_left[*left_index] = true;
        matched_right[*right_index] = true;
    }
}

/// Compares two matched nodes field by field and reports each difference.
fn compare_matched_nodes(
    reporter: &mut Reporter<'_>,
    left: &Node,
    right: &Node,
    left_kind_norm: &str,
    right_kind_norm: &str,
    rescued: bool,
    left_has_children: bool,
    right_has_children: bool,
    rect_eps: f64,
) {
    if rescued || left_kind_norm != right_kind_norm {
        let left_kind = Value::String(left.kind.clone());
        let right_kind = Value::String(right.kind.clone());
        reporter.push("kind", Some("kind".to_owned()), left_kind, right_kind);
    }
    let (la, ra) = (&left.a11y, &right.a11y);
    for (field, lv, rv) in [
        ("visible", left.visible, right.visible),
        ("a11y.disabled", la.disabled, ra.disabled),
        ("a11y.selected", la.selected, ra.selected),
    ] {
        if lv != rv {
            reporter.field(field, Value::Bool(lv), Value::Bool(rv));
        }
    }
    // Leaf text is compared exactly (after glyph normalization); container
    // text is a truncated descendant join whose caps differ per emitter.
    if !left_has_children
        && !right_has_children
        && normalize_text(left.text.as_deref()) != normalize_text(right.text.as_deref())
    {
        reporter.field(
            "text",
            opt_string_value(left.text.as_ref()),
            opt_string_value(right.text.as_ref()),
        );
    }
    // Effective label: an absent explicit label falls back to the
    // node's text (mirrors how the emitters derive labels), and
    // container labels are descendant joins — skipped like container
    // text.
    if !left_has_children && !right_has_children {
        let left_label = la.label.as_ref().or(left.text.as_ref());
        let right_label = ra.label.as_ref().or(right.text.as_ref());
        if normalize_text(left_label.map(String::as_str))
            != normalize_text(right_label.map(String::as_str))
        {
            reporter.field(
                "a11y.label",
                opt_string_value(left_label),
                opt_string_value(right_label),
            );
        }
    }
    compare_optional_bool_fields(reporter, left, right, left_has_children, right_has_children);
    let left_node_value = left.value.clone().unwrap_or(Value::Null);
    let right_node_value = right.value.clone().unwrap_or(Value::Null);
    // Scroll offsets are re-derived from each side's own content
    // extents (font-metric differences shift them by a few px).
    let value_tol = if left_kind_norm == "scroll" {
        SCROLL_VALUE_TOL
    } else {
        VALUE_TOL
    };
    let tolerant_fields = [
        (
            "rect",
            rects_equal(left.rect.as_ref(), right.rect.as_ref(), rect_eps),
            rect_to_value(left.rect.as_ref()),
            rect_to_value(right.rect.as_ref()),
        ),
        (
            "value",
            values_equal(&left_node_value, &right_node_value, value_tol),
            left_node_value,
            right_node_value,
        ),
        (
            "radius",
            radii_equal(left.radius.as_ref(), right.radius.as_ref()),
            left.radius.clone().unwrap_or(Value::Null),
            right.radius.clone().unwrap_or(Value::Null),
        ),
        (
            "opacity",
            !matches!((left.opacity, right.opacity), (Some(a), Some(b)) if (a - b).abs() > OPACITY_TOL),
            json!(left.opacity),
            json!(right.opacity),
        ),
    ];
    for (field, equal, left_value, right_value) in tolerant_fields {
        if !equal {
            reporter.field(field, left_value, right_value);
        }
    }
    for (field, lv, rv) in [
        ("bg", left.bg.as_ref(), right.bg.as_ref()),
        ("fg", left.fg.as_ref(), right.fg.as_ref()),
    ] {
        // Tier-2: only compare when both sides extracted a color.
        let equal = match (lv.map(String::as_str), rv.map(String::as_str)) {
            (Some(a), Some(b)) => colors_equal(a, b),
            _ => true,
        };
        if !equal {
            reporter.field(field, opt_string_value(lv), opt_string_value(rv));
        }
    }
}

/// Compares optional-bool fields (`a11y.toggled`/`expanded`, interaction
/// state).
///
/// A field is compared only when both sides report a value: a one-sided null
/// means that backend does not surface the state, not that it disagrees.
/// Hovered is additionally skipped for containers, where "pointer somewhere
/// inside" vs "not a hover-tracking widget" is not a disagreement.
fn compare_optional_bool_fields(
    reporter: &mut Reporter<'_>,
    left: &Node,
    right: &Node,
    left_has_children: bool,
    right_has_children: bool,
) {
    let (la, ra) = (&left.a11y, &right.a11y);
    let (li, ri) = (&left.interaction, &right.interaction);
    for (field, lv, rv) in [
        ("a11y.toggled", la.toggled, ra.toggled),
        ("a11y.expanded", la.expanded, ra.expanded),
    ] {
        if matches!((lv, rv), (Some(a), Some(b)) if a != b) {
            reporter.field(field, opt_bool_value(lv), opt_bool_value(rv));
        }
    }
    for (name, lv, rv) in [
        ("hovered", li.hovered, ri.hovered),
        ("pressed", li.pressed, ri.pressed),
        ("focused", li.focused, ri.focused),
        ("dragged", li.dragged, ri.dragged),
    ] {
        if name == "hovered" && (left_has_children || right_has_children) {
            continue;
        }
        if matches!((lv, rv), (Some(a), Some(b)) if a != b) {
            let field = format!("interaction.{name}");
            reporter.field(&field, opt_bool_value(lv), opt_bool_value(rv));
        }
    }
}

/// Reports the first diverging callback between two callback lists.
fn compare_callbacks(reporter: &mut Reporter<'_>, left: &[Callback], right: &[Callback]) {
    reporter.node = None;
    let common = left.len().min(right.len());
    let divergence = (0..common)
        .find(|&index| !callbacks_equal(&left[index], &right[index]))
        .or(if left.len() == right.len() {
            None
        } else {
            Some(common)
        });
    let Some(index) = divergence else {
        return;
    };
    let field = format!("callbacks[{index}]");
    let left_callback = left.get(index).map_or(Value::Null, callback_to_value);
    let right_callback = right.get(index).map_or(Value::Null, callback_to_value);
    let left_summary = json!({"index": index, "count": left.len(), "callback": left_callback});
    let right_summary = json!({"index": index, "count": right.len(), "callback": right_callback});
    reporter.push("callback", Some(field), left_summary, right_summary);
}

/// Whether two callbacks agree on event, identity, and payload.
fn callbacks_equal(left: &Callback, right: &Callback) -> bool {
    if left.event != right.event {
        return false;
    }
    // Identity is a wildcard when either side could not resolve it (the
    // Flutter side derives callbacks from expectations, which often name
    // the widget by type/text rather than by key).
    let keys_equal = match (&left.key, &right.key) {
        (Some(left_key), Some(right_key)) => left_key == right_key,
        _ => true,
    };
    let widgets_equal = match (&left.widget, &right.widget) {
        (Some(left_widget), Some(right_widget)) => left_widget == right_widget,
        _ => true,
    };
    // A null value on either side means that backend did not record a
    // payload (Flutter derives values from expectations, which often
    // declare none); only two present values are compared.
    let values_ok = matches!(
        (&left.value, &right.value),
        (Value::Null, _) | (_, Value::Null)
    ) || values_equal(&left.value, &right.value, VALUE_TOL);
    keys_equal && widgets_equal && values_ok
}

// ── Alignment ───────────────────────────────────────────────────────────────

/// Computes the alignment identity of every node in a phase.
pub(super) fn compute_alignments(nodes: &[Node]) -> Result<Vec<AlignedNode>, String> {
    let kind_norms: Vec<String> = nodes
        .iter()
        .map(|node| normalize_kind(&node.kind))
        .collect();
    let text_norms: Vec<String> = nodes
        .iter()
        .map(|node| normalize_text(node.text.as_deref()))
        .collect();
    let label_norms: Vec<String> = nodes
        .iter()
        .map(|node| normalize_text(node.a11y.label.as_deref()))
        .collect();
    let mut computer = AlignmentComputer {
        nodes,
        kind_norms: kind_norms.clone(),
        memo: vec![None; nodes.len()],
    };
    let mut alignments = Vec::with_capacity(nodes.len());
    for index in 0..nodes.len() {
        let mut visiting = HashSet::new();
        alignments.push(computer.alignment(index, &mut visiting)?);
    }
    let mut aligned = Vec::with_capacity(nodes.len());
    for index in 0..nodes.len() {
        let parent_alignment = computer.parent_alignment_of(index, &mut HashSet::new())?;
        aligned.push(AlignedNode {
            alignment: alignments[index].clone(),
            parent_alignment,
            kind_norm: kind_norms[index].clone(),
            text_norm: text_norms[index].clone(),
            label_norm: label_norms[index].clone(),
        });
    }
    Ok(aligned)
}

/// Memoizing computer for node alignment identities.
struct AlignmentComputer<'a> {
    nodes: &'a [Node],
    kind_norms: Vec<String>,
    memo: Vec<Option<String>>,
}

impl AlignmentComputer<'_> {
    /// Returns the cached or freshly computed alignment of one node,
    /// detecting parent cycles.
    fn alignment(&mut self, index: usize, visiting: &mut HashSet<usize>) -> Result<String, String> {
        if let Some(done) = &self.memo[index] {
            return Ok(done.clone());
        }
        if !visiting.insert(index) {
            return Err(format!("parent cycle involving node {index}"));
        }
        let result = self.alignment_inner(index, visiting);
        visiting.remove(&index);
        let alignment = result?;
        self.memo[index] = Some(alignment.clone());
        Ok(alignment)
    }

    /// Computes one node's alignment: its key, or an anonymous ordinal
    /// within its parent alignment and kind.
    fn alignment_inner(
        &mut self,
        index: usize,
        visiting: &mut HashSet<usize>,
    ) -> Result<String, String> {
        if let Some(key) = &self.nodes[index].key {
            return Ok(format!("key:{key}"));
        }
        let parent_alignment = self.parent_alignment_of(index, visiting)?;
        // The ordinal groups by (parent alignment, normalized kind)
        // only — deliberately not by text: container texts are
        // truncated descendant joins whose caps differ per emitter, so
        // including text in the alignment id would shift every later
        // sibling's id. Alignment ids therefore stay ordinal;
        // `text_first_matches` re-pairs text-bearing leaves by content
        // before this ordinal is used as a fallback, the rescue pass
        // still pairs leftovers by text, and leaf text itself is
        // compared as a field.
        let mut ordinal = 0usize;
        for earlier in 0..index {
            if self.nodes[earlier].key.is_some()
                || self.kind_norms[earlier] != self.kind_norms[index]
            {
                continue;
            }
            if self.parent_alignment_of(earlier, visiting)? == parent_alignment {
                ordinal += 1;
            }
        }
        Ok(format!(
            "anon:{parent_alignment}|{}|{ordinal}",
            self.kind_norms[index]
        ))
    }

    /// Whether this node is transparent for parent-alignment purposes:
    /// anonymous scroll containers and kind-less (`node`) containers
    /// exist on one side only (preview/internal scrollers, section
    /// cards), so descendants align against the nearest non-transparent
    /// ancestor instead of cascading minus/plus pairs. The transparent
    /// nodes themselves are still aligned and compared.
    fn is_transparent(&self, index: usize) -> bool {
        self.nodes[index].key.is_none() && matches!(self.kind_norms[index].as_str(), "" | "scroll")
    }

    /// Returns the alignment of the nearest non-transparent ancestor, or an
    /// empty string at the root.
    fn parent_alignment_of(
        &mut self,
        index: usize,
        visiting: &mut HashSet<usize>,
    ) -> Result<String, String> {
        let mut current = self.nodes[index].parent;
        // Bound the climb by the node count; a cycle longer than that
        // falls through to `alignment`, whose visiting set reports it.
        for _ in 0..=self.nodes.len() {
            match current {
                None => return Ok(String::new()),
                Some(parent) if parent >= self.nodes.len() => {
                    return Err(format!(
                        "node {index} has parent index {parent} out of range ({} nodes)",
                        self.nodes.len()
                    ));
                }
                Some(parent) if self.is_transparent(parent) => {
                    current = self.nodes[parent].parent;
                }
                Some(parent) => return self.alignment(parent, visiting),
            }
        }
        current.map_or_else(
            || Ok(String::new()),
            |parent| self.alignment(parent, visiting),
        )
    }
}

/// Normalizes a widget kind into the shared cross-backend vocabulary.
///
/// Normalization lowercases the kind, drops generic parameters
/// (`RadioGroup<int>`), removes separators (`TextField`/`text-field` →
/// `textfield`), strips `md3`/`cupertino` prefixes and
/// `widget`/`state`/`root`/`component` suffixes, then folds alias families
/// (`SingleChildScrollView`/`scroll` → `scroll`, any `*Button` → `button`,
/// `*Picker` → `picker`, …).
///
/// The aliases exist because the two emitters report native type names
/// (`FilledButton` vs the Bevy `button` marker mapping); identity still
/// comes from the alignment, this only keeps anonymous alignment and kind
/// reporting meaningful.
///
/// Three framework-family name pairs are folded the same way, each provable
/// from both emitters:
///
/// - Bevy's `Md3DropdownMenuState` maps to `dropdown` while Flutter reports
///   the `DropdownMenu<T>` widget type (`dropdownmenu` → `dropdown`).
/// - Bevy's Cupertino search field carries `CupertinoTextFieldState` and maps
///   to `text-field` while Flutter reports `CupertinoSearchTextField`
///   (`searchtextfield` → `textfield`).
/// - `RepaintBoundary` is a child-passthrough wrapper with no Bevy
///   counterpart (Bevy reports its keyed root container as `node`), so it
///   joins the wildcard wrapper group below.
///
/// Two further specific-name pairs are folded (WP-J, from the WP-A2
/// classification): Flutter `TabBar` (`tabbar`) → `tabs`, matching the Bevy
/// tab strip's kind in `kind_for`
/// (`.../parity_interaction_driver/snapshot/mod.rs:380`); the Flutter kind
/// is `runtimeType.toString()`
/// (`tools/md3_gallery_flutter/test/parity_snapshot.dart:687`) over the
/// `TabBar` built at
/// `tools/md3_gallery_flutter/lib/sections/navigation.dart:1371`, and
/// aliasing the `tabbar` spelling to `tabs` stays correct if the Bevy
/// emitter adopts that spelling while `tabs` remains its kind today.
/// Individual `Tab` nodes stay `tab`, distinct from `tabs`.
///
/// The Flutter gallery-private `_ContainmentStage` (normalized with its
/// leading underscore stripped, like every kind above) maps to wildcard `""`
/// like `RepaintBoundary`: it is a passthrough wrapper
/// (`tools/md3_gallery_flutter/lib/sections/containment.dart:2225,2238`)
/// with no widget family of its own, and Bevy carries the same parity key on
/// its plain stage node
/// (`crates/material-design-3-examples/src/gallery/containment.rs:310`; the
/// stage is a bare `Node` at `src/gallery/containment_extra.rs:466`,
/// reported as `node` by `kind_for` at `snapshot/mod.rs:451`).
///
/// Everything else from the A2 list stays classified-only and is
/// deliberately not folded here: `node`↔`Text`, the
/// `GestureDetector`/`Dismissible`/`CupertinoPicker` kind rows, the carousel
/// `SizedBox`, the stepper `KeyedSubtree`, `Wrap`/`Column` layout proxies,
/// and the time/date-picker gallery cards. Those are emitter/gallery-side
/// contracts (WP-B3), not differ aliases.
pub(super) fn normalize_kind(kind: &str) -> String {
    let lowered = kind.to_ascii_lowercase();
    let without_generics = lowered.split('<').next().unwrap_or(&lowered).to_owned();
    let mut normalized: String = without_generics
        .chars()
        .filter(|ch| !matches!(ch, '_' | '-' | ' '))
        .collect();
    while let Some(rest) = ["md3", "cupertino"].iter().find_map(|&prefix| {
        normalized
            .strip_prefix(prefix)
            .filter(|rest| !rest.is_empty())
            .map(str::to_owned)
    }) {
        normalized = rest;
    }
    while let Some(stripped) = ["widget", "state", "root", "component"]
        .iter()
        .find_map(|&suffix| {
            (normalized.len() > suffix.len() && normalized.ends_with(suffix))
                .then(|| normalized[..normalized.len() - suffix.len()].to_owned())
        })
    {
        normalized = stripped;
    }
    match normalized.as_str() {
        // Unspecified/wrapper kinds form one wildcard group; alignment
        // then falls back to document order within the parent.
        // `RepaintBoundary` is a framework passthrough wrapper (the
        // Flutter gallery root carries the shared parity key on it;
        // the Bevy root container reports `node`). `_ContainmentStage`
        // joins it for the same reason (see the doc above): a Flutter
        // gallery-private passthrough stage wrapper over the Bevy
        // plain stage node carrying the same key.
        "node" | "semantics" | "indexedsemantics" | "repaintboundary" | "containmentstage" => {
            String::new()
        }
        // Same widget family, two emitter names (see the doc above).
        "dropdownmenu" => "dropdown".to_owned(),
        "searchtextfield" => "textfield".to_owned(),
        "singlechildscrollview"
        | "customscrollview"
        | "listview"
        | "gridview"
        | "scrollview"
        | "scrollable" => "scroll".to_owned(),
        "segmentedbutton" | "segmentedcontrol" | "slidingsegmentedcontrol" => {
            "segmented".to_owned()
        }
        // Flutter `TabBar` vs the Bevy tab strip's `tabs` kind (see
        // the doc above); both spellings land on `tabs`.
        "tabbar" => "tabs".to_owned(),
        _ if normalized.ends_with("picker") => "picker".to_owned(),
        _ if normalized.ends_with("radiogroup") => "radio".to_owned(),
        _ if normalized.ends_with("button") => "button".to_owned(),
        _ => normalized,
    }
}

/// Normalizes node text for comparison.
///
/// Trims and collapses whitespace, drops icon-font Private Use Area
/// codepoints (`U+E000..=U+F8FF`, rendering artifacts rather than content
/// text — see the module doc), and strips one leading radio/segmented
/// indicator glyph (`●`, `○`, `◐`) that only one backend's label carries;
/// `None` normalizes to empty.
pub(super) fn normalize_text(text: Option<&str>) -> String {
    text.map_or_else(String::new, |text| {
        let without_private_use: String = text
            .chars()
            .filter(|ch| !matches!(ch, '\u{e000}'..='\u{f8ff}'))
            .collect();
        let mut words = without_private_use.split_whitespace();
        let mut first = words.next().unwrap_or_default();
        for glyph in ['●', '○', '◐'] {
            if let Some(rest) = first.strip_prefix(glyph) {
                first = rest;
                break;
            }
        }
        let first = first.trim();
        let mut parts: Vec<&str> = Vec::new();
        if !first.is_empty() {
            parts.push(first);
        }
        parts.extend(words);
        parts.join(" ")
    })
}
