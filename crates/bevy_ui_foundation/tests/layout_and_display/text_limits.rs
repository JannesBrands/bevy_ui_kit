//! Text limits tests, split from `layout_and_display`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::ui::{Node, Val, widget::Text};
use bevy_ui_foundation::prelude::*;

use super::common::{children_of, spawn_root, test_app_with_ui, text_content};

/// Number of lines Bevy's shaping produced for an entity at its current
/// laid-out bounds.
fn shaped_line_count(app: &App, entity: Entity) -> usize {
    use bevy::text::ComputedTextBlock;
    app.world()
        .entity(entity)
        .get::<ComputedTextBlock>()
        .expect("shaped text block")
        .buffer()
        .lines()
        .count()
}

/// Pins an entity's node to a fixed logical width so its text wraps/clips
/// against a real bound instead of shrink-wrapping.
fn constrain_width(app: &mut App, entity: Entity, width: f32) {
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Node>()
        .expect("UI node")
        .width = Val::Px(width);
}

/// Reads a span child's [`bevy::text::TextSpan`] string.
fn span_text(app: &App, entity: Entity) -> String {
    app.world()
        .entity(entity)
        .get::<bevy::text::TextSpan>()
        .expect("span text")
        .0
        .clone()
}

/// Concatenates the root [`Text`] and its direct span children, in
/// spawn order (the flat multi-section shape these tests author).
fn section_texts(app: &App, entity: Entity) -> Vec<String> {
    let mut texts = vec![text_content(app, entity).expect("root text")];
    for child in children_of(app, entity) {
        texts.push(span_text(app, child));
    }
    texts
}

/// Real-layout app plus a loaded font handle. `UiFoundationPlugin`'s Bevy
/// feature set does not enable `bevy_text`'s embedded default font, so
/// headless shaping needs an explicit font asset (the workspace Roboto).
fn font_test_app() -> (App, Handle<bevy::text::Font>) {
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    (app, font)
}

#[test]
fn ui_text_limits_ellipsis_truncates_to_max_lines_in_constrained_bounds() {
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let entity = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .max_lines(2)
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, entity, 120.0);
    for _ in 0..6 {
        app.update();
    }

    let text = text_content(&app, entity).expect("text component");
    assert!(
        text.ends_with('\u{2026}'),
        "expected ellipsis-terminated truncation, got {text:?}"
    );
    assert!(
        text.len() < original.len(),
        "truncated text must be shorter than the original: {text:?}"
    );
    assert!(
        shaped_line_count(&app, entity) <= 2,
        "shaped lines must respect max_lines=2"
    );

    // The authored original is preserved for restoration, and the rewriting
    // is idempotent: further frames leave the applied string untouched.
    let state = app
        .world()
        .entity(entity)
        .get::<UiTextTruncationState>()
        .expect("truncation state recorded");
    assert_eq!(state.original(), original);
    assert_eq!(state.applied(), text);
    app.update();
    app.update();
    assert_eq!(text_content(&app, entity).expect("text component"), text);
}

#[test]
fn ui_text_limits_clip_visible_and_no_wrap_policies() {
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let clipped = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font.clone())
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Clip),
    );
    let visible = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font.clone())
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Visible),
    );
    let no_wrapped = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .no_wrap()
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, clipped, 100.0);
    constrain_width(&mut app, visible, 100.0);
    constrain_width(&mut app, no_wrapped, 100.0);
    for _ in 0..6 {
        app.update();
    }

    let clipped_text = text_content(&app, clipped).expect("text component");
    assert!(
        !clipped_text.contains('\u{2026}'),
        "clip must not add an ellipsis: {clipped_text:?}"
    );
    assert!(
        clipped_text.len() < original.len(),
        "clip must drop the overflowing lines: {clipped_text:?}"
    );
    assert!(
        shaped_line_count(&app, clipped) <= 1,
        "clipped text must fit on one shaped line"
    );

    assert_eq!(
        text_content(&app, visible).expect("text component"),
        original,
        "visible+maxLines=1 shapes one NoWrap line, which paints past the width without a width cut"
    );

    let no_wrap_text = text_content(&app, no_wrapped).expect("text component");
    assert!(
        no_wrap_text.ends_with('\u{2026}'),
        "no-wrap width overflow must ellipsize: {no_wrap_text:?}"
    );
    assert!(
        shaped_line_count(&app, no_wrapped) <= 1,
        "no-wrap truncated text must stay on one shaped line"
    );
}

#[test]
fn visible_overflow_caps_at_max_lines_without_marker_and_never_width_cuts() {
    // WP-24-1/TXT-01: Flutter caps at `maxLines` for every overflow
    // policy (`rendering/paragraph.dart:998-1000` — `visible` only
    // disables clipping, `didExceedMaxLines` still omits lines past
    // the cap), so `Visible` takes the clip-form line cut without a
    // marker; a `NoWrap` width overflow is never cut.
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let capped = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font.clone())
            .size(16.0)
            .max_lines(2)
            .overflow(UiTextOverflow::Visible),
    );
    let unwrapped = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .no_wrap()
            .overflow(UiTextOverflow::Visible),
    );
    constrain_width(&mut app, capped, 120.0);
    constrain_width(&mut app, unwrapped, 100.0);
    for _ in 0..8 {
        app.update();
    }

    let capped_text = text_content(&app, capped).expect("text component");
    assert!(
        capped_text.len() < original.len(),
        "visible must cap at max_lines=2: {capped_text:?}"
    );
    assert!(
        original.starts_with(&capped_text),
        "the visible cap keeps a marker-free prefix: {capped_text:?}"
    );
    assert!(
        !capped_text.contains('\u{2026}'),
        "visible adds no ellipsis marker: {capped_text:?}"
    );
    assert!(
        shaped_line_count(&app, capped) <= 2,
        "visible cap must respect max_lines=2"
    );
    let state = app
        .world()
        .entity(capped)
        .get::<UiTextTruncationState>()
        .expect("truncation state recorded");
    assert_eq!(
        state.original(),
        original,
        "the authored original is preserved"
    );

    assert_eq!(
        text_content(&app, unwrapped).expect("text component"),
        original,
        "a NoWrap line under visible paints past the bounds, never width-cut"
    );

    // Widening past the cap restores the full authored text.
    constrain_width(&mut app, capped, 2000.0);
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(
        text_content(&app, capped).expect("text component"),
        original,
        "widened bounds must restore the visible-capped original"
    );
}

#[test]
fn ui_text_limits_restore_original_when_bounds_widen_and_follow_user_edits() {
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let entity = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, entity, 100.0);
    for _ in 0..6 {
        app.update();
    }
    assert!(
        text_content(&app, entity)
            .expect("text component")
            .ends_with('\u{2026}'),
        "narrow bounds must truncate"
    );

    // Widening restores the full authored text once it fits again.
    constrain_width(&mut app, entity, 2000.0);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        text_content(&app, entity).expect("text component"),
        original,
        "widened bounds must restore the original text"
    );

    // Narrowing again re-truncates from the preserved original.
    constrain_width(&mut app, entity, 100.0);
    for _ in 0..6 {
        app.update();
    }
    assert!(
        text_content(&app, entity)
            .expect("text component")
            .ends_with('\u{2026}'),
        "re-narrowed bounds must truncate again"
    );

    // A host edit to `Text` becomes the new authored original.
    let edited = "one two three four five six seven eight nine ten eleven";
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Text>()
        .expect("text component")
        .0 = edited.to_owned();
    for _ in 0..6 {
        app.update();
    }
    let state = app
        .world()
        .entity(entity)
        .get::<UiTextTruncationState>()
        .expect("truncation state recorded");
    assert_eq!(state.original(), edited, "the edit replaces the original");
    let edited_text = text_content(&app, entity).expect("text component");
    assert!(
        edited_text.ends_with('\u{2026}'),
        "edited text must be truncated against the narrow bounds: {edited_text:?}"
    );
    assert!(
        shaped_line_count(&app, entity) <= 1,
        "edited text must respect max_lines=1"
    );
}

#[test]
fn max_lines_one_spawns_no_wrap_and_clip_no_wrap_registers_limits() {
    // Flutter `widgets/text.dart:670-671`: "If this is 1, text will
    // not wrap" — `maxLines: 1` shapes as a single no-wrap line from
    // the first layout, even with soft wrapping enabled.
    use bevy::text::{LineBreak, TextLayout};
    let (mut app, font) = font_test_app();

    let one = spawn_root(
        &mut app,
        UiText::new("alpha beta")
            .font(font.clone())
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis),
    );
    assert_eq!(
        app.world()
            .entity(one)
            .get::<TextLayout>()
            .expect("layout")
            .linebreak,
        LineBreak::NoWrap,
        "max_lines=1 must not wrap"
    );
    assert!(
        app.world().entity(one).get::<UiTextLimits>().is_some(),
        "max_lines=1 registers limits"
    );

    let wrapped = spawn_root(
        &mut app,
        UiText::new("alpha beta").font(font.clone()).max_lines(2),
    );
    assert_eq!(
        app.world()
            .entity(wrapped)
            .get::<TextLayout>()
            .expect("layout")
            .linebreak,
        LineBreak::WordBoundary,
        "max_lines=2 keeps soft wrapping"
    );

    // WP-10/T08: `Clip` + `NoWrap` without `max_lines` overflows by
    // width alone, so spawn must register limits for it too (before,
    // only `max_lines.is_some() || overflow != Clip` registered).
    let clip_no_wrap = spawn_root(
        &mut app,
        UiText::new("alpha beta")
            .font(font.clone())
            .no_wrap()
            .overflow(UiTextOverflow::Clip),
    );
    let limits = app
        .world()
        .entity(clip_no_wrap)
        .get::<UiTextLimits>()
        .expect("clip+no-wrap registers limits");
    assert_eq!(limits.max_lines, None);
    assert_eq!(limits.overflow, UiTextOverflow::Clip);

    // The unconstrained default stays limit-free (no state, no rewrite).
    let plain = spawn_root(&mut app, UiText::new("alpha beta").font(font));
    assert!(
        app.world().entity(plain).get::<UiTextLimits>().is_none(),
        "plain wrapping clip text needs no limits record"
    );
}

#[test]
fn ellipsis_trims_exactly_for_a_proportional_font_via_probe_advance() {
    // Roboto at 16px measures `W`=14.20, `i`=3.88, `…`=10.70
    // (Bevy shaping, `painting/text_painter.dart:961-975`: Flutter
    // shapes the real ellipsis string). In a 29px box the exact
    // trim keeps `Wi` (18.08+10.70=28.78 <= 29); the old
    // widest-cluster estimate (14.20) drops the `i` too (`W…`).
    use bevy::ecs::query::With;
    use bevy::text::{FontSize, TextFont};
    let (mut app, font) = font_test_app();
    let entity = spawn_root(
        &mut app,
        UiText::new("Wiiii")
            .font(font.clone())
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, entity, 29.0);
    for _ in 0..10 {
        app.update();
    }

    assert_eq!(
        text_content(&app, entity).expect("text component"),
        "Wi\u{2026}",
        "exact ellipsis advance keeps the i that fits"
    );
    assert_eq!(shaped_line_count(&app, entity), 1);

    // The probe measured the real advance for this font/size and
    // was despawned afterwards: the cache holds it, and the only
    // `Text` entity left in the world is the field itself.
    let probe_font = TextFont {
        font: font.into(),
        font_size: FontSize::Px(16.0),
        ..TextFont::default()
    };
    let cache = app
        .world()
        .get_resource::<UiEllipsisAdvanceCache>()
        .expect("ellipsis cache registered by the plugin");
    let measured = cache
        .advance_for(&probe_font, None)
        .expect("probe advance cached");
    assert!(
        (measured - 10.703).abs() < 0.01,
        "measured ellipsis advance should be Roboto's real 10.703px, got {measured}"
    );
    let mut text_query = app.world_mut().query_filtered::<Entity, With<Text>>();
    assert_eq!(
        text_query.iter(app.world()).count(),
        1,
        "probe entity must be despawned once measured"
    );
}

#[test]
fn ellipsis_falls_back_to_the_cluster_estimate_without_a_probe_cache() {
    // When no probe can run (here: the cache resource is absent, as
    // when the system is registered without the plugin) the widest
    // cluster estimate still truncates — `W…` at 29px, per the
    // 14.20px estimate — instead of leaving the text untruncated.
    let (mut app, font) = font_test_app();
    app.world_mut().remove_resource::<UiEllipsisAdvanceCache>();
    let entity = spawn_root(
        &mut app,
        UiText::new("Wiiii")
            .font(font)
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, entity, 29.0);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        text_content(&app, entity).expect("text component"),
        "W\u{2026}",
        "widest-cluster fallback estimate (W=14.20px) drops one more i"
    );
}

#[test]
fn clip_no_wrap_without_max_lines_clamps_by_width() {
    // T08: registering `Clip`+`NoWrap` is only half the fix — the
    // clip cut must also drop clusters until the kept prefix fits
    // the box (the wide line's range end is the whole text).
    use bevy::text::ComputedTextBlock;
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let entity = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .no_wrap()
            .overflow(UiTextOverflow::Clip),
    );
    constrain_width(&mut app, entity, 100.0);
    for _ in 0..10 {
        app.update();
    }

    let text = text_content(&app, entity).expect("text component");
    assert!(
        text.len() < original.len(),
        "clip+no-wrap must drop the overflowing tail: {text:?}"
    );
    assert!(!text.contains('\u{2026}'), "clip adds no marker");
    assert!(original.starts_with(&text), "clip keeps a prefix");
    let block = app
        .world()
        .entity(entity)
        .get::<ComputedTextBlock>()
        .expect("shaped block");
    let advance = block
        .buffer()
        .lines()
        .next()
        .expect("one shaped line")
        .metrics()
        .advance;
    assert!(
        advance <= 100.001,
        "clipped line must fit the 100px box, advance {advance}"
    );
    let state = app
        .world()
        .entity(entity)
        .get::<UiTextTruncationState>()
        .expect("truncation state");
    assert_eq!(state.original(), original);
}

#[test]
fn width_change_re_evaluates_limits_exactly() {
    // T08 exact comparison: `Wi` advances 18.08px. At 18px it
    // ellipsizes to a bare `…`; widening past the exact advance
    // restores it. (The sub-0.5px precision of the comparison itself
    // is pinned by the `content_width_changed` unit test — Bevy's
    // layout rounds node sizes to physical pixels at scale 1.0, so
    // an integration-level 0.4px step would never reach the gate.)
    let (mut app, font) = font_test_app();
    let entity = spawn_root(
        &mut app,
        UiText::new("Wi")
            .font(font)
            .size(16.0)
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis),
    );
    constrain_width(&mut app, entity, 18.0);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        text_content(&app, entity).expect("text component"),
        "\u{2026}",
        "18px box cannot fit Wi plus the ellipsis"
    );

    constrain_width(&mut app, entity, 19.0);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        text_content(&app, entity).expect("text component"),
        "Wi",
        "widening past the exact advance restores the text"
    );
}

#[test]
fn multi_span_ellipsis_truncates_per_section_and_restores_on_widen() {
    // T08 stage 2: three sections (root + two spans), ellipsis on
    // line 2. Originals are kept per section; widening restores
    // every section; a host edit to a span becomes that section's
    // new original.
    use bevy::text::TextSpan;
    let (mut app, font) = font_test_app();
    let originals = [
        "one two three ".to_owned(),
        "four five six ".to_owned(),
        "seven eight nine ten eleven".to_owned(),
    ];
    let entity = spawn_root(
        &mut app,
        UiText::new(originals[0].clone())
            .font(font)
            .size(16.0)
            .max_lines(2)
            .overflow(UiTextOverflow::Ellipsis)
            .spans([
                UiTextSpan::new(originals[1].clone()),
                UiTextSpan::new(originals[2].clone()),
            ]),
    );
    constrain_width(&mut app, entity, 120.0);
    for _ in 0..12 {
        app.update();
    }

    let applied = section_texts(&app, entity);
    let joined: String = applied.concat();
    assert!(
        joined.ends_with('\u{2026}'),
        "multi-section ellipsis must terminate the visible text: {applied:?}"
    );
    assert!(
        joined.len() < originals.concat().len(),
        "truncated concatenation must be shorter: {applied:?}"
    );
    assert!(
        applied[1].is_empty() || applied[2].is_empty(),
        "sections past the cut are emptied, not skipped whole: {applied:?}"
    );
    assert!(
        shaped_line_count(&app, entity) <= 2,
        "max_lines=2 must hold across sections"
    );
    let state = app
        .world()
        .entity(entity)
        .get::<UiTextTruncationState>()
        .expect("truncation state");
    assert_eq!(
        state.section_originals(),
        originals.iter().map(String::as_str).collect::<Vec<_>>(),
        "originals are preserved per section"
    );
    assert_eq!(state.applied(), joined.as_str());

    // Widening restores every section's original exactly.
    constrain_width(&mut app, entity, 2000.0);
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(
        section_texts(&app, entity),
        originals,
        "widened bounds restore all sections"
    );

    // A host edit to the last span becomes its new original.
    let edited = "seven eight nine ten eleven twelve thirteen fourteen";
    let children = children_of(&app, entity);
    app.world_mut()
        .entity_mut(children[1])
        .get_mut::<TextSpan>()
        .expect("span component")
        .0 = edited.to_owned();
    for _ in 0..12 {
        app.update();
    }
    let state = app
        .world()
        .entity(entity)
        .get::<UiTextTruncationState>()
        .expect("truncation state");
    assert_eq!(
        state.section_originals()[2],
        edited,
        "the span edit replaces only that section's original"
    );
    assert_eq!(
        span_text(&app, children[1]),
        edited,
        "edited span stays whole while it fits"
    );

    // Narrowing again truncates from the edited originals.
    constrain_width(&mut app, entity, 120.0);
    for _ in 0..12 {
        app.update();
    }
    let rejoined: String = section_texts(&app, entity).concat();
    assert!(
        rejoined.ends_with('\u{2026}'),
        "re-narrowed multi-section text ellipsizes again: {rejoined:?}"
    );
}

#[test]
fn nested_spans_shape_like_the_flat_equivalent() {
    // T06: `TextSpan` children (`painting/text_span.dart:100-104`)
    // spawn as a Bevy span hierarchy; shaping walks it depth-first,
    // so advances match the flat form with the same effective
    // styles, while `ComputedTextBlock` depths expose the nesting.
    use bevy::text::ComputedTextBlock;
    let (mut app, font) = font_test_app();
    let red = bevy::color::Color::srgb(1.0, 0.0, 0.0);
    let nested = spawn_root(
        &mut app,
        UiText::new("aa")
            .font(font.clone())
            .size(16.0)
            .spans([UiTextSpan::new("bb")
                .color(red)
                .children([UiTextSpan::new("cc")
                    .size(20.0)
                    .children([UiTextSpan::new("dd")])])]),
    );
    let flat = spawn_root(
        &mut app,
        UiText::new("aa").font(font).size(16.0).spans([
            UiTextSpan::new("bb").color(red),
            UiTextSpan::new("cc").color(red).size(20.0),
            UiTextSpan::new("dd").color(red).size(20.0),
        ]),
    );
    for _ in 0..8 {
        app.update();
    }

    let nested_block = app
        .world()
        .entity(nested)
        .get::<ComputedTextBlock>()
        .expect("nested block");
    let flat_block = app
        .world()
        .entity(flat)
        .get::<ComputedTextBlock>()
        .expect("flat block");
    let nested_depths: Vec<usize> = nested_block.entities().iter().map(|e| e.depth).collect();
    let flat_depths: Vec<usize> = flat_block.entities().iter().map(|e| e.depth).collect();
    assert_eq!(
        nested_depths,
        vec![0, 1, 2, 3],
        "span tree depth is preserved"
    );
    assert_eq!(flat_depths, vec![0, 1, 1, 1]);

    let nested_advance = nested_block
        .buffer()
        .lines()
        .next()
        .expect("nested line")
        .metrics()
        .advance;
    let flat_advance = flat_block
        .buffer()
        .lines()
        .next()
        .expect("flat line")
        .metrics()
        .advance;
    assert!(
        (nested_advance - flat_advance).abs() < 0.01,
        "nested ({nested_advance}) and flat ({flat_advance}) advances must match"
    );

    // Depth-first concatenation is the authored string either way.
    let mut joined = String::new();
    for entry in nested_block.entities() {
        if let Some(text) = app.world().entity(entry.entity).get::<Text>() {
            joined.push_str(&text.0);
        } else if let Some(span) = app
            .world()
            .entity(entry.entity)
            .get::<bevy::text::TextSpan>()
        {
            joined.push_str(&span.0);
        }
    }
    assert_eq!(joined, "aabbccdd");
}

#[test]
fn height_cropped_no_wrap_text_still_ellipsizes() {
    // A fixed-height parent lets Parley shape only the lines that fit;
    // the shaped line then ends before the original text does even
    // though its advance fits the width. That is still an overflow:
    // the rest exists but cannot paint, so one-line ellipsis limits
    // must truncate the visible line instead of leaving the full string.
    let (mut app, font) = font_test_app();
    let original = "A very long title that cannot possibly fit into a narrow bar";
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(24.0),
            ..Default::default()
        })
        .id();
    let entity = {
        let mut commands = app.world_mut().commands();
        let spawned = UiText::new(original)
            .font(font)
            .size(16.0)
            .no_wrap()
            .max_lines(1)
            .overflow(UiTextOverflow::Ellipsis)
            .spawn_into(&mut commands, Some(parent));
        drop(commands);
        app.world_mut().flush();
        spawned
    };
    // The app bar's title is a flex child that resolves to a bounded
    // width and one line of height; pin the same bounds here.
    constrain_width(&mut app, entity, 120.0);
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Node>()
        .expect("text node")
        .max_height = Val::Px(24.0);
    for _ in 0..8 {
        app.update();
    }
    let text = text_content(&app, entity).expect("text component");
    assert!(
        text.ends_with('\u{2026}'),
        "height-cropped no-wrap text must ellipsize, got {text:?}"
    );
    assert!(
        text.len() < original.len(),
        "truncated text must be shorter than the original: {text:?}"
    );
    assert!(
        shaped_line_count(&app, entity) <= 1,
        "truncated text must stay on one shaped line"
    );
}

#[test]
fn unbounded_text_width_basis_is_parent_sized_longest_word_pinned() {
    // T09 pin (WP-10 decision): Flutter's default
    // `textWidthBasis.parent` (`widgets/text.dart:70,703-704`)
    // sizes an auto-width text to its full lines; `longestWord`
    // would size intrinsics to the longest word instead
    // (`rendering/paragraph.dart` intrinsics). `UiText` exposes no
    // `longestWord` opt-in, and an auto-sized Bevy node naturally
    // produces the parent basis — pinned so a future opt-in field
    // has a measured baseline: node width == full line advance,
    // strictly greater than the longest word's advance. The
    // intrinsic context is an absolutely-positioned auto-width
    // child of a wide definite parent, which shrink-to-fits to
    // max-content (an orphan window-root child would instead be
    // sized by the headless render target's available space).
    use bevy::text::ComputedTextBlock;
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta";
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(2000.0),
            height: Val::Px(200.0),
            ..Default::default()
        })
        .id();
    let mut text_element = UiText::new(original).font(font).size(16.0);
    text_element.style.position_type = bevy::ui::PositionType::Absolute;
    let entity = {
        let mut commands = app.world_mut().commands();
        let spawned = text_element.spawn_into(&mut commands, Some(parent));
        drop(commands);
        app.world_mut().flush();
        spawned
    };
    for _ in 0..8 {
        app.update();
    }

    let block = app
        .world()
        .entity(entity)
        .get::<ComputedTextBlock>()
        .expect("shaped block");
    let line = block.buffer().lines().next().expect("one line");
    let full_advance = line.metrics().advance;
    let mut longest = 0.0_f32;
    let mut word = 0.0_f32;
    for run in line.runs() {
        for cluster in run.clusters() {
            let range = cluster.text_range();
            let slice = &original[range];
            if slice.chars().all(char::is_whitespace) && !slice.is_empty() {
                longest = longest.max(word);
                word = 0.0;
            } else {
                word += cluster.advance();
            }
        }
    }
    longest = longest.max(word);
    assert!(
        longest > 0.0 && longest < full_advance,
        "longest word ({longest}) is a strict part of the line ({full_advance})"
    );

    let computed_width = {
        let computed = app
            .world()
            .entity(entity)
            .get::<bevy::ui::ComputedNode>()
            .expect("computed node");
        computed.content_box().size().x
    };
    assert!(
        (computed_width - full_advance).abs() <= 1.0,
        "auto node width ({computed_width}) must equal the full line advance ({full_advance}) — parent basis, not longest-word ({longest})"
    );
}
