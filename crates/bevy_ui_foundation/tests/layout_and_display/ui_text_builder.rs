//! `UiText` builder extensions (found-text-input WP-5): spawn-time text
//! scaling, directional alignment, font variations, spans, and the
//! zero line-height allowance.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::color::Color;
use bevy::text::{
    FontSize, FontVariationTag, FontVariations, FontWeight, Justify, LineHeight, TextColor,
    TextFont, TextLayout, TextSpan,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{TextScaler, UiTextBaseFontSize};

use super::common::{children_of, spawn_root, test_app};

#[test]
fn ui_text_scale_multiplies_font_size_at_spawn_and_sanitizes() {
    let mut app = test_app();

    let scaled = spawn_root(&mut app, UiText::new("scaled").size(14.0).text_scale(2.0));
    let font = app.world().entity(scaled).get::<TextFont>().expect("font");
    assert_eq!(font.font_size, FontSize::Px(28.0));
    // The builder factor rides a widget-local Linear scaler on the
    // root (Flutter `Text.textScaler` replace semantics).
    assert_eq!(
        app.world().entity(scaled).get::<TextScaler>(),
        Some(&TextScaler::linear(2.0))
    );
    assert_eq!(
        app.world().entity(scaled).get::<UiTextBaseFontSize>(),
        Some(&UiTextBaseFontSize::new(14.0))
    );

    // Flutter `TextScaler.linear(0)` is legal (`text_scaler.dart:79`):
    // a zero factor scales to zero instead of collapsing to 1.0.
    let zero = spawn_root(&mut app, UiText::new("zero").size(14.0).text_scale(0.0));
    let font = app.world().entity(zero).get::<TextFont>().expect("font");
    assert_eq!(font.font_size, FontSize::Px(0.0), "factor 0.0");

    // Negative and non-finite builder factors sanitize to the neutral 1.0.
    for factor in [-3.0, f32::NAN, f32::INFINITY] {
        let entity = spawn_root(&mut app, UiText::new("plain").size(14.0).text_scale(factor));
        let font = app.world().entity(entity).get::<TextFont>().expect("font");
        assert_eq!(font.font_size, FontSize::Px(14.0), "factor {factor}");
        assert_eq!(app.world().entity(entity).get::<TextScaler>(), None);
    }

    // A direct field write bypasses the builder, so spawn sanitizes too.
    let mut direct = UiText::new("direct").size(10.0);
    direct.text_scale = 0.0;
    let entity = spawn_root(&mut app, direct);
    let font = app.world().entity(entity).get::<TextFont>().expect("font");
    assert_eq!(font.font_size, FontSize::Px(0.0));
}

/// Spawns `element` under `parent` and flushes the command queue.
fn spawn_under(
    app: &mut bevy::app::App,
    parent: bevy::ecs::entity::Entity,
    element: impl IntoUiElement,
) -> bevy::ecs::entity::Entity {
    let mut commands = app.world_mut().commands();
    let entity = element.spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();
    entity
}

fn font_px(app: &bevy::app::App, entity: bevy::ecs::entity::Entity) -> FontSize {
    app.world()
        .entity(entity)
        .get::<TextFont>()
        .expect("font")
        .font_size
}

#[test]
fn ancestor_text_scaler_re_sizes_ui_text_live_without_respawn() {
    // Flutter resolves the ambient scaler on every build
    // (`widgets/text.dart:755-760`): changing the ancestor component
    // re-sizes the already-spawned text through the foundation sync.
    let mut app = test_app();
    let parent = app.world_mut().spawn(TextScaler::linear(1.0)).id();
    let text = spawn_under(&mut app, parent, UiText::new("live").size(14.0));
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(14.0));

    let mut scaler = app
        .world_mut()
        .get_mut::<TextScaler>(parent)
        .expect("scaler");
    *scaler = TextScaler::linear(2.0);
    drop(scaler);
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(28.0));

    // A manual font-size edit is left alone while nothing that drives
    // the sync changes (the sync only owns the size on scaler/base
    // changes — see `text_scaler_sync` ownership docs).
    app.world_mut()
        .get_mut::<TextFont>(text)
        .expect("font")
        .font_size = FontSize::Px(99.0);
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(99.0));

    // The next scaler change re-derives from the base again.
    let mut scaler = app
        .world_mut()
        .get_mut::<TextScaler>(parent)
        .expect("scaler");
    *scaler = TextScaler::no_scaling();
    drop(scaler);
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(14.0));

    // Removing the ancestor scaler falls back to the identity scaler.
    let mut scaler = app
        .world_mut()
        .get_mut::<TextScaler>(parent)
        .expect("scaler");
    *scaler = TextScaler::linear(2.0);
    drop(scaler);
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(28.0));
    app.world_mut().entity_mut(parent).remove::<TextScaler>();
    app.update();
    assert_eq!(font_px(&app, text), FontSize::Px(14.0));
}

#[test]
fn nearest_text_scaler_wins_and_widget_local_scaler_replaces_the_ancestor() {
    let mut app = test_app();
    let outer = app.world_mut().spawn(TextScaler::linear(2.0)).id();
    let inner = app
        .world_mut()
        .spawn((
            TextScaler::linear(3.0),
            bevy::ecs::hierarchy::ChildOf(outer),
        ))
        .id();

    // Under the inner scaler: 3x (nearest wins; ancestors never
    // multiply). Directly under the outer scaler: 2x.
    let nested = spawn_under(&mut app, inner, UiText::new("nested").size(14.0));
    let shallow = spawn_under(&mut app, outer, UiText::new("shallow").size(14.0));
    // A builder `text_scale` inserts a widget-local scaler on the
    // root, which replaces the ancestor scaler (Flutter
    // `Text.textScaler` semantics) — 2x here, not 6x.
    let local = spawn_under(
        &mut app,
        inner,
        UiText::new("local").size(14.0).text_scale(2.0),
    );
    app.update();
    assert_eq!(font_px(&app, nested), FontSize::Px(42.0));
    assert_eq!(font_px(&app, shallow), FontSize::Px(28.0));
    assert_eq!(font_px(&app, local), FontSize::Px(28.0));

    // Changing the ancestor does not move the widget-local text, but
    // moves the ancestor-driven one.
    let mut scaler = app
        .world_mut()
        .get_mut::<TextScaler>(inner)
        .expect("scaler");
    *scaler = TextScaler::linear(4.0);
    drop(scaler);
    app.update();
    assert_eq!(font_px(&app, nested), FontSize::Px(56.0));
    assert_eq!(font_px(&app, local), FontSize::Px(28.0));
}

#[test]
fn ancestor_scaler_re_sizes_spans_from_their_bases() {
    let mut app = test_app();
    let parent = app.world_mut().spawn(TextScaler::linear(2.0)).id();
    let entity = spawn_under(
        &mut app,
        parent,
        UiText::new("root").size(12.0).spans([
            UiTextSpan::new("explicit").size(10.0),
            UiTextSpan::new("inherited"),
        ]),
    );
    app.update();
    assert_eq!(font_px(&app, entity), FontSize::Px(24.0));
    let children = children_of(&app, entity);
    assert_eq!(children.len(), 2);
    // Span bases are the span's own size (10) and the root size (12);
    // the ancestor scaler applies to each through the walk.
    assert_eq!(font_px(&app, children[0]), FontSize::Px(20.0));
    assert_eq!(font_px(&app, children[1]), FontSize::Px(24.0));
    assert_eq!(
        app.world().entity(children[0]).get::<UiTextBaseFontSize>(),
        Some(&UiTextBaseFontSize::new(10.0))
    );
    assert_eq!(
        app.world().entity(children[1]).get::<UiTextBaseFontSize>(),
        Some(&UiTextBaseFontSize::new(12.0))
    );

    let mut scaler = app
        .world_mut()
        .get_mut::<TextScaler>(parent)
        .expect("scaler");
    *scaler = TextScaler::linear(0.5);
    drop(scaler);
    app.update();
    assert_eq!(font_px(&app, entity), FontSize::Px(6.0));
    assert_eq!(font_px(&app, children[0]), FontSize::Px(5.0));
    assert_eq!(font_px(&app, children[1]), FontSize::Px(6.0));
}

#[test]
fn ui_text_text_scaler_builder_inserts_component_and_scales_at_spawn() {
    // WP-7/A12: `UiText::text_scaler(...)` is the `Text.textScaler`
    // full form (`widgets/text.dart:755-760`) — spawn inserts the
    // component on the text entity and sizes the text at spawn
    // (`text_scaler.dart:79` linear semantics: 14 × 2.0 = 28), where
    // it *replaces* the ancestor scaler instead of multiplying it.
    let mut app = test_app();
    let parent = app.world_mut().spawn(TextScaler::linear(3.0)).id();
    let entity = spawn_under(
        &mut app,
        parent,
        UiText::new("x")
            .size(14.0)
            .text_scaler(TextScaler::linear(2.0)),
    );
    assert_eq!(font_px(&app, entity), FontSize::Px(28.0), "spawn size");
    assert_eq!(
        app.world().entity(entity).get::<TextScaler>(),
        Some(&TextScaler::linear(2.0))
    );
    app.update();
    assert_eq!(
        font_px(&app, entity),
        FontSize::Px(28.0),
        "ancestor 3x is shadowed, not multiplied"
    );

    // An explicit scaler resolving to 1.0 still inserts: `NoScaling`
    // (`text_scaler.dart:32`) must shadow the ancestor deliberately.
    let unscaled = spawn_under(
        &mut app,
        parent,
        UiText::new("y")
            .size(14.0)
            .text_scaler(TextScaler::no_scaling()),
    );
    assert_eq!(
        app.world().entity(unscaled).get::<TextScaler>(),
        Some(&TextScaler::no_scaling())
    );
    app.update();
    assert_eq!(font_px(&app, unscaled), FontSize::Px(14.0));

    // The explicit scaler takes precedence over the legacy linear
    // factor when both are set (regardless of builder order).
    let explicit_wins = spawn_root(
        &mut app,
        UiText::new("z")
            .size(14.0)
            .text_scaler(TextScaler::linear(3.0))
            .text_scale(2.0),
    );
    assert_eq!(
        app.world().entity(explicit_wins).get::<TextScaler>(),
        Some(&TextScaler::linear(3.0)),
        "text_scaler() wins over text_scale()"
    );
    assert_eq!(font_px(&app, explicit_wins), FontSize::Px(42.0));
}

#[test]
fn media_query_global_scaler_drives_ui_text_live() {
    // WP-7/A12: the global factor comes from
    // `MediaQueryData.text_scaler` (Flutter
    // `MediaQueryData.textScaler`, `media_query.dart:222`, fed from
    // the view/OS at `media_query.dart:325-326`). With no component
    // it applies directly; a subtree scaler resolves against it —
    // `clamped_max(1.3)` caps the 1.5 global (the
    // `navigation_bar.dart:31` shape → 14 × 1.3 = 18.2px),
    // `NoScaling` ignores it (`text_scaler.dart:32`). All live, no
    // respawn (entities keep their ids across the global change).
    let mut app = test_app();
    app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(1.5);

    let plain = spawn_root(&mut app, UiText::new("plain").size(14.0));
    let clamped_parent = app.world_mut().spawn(TextScaler::clamped_max(1.3)).id();
    let clamped = spawn_under(&mut app, clamped_parent, UiText::new("clamped").size(14.0));
    let held_parent = app.world_mut().spawn(TextScaler::no_scaling()).id();
    let held = spawn_under(&mut app, held_parent, UiText::new("held").size(14.0));
    app.update();

    assert_eq!(font_px(&app, plain), FontSize::Px(21.0), "14 × 1.5");
    assert_eq!(font_px(&app, clamped), FontSize::Px(14.0 * 1.3), "capped");
    assert_eq!(font_px(&app, held), FontSize::Px(14.0), "no scaling");

    // The host drives a new global: the same entities re-derive.
    app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(2.0);
    app.update();
    assert_eq!(font_px(&app, plain), FontSize::Px(28.0), "14 × 2.0");
    assert_eq!(
        font_px(&app, clamped),
        FontSize::Px(14.0 * 1.3),
        "the clamp still caps"
    );
    assert_eq!(font_px(&app, held), FontSize::Px(14.0), "still held");
}

#[test]
fn ui_text_direction_resolves_start_and_end_at_spawn() {
    let mut app = test_app();

    let rtl_start = spawn_root(
        &mut app,
        UiText::new("x")
            .align(UiTextAlign::Start)
            .direction(Some(TextDirection::Rtl)),
    );
    assert_eq!(
        app.world()
            .entity(rtl_start)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Right
    );

    let rtl_end = spawn_root(
        &mut app,
        UiText::new("x")
            .align(UiTextAlign::End)
            .direction(Some(TextDirection::Rtl)),
    );
    assert_eq!(
        app.world()
            .entity(rtl_end)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Left
    );

    // No direction keeps the historical physical mapping.
    let plain = spawn_root(&mut app, UiText::new("x").align(UiTextAlign::Start));
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Start
    );
}

#[test]
fn ui_text_font_variations_and_zero_line_height_reach_spawn() {
    let mut app = test_app();
    let variations = FontVariations::builder()
        .set(FontVariationTag::new(b"wght"), 700.0)
        .build();
    let entity = spawn_root(
        &mut app,
        UiText::new("x")
            .font_variations(variations.clone())
            .line_height(0.0),
    );
    let font = app.world().entity(entity).get::<TextFont>().expect("font");
    assert_eq!(font.font_variations, variations);
    // Flutter asserts only against NaN for `height` (`text_style.dart:514`):
    // exactly 0.0 is a real zero-height line request, not ignored.
    assert_eq!(
        app.world().entity(entity).get::<LineHeight>(),
        Some(&LineHeight::RelativeToFont(0.0))
    );
}

#[test]
fn ui_text_spans_spawn_as_text_span_children_with_base_fallbacks() {
    let mut app = test_app();
    let entity = spawn_root(
        &mut app,
        UiText::new("")
            .size(12.0)
            .text_scale(2.0)
            .color(Color::WHITE)
            .weight(FontWeight::NORMAL)
            .spans([
                UiTextSpan::new("bold red")
                    .color(Color::srgb(1.0, 0.0, 0.0))
                    .size(10.0)
                    .weight(FontWeight::BOLD),
                UiTextSpan::new("plain"),
            ]),
    );
    assert_eq!(
        app.world()
            .entity(entity)
            .get::<bevy::ui::widget::Text>()
            .expect("base text")
            .0,
        ""
    );

    let children = children_of(&app, entity);
    assert_eq!(children.len(), 2);

    let first = app.world().entity(children[0]);
    assert_eq!(first.get::<TextSpan>().expect("span text").0, "bold red");
    assert_eq!(
        first.get::<TextColor>().expect("span color"),
        &TextColor(Color::srgb(1.0, 0.0, 0.0))
    );
    let first_font = first.get::<TextFont>().expect("span font");
    // Explicit span size still goes through the spawn-time text scale.
    assert_eq!(first_font.font_size, FontSize::Px(20.0));
    assert_eq!(first_font.weight, FontWeight::BOLD);

    let second = app.world().entity(children[1]);
    assert_eq!(second.get::<TextSpan>().expect("span text").0, "plain");
    assert_eq!(
        second.get::<TextColor>().expect("span color"),
        &TextColor(Color::WHITE),
        "unset span color falls back to the base color"
    );
    let second_font = second.get::<TextFont>().expect("span font");
    assert_eq!(
        second_font.font_size,
        FontSize::Px(24.0),
        "base size scaled"
    );
    assert_eq!(second_font.weight, FontWeight::NORMAL);
}

#[test]
fn nested_text_spans_inherit_per_property_through_the_tree() {
    // T06/WP-10: `Text.rich` spans are trees in Flutter
    // (`painting/text_span.dart:79-112`, a span's text precedes its
    // children). Each nesting level inherits per property from its
    // parent span: `c` overrides only size, `d` overrides nothing
    // and keeps `b`'s color and `c`'s size.
    use bevy::picking::Pickable;
    let mut app = test_app();
    let red = Color::srgb(1.0, 0.0, 0.0);
    let entity = spawn_root(
        &mut app,
        UiText::new("a").size(12.0).color(Color::WHITE).spans([
            UiTextSpan::new("b")
                .color(red)
                .children([UiTextSpan::new("c").size(20.0).child(UiTextSpan::new("d"))]),
            UiTextSpan::new("e"),
        ]),
    );

    let roots = children_of(&app, entity);
    assert_eq!(roots.len(), 2, "b and e are top-level spans");
    let b = roots[0];
    let e = roots[1];
    assert_eq!(app.world().entity(b).get::<TextSpan>().expect("b").0, "b");
    assert_eq!(app.world().entity(e).get::<TextSpan>().expect("e").0, "e");

    let bs_children = children_of(&app, b);
    assert_eq!(bs_children.len(), 1, "c nests under b, not the root");
    let c = bs_children[0];
    assert_eq!(app.world().entity(c).get::<TextSpan>().expect("c").0, "c");

    let cs_children = children_of(&app, c);
    assert_eq!(cs_children.len(), 1, "d nests under c (depth 3)");
    let d = cs_children[0];
    assert_eq!(app.world().entity(d).get::<TextSpan>().expect("d").0, "d");

    // Per-property inheritance at spawn and after a style-sync pass.
    let assert_d = |app: &bevy::app::App| {
        let d_entity = app.world().entity(d);
        assert_eq!(
            d_entity.get::<TextColor>().expect("d color"),
            &TextColor(red),
            "d inherits b's color through c"
        );
        assert_eq!(
            d_entity.get::<TextFont>().expect("d font").font_size,
            FontSize::Px(20.0),
            "d inherits c's size"
        );
        assert_eq!(
            d_entity.get::<UiTextBaseFontSize>(),
            Some(&UiTextBaseFontSize::new(20.0)),
            "d's pre-scaler base is c's size"
        );
        assert!(
            d_entity
                .get::<Pickable>()
                .is_some_and(|pickable| !pickable.is_hoverable),
            "span entities stay unpickable like the flat form"
        );
        // c itself: red from b, own size.
        let c_entity = app.world().entity(c);
        assert_eq!(
            c_entity.get::<TextColor>().expect("c color"),
            &TextColor(red)
        );
        assert_eq!(font_px(app, c), FontSize::Px(20.0));
    };
    assert_d(&app);
    app.update();
    assert_d(&app);
}
