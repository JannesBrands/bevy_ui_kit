//! Entity target resolution: `{"key": ...}` / text / type scenario targets
//! (including `ParityKey` lookup) to concrete entities and screen points.

use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use serde_json::Value;

use bevy_ui_material::components::actions::SegmentedButton;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_cupertino::components::containment::CupertinoActionSheetRoot;
use bevy_ui_cupertino::components::feedback::CupertinoScrollbarThumb;

use material_design_3_examples::gallery::*;

use crate::replay::TargetHit;
use crate::scenario::value_usize;
use crate::target::*;

/// Whether `spec` is an explicit coordinates target (`{"x":…, "y":…}` with
/// no key/text/type/tooltip/within selector, or a `[x, y]` pair). Only such
/// targets may use the screen-centre fallback in `build_phase_ops`; a
/// key/text/type target that fails to resolve is an error, not a centre
/// click. Mirrors the coordinates branch of [`resolve_target`].
pub(crate) fn is_coords_target(spec: &Value) -> bool {
    if let Some(object) = spec.as_object() {
        return object.get("x").and_then(Value::as_f64).is_some()
            && object.get("y").and_then(Value::as_f64).is_some()
            && !object.contains_key("key")
            && !object.contains_key("text")
            && !object.contains_key("label")
            && !object.contains_key("type")
            && !object.contains_key("tooltip")
            && !object.contains_key("within")
            && !object.contains_key("icon");
    }
    if let Some(list) = spec.as_array() {
        return list.len() >= 2
            && list.first().and_then(Value::as_f64).is_some()
            && list.get(1).and_then(Value::as_f64).is_some();
    }
    false
}

/// Logs (once) when a chosen entity was picked by substring text matching
/// rather than an exact match, so the fragility is visible in driver logs.
fn log_substring_choice(
    needle: &str,
    entity: Entity,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
) {
    if let Ok((_, text, _, _)) = texts.get(entity)
        && text.0.trim() != needle.trim()
        && text.0.trim().contains(needle.trim())
    {
        warn_once(
            format!("substring:{needle}@{entity:?}"),
            format!(
                "substring text target {needle:?} resolved to {:?} (entity {entity:?})",
                text.0.trim()
            ),
        );
    }
}

/// Resolves a scenario target spec to one entity.
///
/// String specs match text; object specs resolve `key`, `type`, `tooltip`
/// and `within` selectors, and fall back to a text, label or icon needle.
/// Laid-out candidates win over hidden ones, and ties are broken by the
/// tiered choice described in `tier_choice`.
pub(crate) fn resolve_entity(
    spec: &Value,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
    a11y: &Query<(Entity, &Md3A11yMeta, &UiGlobalTransform)>,
    segments: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<SegmentedButton>>,
    keys: &Query<(Entity, &ParityKey)>,
    scrollbars: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<CupertinoScrollbarThumb>>,
    action_sheets: &Query<
        (Entity, &UiGlobalTransform, &ComputedNode),
        With<CupertinoActionSheetRoot>,
    >,
    markers: &MarkerQueries<'_, '_>,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
    interactions: &Query<&Md3InteractionState>,
) -> Option<Entity> {
    let Some(object) = spec.as_object() else {
        if let Some(text) = spec.as_str() {
            let needle = text.to_owned();
            let mut matches: Vec<Entity> = texts
                .iter()
                .filter_map(|(entity, text, _, _)| {
                    (text_matches(&text.0, &needle)
                        && !is_in_tooltip_surface(entity, parents, markers))
                    .then_some(entity)
                })
                .collect();
            matches.sort_by(|left, right| {
                let rect = |entity: Entity| {
                    node_rect(entity, nodes, parents, interactions)
                        .map(|(center, _)| (center.y, center.x))
                        .unwrap_or((f32::MAX, f32::MAX))
                };
                rect(*left)
                    .partial_cmp(&rect(*right))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            // Tiered choice (see `tier_choice`): an exact laid-out
            // match resolves to the first exact hit even when
            // substring hits also exist; substring-only matches
            // resolve only when unique. Several laid-out substring
            // hits with no exact match stay unresolved.
            let visible: Vec<Entity> = matches
                .iter()
                .copied()
                .filter(|entity| node_rect(*entity, nodes, parents, interactions).is_some())
                .collect();
            let flags: Vec<(bool, bool)> = visible
                .iter()
                .map(|entity| {
                    let exact = texts
                        .get(*entity)
                        .is_ok_and(|(_, text, _, _)| text_is_exact(&text.0, &needle));
                    (false, exact)
                })
                .collect();
            let chosen = if let Some(index) = tier_choice(&flags) {
                visible.get(index).copied()
            } else if !visible.is_empty() {
                warn_once(
                    format!("ambiguous-string:{needle}"),
                    format!(
                        "ambiguous text target {needle:?}: {} laid-out matches, unresolved",
                        visible.len()
                    ),
                );
                return None;
            } else {
                // Nothing laid out yet: the caller's retry applies.
                matches.first().copied()
            };
            if let Some(entity) = chosen {
                log_substring_choice(&needle, entity, texts);
            }
            return chosen;
        }
        return None;
    };

    if let Some(key) = object.get("key").and_then(Value::as_str) {
        let within_entity = object.get("within").and_then(|within| {
            resolve_entity(
                within,
                texts,
                a11y,
                segments,
                keys,
                scrollbars,
                action_sheets,
                markers,
                nodes,
                parents,
                interactions,
            )
        });
        let scope = within_entity.map(|within_entity| {
            parents
                .get(within_entity)
                .ok()
                .map(ChildOf::parent)
                .unwrap_or(within_entity)
        });
        let mut candidates: Vec<Entity> = keys
            .iter()
            .filter(|(_, parity_key)| parity_key.0 == key)
            .map(|(entity, _)| entity)
            .collect();
        if candidates.is_empty() {
            // The clear buttons are spawned by the crate inside their
            // fields, so no gallery builder can tag them; resolve the
            // two known clear keys through their marker components
            // (visibility filtering in `marker_positions` leaves only
            // the focused owner's button).
            candidates = match key {
                "text-field-clear" => marker_positions(&markers.text_clear_buttons)
                    .into_iter()
                    .map(|(entity, _)| entity)
                    .collect(),
                "search-clear" => marker_positions(&markers.search_clear_buttons)
                    .into_iter()
                    .map(|(entity, _)| entity)
                    .collect(),
                _ => Vec::new(),
            };
        }
        candidates
            .retain(|entity| scope.is_none_or(|scope| is_descendant_of(*entity, scope, parents)));
        // Prefer laid-out candidates: hidden sections keep their
        // entities (with zero-size nodes) under a section filter.
        let visible: Vec<Entity> = candidates
            .iter()
            .copied()
            .filter(|entity| node_rect(*entity, nodes, parents, interactions).is_some())
            .collect();
        let laid_out = !visible.is_empty();
        if laid_out {
            candidates = visible;
        }
        candidates.sort_by(|left, right| {
            let strict = |entity: Entity| {
                within_entity.is_some_and(|within| is_descendant_of(entity, within, parents))
            };
            let rect = |entity: Entity| {
                node_rect(entity, nodes, parents, interactions)
                    .map(|(center, _)| (center.y, center.x))
                    .unwrap_or((f32::MAX, f32::MAX))
            };
            strict(*right).cmp(&strict(*left)).then_with(|| {
                rect(*left)
                    .partial_cmp(&rect(*right))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        // A `ParityKey` is expected to name one widget; several laid-out
        // matches are ambiguous and therefore unresolved (no first-wins).
        if laid_out && candidates.len() > 1 {
            warn_once(
                format!("ambiguous-key:{key}"),
                format!(
                    "ambiguous key target {key:?}: {} laid-out matches, unresolved",
                    candidates.len()
                ),
            );
            return None;
        }
        return candidates.first().copied();
    }

    if let Some(type_name) = object.get("type").and_then(Value::as_str)
        && type_name.contains("SegmentedButton")
    {
        let index = value_usize(object.get("index"), 0);
        let mut groups: Vec<(Entity, Vec2)> = segments
            .iter()
            .map(|(entity, transform, computed)| {
                (
                    entity,
                    transform.translation * computed.inverse_scale_factor,
                )
            })
            .filter(|(entity, _)| {
                // Hidden sections keep zero-size nodes under a filter;
                // Flutter unmounts them, so index finders skip them
                // whenever a visible segment exists.
                nodes.get(*entity).map_or(true, |(_, computed)| {
                    let size = computed.size() * computed.inverse_scale_factor;
                    size.x > 0.0 && size.y > 0.0
                })
            })
            .collect();
        groups.sort_by(|left, right| {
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
        return groups.get(index).map(|(entity, _)| *entity);
    }

    // Resolve to the thumb, not the track: the scenario drags the thumb
    // (fractional starts like x=0.99 are relative to the resolved rect),
    // and the track rect is only 3 dp wide with its height adopting
    // ancestor sizes, which put the press offscreen. The thumb's own
    // rect is the grabbable target the native scrollbar drag expects.
    if let Some(type_name) = object.get("type").and_then(Value::as_str)
        && type_name.contains("CupertinoScrollbar")
    {
        let index = value_usize(object.get("index"), 0);
        let mut bars: Vec<(Entity, Vec2)> = scrollbars
            .iter()
            .map(|(entity, transform, computed)| {
                (
                    entity,
                    transform.translation * computed.inverse_scale_factor,
                )
            })
            .filter(|(entity, _)| {
                nodes.get(*entity).map_or(true, |(_, computed)| {
                    let size = computed.size() * computed.inverse_scale_factor;
                    size.x > 0.0 && size.y > 0.0
                })
            })
            .collect();
        bars.sort_by(|left, right| {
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
        return bars.get(index).map(|(entity, _)| *entity);
    }

    if let Some(type_name) = object.get("type").and_then(Value::as_str)
        && type_name.contains("CupertinoActionSheet")
    {
        let index = value_usize(object.get("index"), 0);
        let mut sheets: Vec<(Entity, Vec2)> = action_sheets
            .iter()
            .map(|(entity, transform, computed)| {
                (
                    entity,
                    transform.translation * computed.inverse_scale_factor,
                )
            })
            .collect();
        sheets.sort_by(|left, right| {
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
        return sheets.get(index).map(|(entity, _)| *entity);
    }

    // Material scrollbar lanes and type-only targets (TextField,
    // SearchBar, Checkbox, Switch, Radio, Slider, RangeSlider). These
    // fall through to the generic text path when they do not resolve,
    // so a typed spec with a text needle keeps its legacy behaviour.
    if let Some(type_name) = object.get("type").and_then(Value::as_str)
        && (!type_name.contains("Cupertino") || type_name.contains("CupertinoSwitch"))
    {
        if type_name.contains("Scrollbar")
            && let Some(entity) =
                resolve_md3_scrollbar(object, texts, markers, nodes, parents, interactions)
        {
            return Some(entity);
        }
        if let Some(entity) =
            resolve_type_only_target(type_name, object, a11y, texts, markers, nodes, parents)
        {
            return Some(entity);
        }
    }

    // Tooltip specs name the trigger by its tooltip message. The
    // authoritative owner is the trigger root carrying `Md3TooltipState`
    // with that message (`attach_action_tooltip` inserts the state on
    // the button/FAB root; a FAB's a11y label is its icon name, not the
    // tooltip, so the previous a11y-only lookup missed it entirely).
    // Fall back to the a11y label below (which the icon-button builder
    // mirrors from `label`) for owners without a state component.
    if let Some(tooltip) = object.get("tooltip").and_then(Value::as_str)
        && !tooltip.is_empty()
    {
        let owners = tooltip_owner_candidates(tooltip, markers);
        if !owners.is_empty() {
            let tooltip_index = value_usize(object.get("index"), 0);
            if object.get("last").and_then(Value::as_bool) == Some(true) {
                return owners.last().copied();
            }
            // No index: Flutter's `find.byTooltip(...).first` semantics
            // (downstream `_phaseTargetRect` uses `finder.first`), so
            // the reading-order-first owner wins. Returning unresolved
            // here skipped every phase of `top_app_bar_long_press_tooltip`
            // (each app-bar variant carries a "More" tooltip).
            // Out-of-range index is unresolved (no `first()` fallback).
            return owners.get(tooltip_index).copied();
        }
        let mut matches: Vec<Entity> = a11y
            .iter()
            .filter_map(|(entity, meta, _)| {
                (meta.label.as_deref() == Some(tooltip)).then_some(entity)
            })
            .collect();
        matches.sort_by(|left, right| {
            let rect = |entity: Entity| {
                node_rect(entity, nodes, parents, interactions)
                    .map(|(center, _)| (center.y, center.x))
                    .unwrap_or((f32::MAX, f32::MAX))
            };
            rect(*left)
                .partial_cmp(&rect(*right))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if let Some(entity) = matches.first().copied() {
            return Some(entity);
        }
    }
    let text_needle: Option<String> = object
        .get("text")
        .or_else(|| object.get("label"))
        .or_else(|| object.get("tooltip"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            object
                .get("icon")
                .and_then(Value::as_str)
                .and_then(icon_glyph)
        });
    let Some(needle) = text_needle.as_deref() else {
        return None;
    };
    let index = value_usize(object.get("index"), 0);
    let within_entity = object.get("within").and_then(|within| {
        resolve_entity(
            within,
            texts,
            a11y,
            segments,
            keys,
            scrollbars,
            action_sheets,
            markers,
            nodes,
            parents,
            interactions,
        )
    });
    let scope = within_entity.map(|within_entity| {
        parents
            .get(within_entity)
            .ok()
            .map(ChildOf::parent)
            .unwrap_or(within_entity)
    });

    let mut candidates: Vec<Entity> = Vec::new();
    for (entity, text, _, _) in texts {
        if text_matches(&text.0, needle)
            && !is_in_tooltip_surface(entity, parents, markers)
            && scope.is_none_or(|scope| is_descendant_of(entity, scope, parents))
        {
            candidates.push(entity);
        }
    }
    if candidates.is_empty() {
        for (entity, meta, _) in a11y {
            if a11y_matches(meta, needle)
                && scope.is_none_or(|scope| is_descendant_of(entity, scope, parents))
            {
                candidates.push(entity);
            }
        }
    }
    // Prefer laid-out candidates: hidden sections keep their entities
    // (zero-size nodes) under a section filter, and the sort below puts
    // them last (`f32::MAX` rect), which breaks `last:true` (it would
    // pick a hidden duplicate instead of the last visible one).
    // Flutter unmounts filtered sections, so its finders only ever see
    // the visible matches. When nothing is laid out yet the full list
    // is kept so the caller's retry loop still applies.
    let visible: Vec<Entity> = candidates
        .iter()
        .copied()
        .filter(|entity| node_rect(*entity, nodes, parents, interactions).is_some())
        .collect();
    if visible.is_empty() {
        // No visible Text/a11y match: Flutter's `find.text` also
        // matches `Tooltip.message` (the message lives only in the
        // tooltip state, not on a visible Text node), so fall back to
        // the tooltip trigger owner carrying that message.
        let mut owners = tooltip_owner_candidates(needle, markers);
        owners.retain(|entity| scope.is_none_or(|scope| is_descendant_of(*entity, scope, parents)));
        if !owners.is_empty() {
            if object.get("last").and_then(Value::as_bool) == Some(true) {
                return owners.last().copied();
            }
            if !object.contains_key("index") && owners.len() > 1 {
                warn_once(
                    format!("ambiguous-tooltip-text:{needle}"),
                    format!(
                        "ambiguous tooltip-text target {needle:?}: {} owners, unresolved",
                        owners.len()
                    ),
                );
                return None;
            }
            // Out-of-range index is unresolved (no `first()` fallback).
            return owners.get(index).copied();
        }
    } else {
        candidates = visible;
    }
    // Exact matches win over substring matches, then the candidate nearest
    // to the `within` scope (wheel rows repeat their labels far outside the
    // visible drum), then the usual topmost/leftmost order.
    let scope_center = within_entity
        .and_then(|scope| node_rect(scope, nodes, parents, interactions).map(|(center, _)| center));
    candidates.sort_by(|left, right| {
        let exact = |entity: Entity| {
            texts
                .get(entity)
                .ok()
                .is_some_and(|(_, text, _, _)| text_is_exact(&text.0, needle))
                || a11y.get(entity).ok().is_some_and(|(_, meta, _)| {
                    meta.label
                        .as_deref()
                        .is_some_and(|label| text_is_exact(label, needle))
                })
        };
        // Strict descendants of the `within` widget win over mere
        // siblings under its parent (the loose scope only exists so a
        // segment-level scope can reach its sibling segments).
        let strict = |entity: Entity| {
            within_entity.is_some_and(|within| is_descendant_of(entity, within, parents))
        };
        strict(*right)
            .cmp(&strict(*left))
            .then_with(|| exact(*right).cmp(&exact(*left)))
            .then_with(|| {
                let distance = |entity: Entity| {
                    scope_center.map_or(0.0, |scope_center| {
                        node_rect(entity, nodes, parents, interactions)
                            .map(|(center, _)| center.distance_squared(scope_center))
                            .unwrap_or(f32::MAX)
                    })
                };
                distance(*left)
                    .partial_cmp(&distance(*right))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                let rect = |entity: Entity| {
                    node_rect(entity, nodes, parents, interactions)
                        .map(|(center, _)| (center.y, center.x))
                        .unwrap_or((f32::MAX, f32::MAX))
                };
                rect(*left)
                    .partial_cmp(&rect(*right))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    if object.get("last").and_then(Value::as_bool) == Some(true) {
        let chosen = candidates.last().copied();
        if let Some(entity) = chosen {
            log_substring_choice(needle, entity, texts);
        }
        return chosen;
    }
    // Tiered disambiguation (see `tier_choice`): with neither an
    // explicit `index` nor `last:true`, the best tier wins — strict
    // descendants of the `within` widget first, then exact text —
    // so exact hits resolve over substring duplicates further down
    // the gallery instead of being declared ambiguous. Substring-
    // only hits resolve only when unique; several laid-out substring
    // candidates stay unresolved. (When nothing is laid out yet the
    // caller's retry loop still applies via the index path below.)
    let any_laid_out = candidates
        .iter()
        .any(|entity| node_rect(*entity, nodes, parents, interactions).is_some());
    if any_laid_out && !object.contains_key("index") {
        let flags: Vec<(bool, bool)> = candidates
            .iter()
            .map(|entity| {
                let strict =
                    within_entity.is_some_and(|within| is_descendant_of(*entity, within, parents));
                let exact = texts
                    .get(*entity)
                    .is_ok_and(|(_, text, _, _)| text_is_exact(&text.0, needle))
                    || a11y.get(*entity).is_ok_and(|(_, meta, _)| {
                        meta.label
                            .as_deref()
                            .is_some_and(|label| text_is_exact(label, needle))
                    });
                (strict, exact)
            })
            .collect();
        let Some(choice) = tier_choice(&flags) else {
            warn_once(
                format!("ambiguous-text:{needle}"),
                format!(
                    "ambiguous text target {needle:?}: {} candidates, unresolved",
                    candidates.len()
                ),
            );
            return None;
        };
        let chosen = candidates.get(choice).copied();
        if let Some(entity) = chosen {
            log_substring_choice(needle, entity, texts);
        }
        return chosen;
    }
    // Out-of-range index is unresolved (no `first()` fallback).
    let chosen = candidates.get(index).copied();
    if let Some(entity) = chosen {
        log_substring_choice(needle, entity, texts);
    }
    chosen
}

/// Maps a Flutter `Icons.*` scenario name to the Material Symbols glyph
/// character the Bevy gallery renders for the same icon, so `{"icon":…}`
/// targets resolve through the text query like `find.byIcon` does.
fn icon_glyph(icon: &str) -> Option<String> {
    let base = icon.rsplit('.').next().unwrap_or(icon);
    let base = base
        .strip_suffix("_outlined")
        .or_else(|| base.strip_suffix("_filled"))
        .or_else(|| base.strip_suffix("_rounded"))
        .or_else(|| base.strip_suffix("_sharp"))
        .unwrap_or(base);
    let glyph = match base.to_ascii_lowercase().as_str() {
        "close" => '\u{e5cd}',
        "calendar_today" => '\u{e935}',
        "home" => '\u{e88a}',
        "settings" => '\u{e8b8}',
        "person" => '\u{e7fd}',
        "favorite" => '\u{e87d}',
        "star" => '\u{e838}',
        "check" => '\u{e5ca}',
        "add" => '\u{e145}',
        "delete" => '\u{e872}',
        "edit" => '\u{e254}',
        "search" => '\u{e8b6}',
        "menu" => '\u{e5d2}',
        "more_vert" => '\u{e5d4}',
        "arrow_back" => '\u{e5c4}',
        "arrow_forward" => '\u{e5c8}',
        "expand_more" => '\u{e5cf}',
        "expand_less" => '\u{e5ce}',
        "info" => '\u{e88e}',
        "warning" => '\u{e002}',
        "refresh" => '\u{e5d5}',
        "schedule" => '\u{e8b5}',
        "done" => '\u{e876}',
        "play_arrow" => '\u{e037}',
        "pause" => '\u{e034}',
        "remove" => '\u{e15b}',
        _ => return None,
    };
    Some(glyph.to_string())
}

/// Resolves a target spec to a `TargetHit`.
///
/// Bare `x`/`y` specs resolve directly to a screen point; everything else
/// goes through `resolve_entity` and reports the entity's centre and size.
pub(crate) fn resolve_target(
    spec: &Value,
    window: Vec2,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
    a11y: &Query<(Entity, &Md3A11yMeta, &UiGlobalTransform)>,
    segments: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<SegmentedButton>>,
    keys: &Query<(Entity, &ParityKey)>,
    scrollbars: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<CupertinoScrollbarThumb>>,
    action_sheets: &Query<
        (Entity, &UiGlobalTransform, &ComputedNode),
        With<CupertinoActionSheetRoot>,
    >,
    markers: &MarkerQueries<'_, '_>,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
    interactions: &Query<&Md3InteractionState>,
) -> Option<TargetHit> {
    if let Some(object) = spec.as_object()
        && object.contains_key("x")
        && object.contains_key("y")
        && !object.contains_key("key")
        && !object.contains_key("text")
        && !object.contains_key("type")
        && !object.contains_key("tooltip")
        && !object.contains_key("within")
        && !object.contains_key("label")
        && !object.contains_key("icon")
    {
        let (x, y) = point_pair(spec, window, None)?;
        return Some(TargetHit {
            entity: Entity::PLACEHOLDER,
            center: Vec2::new(x, y),
            size: Vec2::splat(24.0),
        });
    }
    let entity = resolve_entity(
        spec,
        texts,
        a11y,
        segments,
        keys,
        scrollbars,
        action_sheets,
        markers,
        nodes,
        parents,
        interactions,
    )?;
    let (center, size) = node_rect(entity, nodes, parents, interactions)?;
    Some(TargetHit {
        entity,
        center,
        size,
    })
}

/// Extracts an `(x, y)` point from a coordinate spec.
///
/// Object specs may name a `space` (or `units`): `fraction`, `normalized`,
/// `normalised` and `relative` scale by the window, while `target_fraction`
/// maps into a reference `(centre, size)` rect. Arrays and numeric strings
/// fall back to their first two numbers.
pub(crate) fn point_pair(
    spec: &Value,
    window: Vec2,
    reference: Option<(Vec2, Vec2)>,
) -> Option<(f32, f32)> {
    if let Some(object) = spec.as_object() {
        let x = object.get("x").and_then(Value::as_f64)? as f32;
        let y = object.get("y").and_then(Value::as_f64)? as f32;
        let space = object
            .get("space")
            .or_else(|| object.get("units"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if matches!(space, "fraction" | "normalized" | "normalised" | "relative") {
            return Some((x * window.x, y * window.y));
        }
        if matches!(space, "target_fraction")
            && let Some((center, size)) = reference
        {
            return Some((center.x + (x - 0.5) * size.x, center.y + (y - 0.5) * size.y));
        }
        return Some((x, y));
    }
    if let Some(list) = spec.as_array()
        && list.len() >= 2
    {
        return Some((list[0].as_f64()? as f32, list[1].as_f64()? as f32));
    }
    if let Some(text) = spec.as_str() {
        let numbers: Vec<f32> = text
            .split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == '-'))
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<f32>().ok())
            .collect();
        if numbers.len() >= 2 {
            return Some((numbers[0], numbers[1]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{icon_glyph, is_coords_target, point_pair};
    use bevy::prelude::Vec2;
    use serde_json::json;

    #[test]
    fn is_coords_target_accepts_only_bare_coordinate_specs() {
        assert!(is_coords_target(&json!({"x": 10, "y": 20})));
        assert!(is_coords_target(&json!([10, 20])));
        assert!(is_coords_target(&json!([10.5, 20, 99])));
        // Any selector disqualifies the coordinates fallback.
        for selector in ["key", "text", "label", "type", "tooltip", "within", "icon"] {
            assert!(
                !is_coords_target(&json!({"x": 10, "y": 20, selector: "Save"})),
                "selector {selector} must disqualify the coordinates target"
            );
        }
        assert!(!is_coords_target(&json!({"x": 10})));
        assert!(!is_coords_target(&json!({"x": "10", "y": 20})));
        assert!(!is_coords_target(&json!([10])));
        assert!(!is_coords_target(&json!(["10", 20])));
        assert!(!is_coords_target(&json!("10, 20")));
        assert!(!is_coords_target(&json!(42)));
        assert!(!is_coords_target(&json!(null)));
    }

    #[test]
    fn icon_glyph_maps_flutter_icon_names_and_strips_style_suffixes() {
        assert_eq!(icon_glyph("Icons.close").as_deref(), Some("\u{e5cd}"));
        assert_eq!(icon_glyph("home").as_deref(), Some("\u{e88a}"));
        assert_eq!(
            icon_glyph("Icons.home_outlined").as_deref(),
            Some("\u{e88a}")
        );
        assert_eq!(icon_glyph("Icons.star_filled").as_deref(), Some("\u{e838}"));
        assert_eq!(
            icon_glyph("Icons.SEARCH_sharp").as_deref(),
            Some("\u{e8b6}")
        );
        assert_eq!(
            icon_glyph("Icons.play_arrow_rounded").as_deref(),
            Some("\u{e037}")
        );
        assert_eq!(icon_glyph("Icons.no_such_icon"), None);
        assert_eq!(icon_glyph(""), None);
    }

    #[test]
    fn point_pair_resolves_absolute_fractional_and_target_fraction_spaces() {
        let window = Vec2::new(200.0, 100.0);
        let reference = Some((Vec2::new(100.0, 50.0), Vec2::new(40.0, 20.0)));

        assert_eq!(
            point_pair(&json!({"x": 10, "y": 20}), window, None),
            Some((10.0, 20.0))
        );
        for space in ["fraction", "normalized", "normalised", "relative"] {
            assert_eq!(
                point_pair(&json!({"x": 0.25, "y": 0.5, "space": space}), window, None),
                Some((50.0, 50.0)),
                "space {space} must scale by the window"
            );
        }
        assert_eq!(
            point_pair(
                &json!({"x": 1.0, "y": 0.0, "space": "target_fraction"}),
                window,
                reference,
            ),
            Some((120.0, 40.0))
        );
        // Without a reference rect, target_fraction falls back to absolute.
        assert_eq!(
            point_pair(
                &json!({"x": 1.0, "y": 0.0, "space": "target_fraction"}),
                window,
                None,
            ),
            Some((1.0, 0.0))
        );
        assert_eq!(point_pair(&json!({"x": 10}), window, None), None);
        assert_eq!(
            point_pair(&json!([3, 4, 99]), window, None),
            Some((3.0, 4.0))
        );
        assert_eq!(point_pair(&json!([3]), window, None), None);
        assert_eq!(point_pair(&json!(["a", 4]), window, None), None);
        assert_eq!(
            point_pair(&json!("10, 20"), window, None),
            Some((10.0, 20.0))
        );
        assert_eq!(
            point_pair(&json!("(12.5, -3)"), window, None),
            Some((12.5, -3.0))
        );
        assert_eq!(point_pair(&json!("just text"), window, None), None);
        assert_eq!(point_pair(&json!(null), window, None), None);
    }
}
