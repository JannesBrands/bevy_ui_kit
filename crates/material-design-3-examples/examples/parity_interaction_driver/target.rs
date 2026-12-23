//! UI lookup helpers and type-only target resolution (text/a11y matching,
//! node rects, marker queries, scrollbar and tooltip resolution).

use std::collections::HashSet;

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use serde_json::Value;

use bevy_ui_foundation::ScrollViewScrollbarTrack;

use bevy_ui_material::components::communication::{
    Md3TooltipContent, Md3TooltipState, Md3TooltipSurface,
};
use bevy_ui_material::components::navigation::{
    Md3NavigationBarMarker, Md3NavigationDrawerMarker, Md3NavigationScrim, Md3TabsState,
};
use bevy_ui_material::components::selection::{
    Md3CheckboxState, Md3DatePickerState, Md3RadioButtonState, Md3SliderState, Md3SwitchState,
    Md3TimePickerState,
};
use bevy_ui_material::components::text_inputs::{
    Md3SearchBarContainer, Md3SearchClearButton, Md3TextFieldClearButton, Md3TextFieldState,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_cupertino::components::selection::{CupertinoSliderState, CupertinoSwitchState};

use crate::scenario::value_usize;

// -----------------------------------------------------------------------
// UI lookup helpers
// -----------------------------------------------------------------------

/// Logs `message` once per distinct key (target resolution retries for
/// several frames, so an unguarded warning would repeat per retry).
pub(crate) fn warn_once(key: String, message: String) {
    static WARNED: std::sync::OnceLock<std::sync::Mutex<HashSet<String>>> =
        std::sync::OnceLock::new();
    let warned = WARNED.get_or_init(|| std::sync::Mutex::new(HashSet::new()));
    let fresh = warned.lock().is_ok_and(|mut set| set.insert(key));
    if fresh {
        eprintln!("[parity-driver] WARN {message}");
    }
}

/// Whether `text` matches `needle` after trimming: exact equality, or a
/// substring match when `needle` is at least three bytes long.
pub(crate) fn text_matches(text: &str, needle: &str) -> bool {
    let text = text.trim();
    let needle = needle.trim();
    text == needle || (needle.len() >= 3 && text.contains(needle))
}

/// Exact (trimmed) equality, as opposed to the substring fallback in
/// [`text_matches`]: the top tier of target resolution.
pub(crate) fn text_is_exact(text: &str, needle: &str) -> bool {
    text.trim() == needle.trim()
}

/// Chooses among laid-out text candidates, best tier first.
///
/// `flags` holds `(strict_descendant_of_within, exact_text)` per candidate in
/// the caller's sort order (strict, exact, nearest-scope, reading order).
/// Tiers, best first: strict+exact, strict, exact. The first candidate in the
/// best non-empty tier wins (Flutter's `find.text(...).first` semantics
/// inside the `within` scope).
///
/// So an exact `"Allow"` resolves over substring hits like
/// `"Allow notifications?"`/`"Don't Allow"`, and an exact `"Elevated"`
/// resolves to the candidate nearest its caption instead of being declared
/// ambiguous over the disabled duplicate further down.
///
/// Substring-only candidates resolve only when unique; several substring hits
/// stay unresolved.
pub(crate) fn tier_choice(flags: &[(bool, bool)]) -> Option<usize> {
    if flags.is_empty() {
        return None;
    }
    for pass in 0..3 {
        let hit = flags.iter().position(|&(strict, exact)| match pass {
            0 => strict && exact,
            1 => strict,
            _ => exact,
        });
        if hit.is_some() {
            return hit;
        }
    }
    if flags.len() == 1 { Some(0) } else { None }
}

/// Whether an a11y meta's optional label matches `needle` via
/// [`text_matches`]; unlabelled metas never match.
pub(crate) fn a11y_matches(meta: &Md3A11yMeta, needle: &str) -> bool {
    meta.label
        .as_deref()
        .is_some_and(|label| text_matches(label, needle))
}

/// The `(centre, size)` of a matched entity, in logical pixels.
///
/// The centre comes from the matched node itself. For the size, the nearest
/// interactive ancestor (button, segment, slider, ...) wins when its centre is
/// plausible for the matched rect; otherwise the node's own size is used.
/// Returns `None` for hidden or not-yet-laid-out nodes so the caller can retry
/// on a later frame.
pub(crate) fn node_rect(
    start: Entity,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
    interactions: &Query<&Md3InteractionState>,
) -> Option<(Vec2, Vec2)> {
    // The matched entity's own node gives the exact visible centre (the
    // text/icon label or the container).  For the *size* used by fractional
    // drags, prefer the nearest interactive ancestor (button, segment,
    // slider, …) so `target_fraction` deltas cover the widget rather than
    // just its label.  The centre deliberately stays on the matched node:
    // ancestor transforms can belong to a different scroll/layout pass.
    let (transform, computed) = nodes.get(start).ok()?;
    let scale = computed.inverse_scale_factor;
    let center = transform.translation * scale;
    let own_size = computed.size() * scale;
    if own_size.x <= 0.0 && own_size.y <= 0.0 {
        // Hidden (`Display::None`) or not-yet-laid-out node: resolving
        // to its stale origin would click the wrong place. Let the
        // caller retry on a later frame once layout settles.
        return None;
    }
    let mut current = parents.get(start).ok().map(ChildOf::parent);
    // Only the nearest interactive ancestors (the button/slider/segment
    // the matched label belongs to, 1-2 hops up) may lend their size.
    // Walking further adopts page-sized containers (scroller root,
    // section bodies) whose size would put fractional drag starts on
    // completely different widgets.
    for _ in 0..2 {
        let Some(entity) = current else {
            break;
        };
        if interactions.contains(entity)
            && let Ok((ancestor_transform, computed)) = nodes.get(entity)
        {
            let ancestor_size = computed.size() * computed.inverse_scale_factor;
            // Only adopt the ancestor size when it is the widget the
            // matched label belongs to (button/slider/segment): its
            // centre must lie inside (or near) the matched node's own
            // rect. A page/section ancestor that merely carries
            // interaction state higher up has a far-away centre and a
            // huge size, which would put fractional drag starts
            // offscreen.
            let ancestor_center = ancestor_transform.translation * computed.inverse_scale_factor;
            let dx = (ancestor_center.x - center.x).abs();
            let dy = (ancestor_center.y - center.y).abs();
            let plausible = (own_size.x <= 0.0 || dx <= own_size.x * 0.75)
                && (own_size.y <= 0.0 || dy <= own_size.y * 0.75)
                && (own_size.x <= 0.0 || ancestor_size.x <= own_size.x * 8.0)
                && (own_size.y <= 0.0 || ancestor_size.y <= own_size.y * 8.0);
            if plausible {
                return Some((center, ancestor_size));
            }
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    Some((center, own_size))
}

/// Whether `entity` is `scope` itself or sits below it in the hierarchy
/// (bounded to 64 parent hops).
pub(crate) fn is_descendant_of(
    mut entity: Entity,
    scope: Entity,
    parents: &Query<&ChildOf>,
) -> bool {
    if entity == scope {
        return true;
    }
    for _ in 0..64 {
        let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
            return false;
        };
        if parent == scope {
            return true;
        }
        entity = parent;
    }
    false
}

/// Component-marker queries for type-only and Material-scrollbar target
/// resolution. Grouped into one `SystemParam` so `ReplayWorld` stays a
/// single nested parameter instead of growing a field per widget type.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct MarkerQueries<'w, 's> {
    /// Painted tooltip bubbles (their texts must not resolve as targets).
    pub(crate) tooltip_surfaces: Query<'w, 's, Entity, With<Md3TooltipSurface>>,
    /// Material scrollbar lanes spawned by `ScrollView::show_scrollbar`.
    pub(crate) md3_scrollbars: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<ScrollViewScrollbarTrack>,
    >,
    pub(crate) text_fields: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3TextFieldState>,
    >,
    pub(crate) switches: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3SwitchState>,
    >,
    /// Cupertino switch roots (`{"type":"CupertinoSwitch"}` targets).
    pub(crate) cupertino_switches: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<CupertinoSwitchState>,
    >,
    /// Cupertino slider states (thumb-start snapping for drags).
    pub(crate) cupertino_sliders: Query<'w, 's, &'static CupertinoSliderState>,
    pub(crate) checkboxes: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3CheckboxState>,
    >,
    pub(crate) radios: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3RadioButtonState>,
    >,
    pub(crate) sliders: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3SliderState,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
        With<Md3SliderState>,
    >,
    /// Time-picker roots (`{"type":"TimePickerDialog"}` scopes).
    pub(crate) time_pickers: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3TimePickerState>,
    >,
    /// Date-picker roots (`{"type":"CalendarDatePicker"}` scopes).
    pub(crate) date_pickers: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3DatePickerState>,
    >,
    /// Navigation-drawer roots (`{"type":"NavigationDrawer"}` scopes).
    pub(crate) navigation_drawers: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3NavigationDrawerMarker>,
    >,
    /// Modal drawer/rail scrims (`{"type":"DrawerController"}` targets:
    /// the Flutter stage finder resolves to the scrim-covered stage).
    pub(crate) nav_scrims: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3NavigationScrim>,
    >,
    /// Text-field clear buttons (`{"key":"text-field-clear"}` fallback:
    /// the button is spawned by the crate inside the field, so the
    /// gallery cannot tag it with a `ParityKey` at build time).
    pub(crate) text_clear_buttons: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3TextFieldClearButton>,
    >,
    /// Search clear buttons (`{"key":"search-clear"}` fallback).
    pub(crate) search_clear_buttons: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3SearchClearButton>,
    >,
    /// Tooltip trigger roots carrying `Md3TooltipState`
    /// (`{"tooltip": msg}` resolution and the `{"text": msg}` fallback:
    /// Flutter's `find.text` also matches `Tooltip.message`, and the
    /// state lives on the trigger root — see `attach_action_tooltip`).
    pub(crate) tooltips: Query<
        'w,
        's,
        (
            Entity,
            &'static Md3TooltipState,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
    >,
    /// Tab-bar roots (`{"type":"TabBar"}` within scopes).
    pub(crate) tab_bars: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3TabsState>,
    >,
    /// Navigation-bar roots (`{"type":"NavigationBar"}` within scopes;
    /// rails/drawers share `Md3NavigationState` but carry their own
    /// markers, so the bar marker picks exactly the bar).
    pub(crate) navigation_bars: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3NavigationBarMarker>,
    >,
    /// Collapsed search-bar containers (`{"type":"SearchBar"}` targets
    /// aim at the bar itself, not the search root whose centre sits
    /// inside the pinned-expanded suggestion panel).
    pub(crate) search_bars: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<Md3SearchBarContainer>,
    >,
}

/// Sorts `(entity, centre)` pairs top-to-bottom, then left-to-right —
/// the order Flutter's `find.byType(...).at(index)` enumerates widgets
/// in a vertical gallery layout.
pub(crate) fn sorted_by_position(mut items: Vec<(Entity, Vec2)>) -> Vec<(Entity, Vec2)> {
    items.sort_by(|left, right| {
        left.1
            .y
            .partial_cmp(&right.1.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                left.1
                    .x
                    .partial_cmp(&right.1.x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    items
}

/// `(entity, centre)` pairs for every entity carrying marker `T`, in query
/// order, skipping zero-size (hidden) candidates whenever any visible one
/// exists.
///
/// Section-filtered previews hide other sections with `Display::None` instead
/// of unmounting them (the Flutter gallery unmounts them), so index-based
/// finders must not count hidden markers.
pub(crate) fn marker_positions<T>(
    query: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<T>>,
) -> Vec<(Entity, Vec2)>
where
    T: Component,
{
    let all: Vec<(Entity, Vec2, bool)> = query
        .iter()
        .map(|(entity, transform, computed)| {
            let size = computed.size() * computed.inverse_scale_factor;
            (
                entity,
                transform.translation * computed.inverse_scale_factor,
                size.x > 0.0 && size.y > 0.0,
            )
        })
        .collect();
    // Section-filtered previews hide the other sections with
    // `Display::None` instead of unmounting them (the Flutter gallery
    // unmounts them), so index-based finders must skip zero-size
    // candidates whenever any visible one exists.
    let visible: Vec<(Entity, Vec2)> = all
        .iter()
        .filter(|(_, _, visible)| *visible)
        .map(|(entity, center, _)| (*entity, *center))
        .collect();
    if visible.is_empty() {
        all.into_iter()
            .map(|(entity, center, _)| (entity, center))
            .collect()
    } else {
        visible
    }
}

/// Slider candidates split by kind: range sliders carry
/// `Md3SliderKind::Range` on the same `Md3SliderState` component, so a
/// `Slider` target excludes them and vice versa.
pub(crate) fn slider_positions(
    markers: &MarkerQueries<'_, '_>,
    range: bool,
) -> Vec<(Entity, Vec2)> {
    let all: Vec<(Entity, Vec2, bool)> = markers
        .sliders
        .iter()
        .filter(|(_, state, _, _)| state.kind.is_range() == range)
        .map(|(entity, _, transform, computed)| {
            let size = computed.size() * computed.inverse_scale_factor;
            (
                entity,
                transform.translation * computed.inverse_scale_factor,
                size.x > 0.0 && size.y > 0.0,
            )
        })
        .collect();
    let visible: Vec<(Entity, Vec2)> = all
        .iter()
        .filter(|(_, _, visible)| *visible)
        .map(|(entity, center, _)| (*entity, *center))
        .collect();
    if visible.is_empty() {
        all.into_iter()
            .map(|(entity, center, _)| (entity, center))
            .collect()
    } else {
        visible
    }
}

/// Resolves a Material `{"type":"Scrollbar", ...}` target against the
/// `bevy_ui_foundation` scrollbar lanes the gallery spawns.
///
/// Without `near_text`, lanes are taken in reading order; `index` selects one
/// and `last` takes the final one.
///
/// With `near_text`, candidates are scored by their *owner* `ScrollView` (the
/// lane's parent), not by the lane centre.
///
/// The Flutter driver's `near_text` handling
/// (`parity_interaction_driver_test.dart`) scores the candidate widget by
/// `rect.top` relative to the caption: candidates starting below the caption
/// win by their gap below it, candidates starting above it are penalised by a
/// large constant.
///
/// In Bevy the lane centre is misleading: the page scroller's lane spans the
/// full page height, so its centre can sit just below a mid-page caption even
/// though the page starts far above it. The owner rect's top is instead the
/// structural start of the scrollable that follows the caption in document
/// order.
///
/// The demo lane directly under its caption therefore has the smallest
/// non-negative gap; the enclosing page lane (owner top above the caption) is
/// penalised. Ties break by owner top, then lane centre. `index` selects among
/// the scored candidates and `last` takes the final one, as in the generic
/// target resolution.
pub(crate) fn resolve_md3_scrollbar(
    object: &serde_json::Map<String, Value>,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
    markers: &MarkerQueries<'_, '_>,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
    _interactions: &Query<&Md3InteractionState>,
) -> Option<Entity> {
    let index = value_usize(object.get("index"), 0);
    let last = object.get("last").and_then(Value::as_bool) == Some(true);
    // Visible-filtered lanes with rects (mirrors `marker_positions`):
    // section-filtered previews hide other sections instead of
    // unmounting them, so index-based finders skip zero-size lanes
    // whenever any visible lane exists.
    let mut tracks: Vec<(Entity, Vec2, Vec2)> = markers
        .md3_scrollbars
        .iter()
        .map(|(entity, transform, computed)| {
            let scale = computed.inverse_scale_factor;
            (
                entity,
                transform.translation * scale,
                computed.size() * scale,
            )
        })
        .collect();
    if tracks.is_empty() {
        return None;
    }
    if tracks
        .iter()
        .any(|(_, _, size)| size.x > 0.0 && size.y > 0.0)
    {
        tracks.retain(|(_, _, size)| size.x > 0.0 && size.y > 0.0);
    }
    let near_text = object.get("near_text").and_then(Value::as_str);
    let Some(near_text) = near_text else {
        let ordered = sorted_by_position(
            tracks
                .into_iter()
                .map(|(entity, center, _)| (entity, center))
                .collect(),
        );
        if last {
            return ordered.last().map(|(entity, _)| *entity);
        }
        return ordered.get(index).map(|(entity, _)| *entity);
    };
    // The caption's own rect (Flutter `tester.getRect(find.text(...))`),
    // keeping only laid-out matches so hidden duplicates cannot win.
    let mut captions: Vec<(Entity, Vec2, Vec2)> = texts
        .iter()
        .filter_map(|(entity, text, transform, computed)| {
            if !text_matches(&text.0, near_text) {
                return None;
            }
            let scale = computed.inverse_scale_factor;
            let size = computed.size() * scale;
            if !(size.x > 0.0 && size.y > 0.0) {
                return None;
            }
            Some((entity, transform.translation * scale, size))
        })
        .collect();
    if captions.is_empty() {
        return None;
    }
    captions.sort_by(|left, right| {
        left.1
            .y
            .partial_cmp(&right.1.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                left.1
                    .x
                    .partial_cmp(&right.1.x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    let (_, caption_center, caption_size) = captions[0];
    let caption_top = caption_center.y - caption_size.y * 0.5;
    let caption_bottom = caption_center.y + caption_size.y * 0.5;
    // Score each lane by its owner ScrollView's rect: `following` and
    // the gap mirror the Flutter driver's `below`/`gap` formula, with
    // the owner top in place of the candidate rect top.
    let mut scored: Vec<(Entity, f32, f32, Vec2)> = tracks
        .into_iter()
        .map(|(track, track_center, track_size)| {
            let owner = parents
                .get(track)
                .ok()
                .map(ChildOf::parent)
                .unwrap_or(track);
            let (owner_center, owner_size) = nodes
                .get(owner)
                .map(|(transform, computed)| {
                    let scale = computed.inverse_scale_factor;
                    (transform.translation * scale, computed.size() * scale)
                })
                .unwrap_or((track_center, track_size));
            let (owner_center, owner_size) = if owner_size.x > 0.0 && owner_size.y > 0.0 {
                (owner_center, owner_size)
            } else {
                (track_center, track_size)
            };
            let owner_top = owner_center.y - owner_size.y * 0.5;
            let owner_bottom = owner_center.y + owner_size.y * 0.5;
            let following = owner_top >= caption_top - 1.0;
            let gap = if following {
                (owner_top - caption_bottom).abs()
            } else {
                100_000.0 + (caption_top - owner_bottom).abs()
            };
            let score = gap + (owner_center - caption_center).length() * 0.001;
            (track, score, owner_top, track_center)
        })
        .collect();
    if scored.is_empty() {
        return None;
    }
    scored.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                left.2
                    .partial_cmp(&right.2)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                left.3
                    .y
                    .partial_cmp(&right.3.y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                left.3
                    .x
                    .partial_cmp(&right.3.x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    if last {
        return scored.last().map(|(entity, _, _, _)| *entity);
    }
    // Out-of-range index is unresolved (no `first()` fallback): silently
    // aiming at the first lane would fake a green phase.
    scored.get(index).map(|(entity, _, _, _)| *entity)
}

/// Resolves a type-only target (`{"type":"TextField","index":n}` and
/// friends) that carries no text to match.
///
/// Label-carrying specs keep the generic text path unless an a11y label
/// matches. Otherwise the component-state marker query wins (the gallery
/// spawns those state components on the widget roots), with the a11y role as
/// fallback. Types without a queryable marker stay unresolved (the caller's
/// retry/fallback path applies, as before).
pub(crate) fn resolve_type_only_target(
    type_name: &str,
    object: &serde_json::Map<String, Value>,
    a11y: &Query<(Entity, &Md3A11yMeta, &UiGlobalTransform)>,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
    markers: &MarkerQueries<'_, '_>,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let index = value_usize(object.get("index"), 0);
    let needle = object
        .get("text")
        .or_else(|| object.get("label"))
        .or_else(|| object.get("tooltip"))
        .and_then(Value::as_str);
    if let Some(needle) = needle {
        let labelled: Vec<(Entity, Vec2)> = a11y
            .iter()
            .filter(|(_, meta, _)| a11y_matches(meta, needle))
            .map(|(entity, _, transform)| (entity, transform.translation))
            .collect();
        return sorted_by_position(labelled)
            .get(index)
            .map(|(entity, _)| *entity);
    }
    // Icon buttons carry no text label (only a glyph), so they are the
    // Button-role a11y nodes without any word-text descendant. The
    // generic Button role would also match every labelled common button
    // (control bar included), which Flutter's `byType(IconButton)` does
    // not.
    if type_name.contains("IconButton") {
        let mut labelled: HashSet<Entity> = HashSet::new();
        for (text_entity, text, _, _) in texts {
            if !text.0.chars().any(|ch| ch.is_alphabetic()) {
                continue;
            }
            let mut current = Some(text_entity);
            for _ in 0..8 {
                let Some(entity) = current else { break };
                labelled.insert(entity);
                current = parents.get(entity).ok().map(ChildOf::parent);
            }
        }
        let visible = |entity: Entity| {
            nodes.get(entity).map_or(false, |(_, computed)| {
                let size = computed.size() * computed.inverse_scale_factor;
                size.x > 0.0 && size.y > 0.0
            })
        };
        let candidates: Vec<(Entity, Vec2)> = a11y
            .iter()
            .filter(|(entity, meta, _)| {
                meta.role == Md3A11yRole::Button && !labelled.contains(entity) && visible(*entity)
            })
            .map(|(entity, _, transform)| (entity, transform.translation))
            .collect();
        if let Some((entity, _)) = sorted_by_position(candidates).get(index).copied() {
            return Some(entity);
        }
    }
    let candidates: Vec<(Entity, Vec2)> = if type_name.contains("RangeSlider") {
        slider_positions(markers, true)
    } else if type_name.contains("TextField") {
        marker_positions(&markers.text_fields)
    } else if type_name.contains("TabBar") {
        marker_positions(&markers.tab_bars)
    } else if type_name.contains("NavigationBar") {
        marker_positions(&markers.navigation_bars)
    } else if type_name.contains("SearchBar") {
        // Aim at the bar container, not the `Md3SearchState` root: the
        // root's rect spans bar + (statically pinned, expanded) panel,
        // so its centre lands on a suggestion row and the tap commits
        // that row instead of focusing the bar. Flutter's `SearchBar`
        // finder tap lands on the collapsed bar, which focuses it and
        // opens the view (`set_focused(true)` -> expanded).
        marker_positions(&markers.search_bars)
    } else if type_name.contains("Checkbox") {
        marker_positions(&markers.checkboxes)
    } else if type_name.contains("CupertinoSwitch") {
        marker_positions(&markers.cupertino_switches)
    } else if type_name.contains("Switch") {
        marker_positions(&markers.switches)
    } else if type_name.contains("Slider") {
        slider_positions(markers, false)
    } else if type_name.contains("TimePicker") {
        marker_positions(&markers.time_pickers)
    } else if type_name.contains("DatePicker") {
        marker_positions(&markers.date_pickers)
    } else if type_name.contains("NavigationDrawer") {
        marker_positions(&markers.navigation_drawers)
    } else if type_name.contains("DrawerController") {
        marker_positions(&markers.nav_scrims)
    } else if type_name.contains("Radio") && !type_name.contains("RadioGroup") {
        marker_positions(&markers.radios)
    } else {
        Vec::new()
    };
    if let Some((entity, _)) = sorted_by_position(candidates).get(index).copied() {
        return Some(entity);
    }
    let role = if type_name.contains("TextField") {
        Md3A11yRole::TextInput
    } else if type_name.contains("SearchBar") {
        Md3A11yRole::SearchBox
    } else if type_name.contains("Checkbox") {
        Md3A11yRole::Checkbox
    } else if type_name.contains("Switch") {
        Md3A11yRole::Switch
    } else if type_name.contains("Slider") {
        Md3A11yRole::Slider
    } else if type_name.contains("Radio") && !type_name.contains("RadioGroup") {
        Md3A11yRole::RadioButton
    } else {
        return None;
    };
    let candidates: Vec<(Entity, Vec2)> = a11y
        .iter()
        .filter(|(_, meta, _)| meta.role == role)
        .map(|(entity, _, transform)| (entity, transform.translation))
        .collect();
    sorted_by_position(candidates)
        .get(index)
        .map(|(entity, _)| *entity)
}

/// Whether `entity` sits inside a painted tooltip bubble. Bubble texts
/// match tooltip-text targets but are the *result* of hovering the
/// trigger, so resolving to them would aim at the hidden bubble instead
/// of the trigger widget.
pub(crate) fn is_in_tooltip_surface(
    mut entity: Entity,
    parents: &Query<&ChildOf>,
    markers: &MarkerQueries<'_, '_>,
) -> bool {
    for _ in 0..16 {
        if markers.tooltip_surfaces.contains(entity) {
            return true;
        }
        let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
            return false;
        };
        entity = parent;
    }
    false
}

/// Whether a tooltip state's message matches `needle`: the plain text,
/// or (for rich tooltips) the title or supporting text.
pub(crate) fn tooltip_message_matches(state: &Md3TooltipState, needle: &str) -> bool {
    match &state.content {
        Md3TooltipContent::Plain { text } => text_matches(text, needle),
        Md3TooltipContent::PlainRich {
            text,
            secondary_text,
        } => {
            text_matches(text, needle)
                || secondary_text
                    .as_deref()
                    .is_some_and(|secondary| text_matches(secondary, needle))
        }
        Md3TooltipContent::Rich {
            title,
            supporting_text,
        } => {
            title
                .as_deref()
                .is_some_and(|title| text_matches(title, needle))
                || text_matches(supporting_text, needle)
        }
        _ => false,
    }
}

/// Entities whose `Md3TooltipState` message matches `needle`, in reading
/// order. The state lives on the trigger root (`attach_action_tooltip`
/// inserts it there; the painted bubble is a `Md3TooltipSurface` child),
/// so the returned entity is the hover/press target Flutter's
/// `find.byTooltip` / `find.text` (on `Tooltip.message`) resolves to.
/// Owners in `Display::None` sections (zero-size nodes under a section
/// filter) are skipped whenever a visible owner exists, mirroring
/// `marker_positions`.
pub(crate) fn tooltip_owner_candidates(
    needle: &str,
    markers: &MarkerQueries<'_, '_>,
) -> Vec<Entity> {
    let all: Vec<(Entity, Vec2, bool)> = markers
        .tooltips
        .iter()
        .filter_map(|(entity, state, transform, computed)| {
            tooltip_message_matches(state, needle).then(|| {
                let size = computed.size() * computed.inverse_scale_factor;
                (
                    entity,
                    transform.translation * computed.inverse_scale_factor,
                    size.x > 0.0 && size.y > 0.0,
                )
            })
        })
        .collect();
    let visible: Vec<(Entity, Vec2)> = all
        .iter()
        .filter(|(_, _, visible)| *visible)
        .map(|(entity, center, _)| (*entity, *center))
        .collect();
    let candidates = if visible.is_empty() {
        all.into_iter()
            .map(|(entity, center, _)| (entity, center))
            .collect()
    } else {
        visible
    };
    sorted_by_position(candidates)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        Md3TooltipContent, Md3TooltipState, a11y_matches, sorted_by_position, text_is_exact,
        text_matches, tier_choice, tooltip_message_matches,
    };
    use bevy::prelude::*;
    use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap_or(Entity::PLACEHOLDER)
    }

    #[test]
    fn text_matches_exact_after_trim_and_long_needles_as_substrings() {
        assert!(text_matches("  Save  ", " Save"));
        assert!(text_matches("Save file", "Save"));
        assert!(text_matches("Save file", "ave fi"));
        assert!(text_matches("", ""));
        assert!(!text_matches("Save file", "Open"));
        assert!(!text_matches("Save file", "save"));
        // Needles shorter than three characters only match exactly, so a
        // two-letter needle cannot substring-match a longer label.
        assert!(!text_matches("Save", "av"));
        assert!(text_matches("OK", " OK "));
        assert!(!text_matches("Save", ""));
        assert!(!text_matches("", "x"));
    }

    #[test]
    fn text_is_exact_is_trimmed_equality_only() {
        assert!(text_is_exact("  Allow  ", "Allow"));
        assert!(text_is_exact("Allow", " Allow "));
        assert!(!text_is_exact("Allow notifications?", "Allow"));
        assert!(!text_is_exact("Don't Allow", "Allow"));
        assert!(!text_is_exact("allow", "Allow"));
    }

    #[test]
    fn tier_choice_prefers_strict_exact_then_exact_then_unique_substring() {
        // No candidates.
        assert_eq!(tier_choice(&[]), None);
        // Strict+exact wins over loose exact further down the order.
        assert_eq!(tier_choice(&[(false, true), (true, true)]), Some(1));
        // Strict (substring) wins over loose exact: `within` first.
        assert_eq!(tier_choice(&[(false, true), (true, false)]), Some(1));
        // Exact wins over substring hits ("Allow" over "Don't Allow").
        assert_eq!(
            tier_choice(&[(false, false), (false, false), (false, true)]),
            Some(2)
        );
        // First exact in sort order wins among exact duplicates
        // (nearest the scope caption / topmost).
        assert_eq!(tier_choice(&[(false, true), (false, true)]), Some(0));
        // Substring-only: unique resolves, several stay unresolved.
        assert_eq!(tier_choice(&[(false, false)]), Some(0));
        assert_eq!(tier_choice(&[(false, false), (false, false)]), None);
        assert_eq!(tier_choice(&[(true, false), (true, false)]), Some(0));
    }

    #[test]
    fn a11y_matches_delegates_to_the_optional_label() {
        let unlabelled = Md3A11yMeta::new(Md3A11yRole::Button);
        assert!(!a11y_matches(&unlabelled, "Save"));

        let labelled = Md3A11yMeta::new(Md3A11yRole::Button).with_label("Save file");
        assert!(a11y_matches(&labelled, "Save file"));
        assert!(a11y_matches(&labelled, "Save"));
        assert!(!a11y_matches(&labelled, "Delete"));
    }

    #[test]
    fn sorted_by_position_orders_top_to_bottom_then_left_to_right() {
        assert!(sorted_by_position(Vec::new()).is_empty());

        let (first, second, third) = (entity(1), entity(2), entity(3));
        let sorted = sorted_by_position(vec![
            (third, Vec2::new(10.0, 20.0)),
            (first, Vec2::new(5.0, 20.0)),
            (second, Vec2::new(50.0, 10.0)),
        ]);
        assert_eq!(
            sorted.iter().map(|(entity, _)| *entity).collect::<Vec<_>>(),
            vec![second, first, third]
        );
    }

    #[test]
    fn tooltip_message_matches_plain_and_rich_contents() {
        let mut plain = Md3TooltipState::default();
        plain.content = Md3TooltipContent::Plain {
            text: "Save file".to_owned(),
        };
        assert!(tooltip_message_matches(&plain, "Save file"));
        assert!(tooltip_message_matches(&plain, "Save"));
        assert!(!tooltip_message_matches(&plain, "Delete"));

        let mut rich = Md3TooltipState::default();
        rich.content = Md3TooltipContent::Rich {
            title: Some("Heading".to_owned()),
            supporting_text: "Long supporting text".to_owned(),
        };
        assert!(tooltip_message_matches(&rich, "Heading"));
        assert!(tooltip_message_matches(&rich, "supporting"));
        assert!(!tooltip_message_matches(&rich, "Absent"));

        // The default state is an empty plain tooltip and matches nothing.
        assert!(!tooltip_message_matches(
            &Md3TooltipState::default(),
            "Save"
        ));
    }
}
