//! Proportional leading distribution (issue #345): marked texts
//! shift from Parley's half-split leading to Flutter's proportional
//! baseline, unmarked texts keep the even split, and idle frames
//! neither re-shift nor write.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use super::common::test_app_with_ui;
use super::helpers::settle;
use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::text::{
    ComputedTextBlock, Font, FontSize, FontSource, LineHeight, TextFont, TextLayoutInfo,
};
use bevy::ui::widget::Text;
use bevy::ui::{Node, Val};
use bevy_ui_foundation::{TextLayoutMetrics, UiProportionalLeading, text_layout_first_baseline_px};

/// Real-layout app plus the workspace Inter variable font (the
/// font the parity recordings shape with). Inter at 17 px and a
/// 1.3 multiplier is the issue fixture: raw correction 0.69 px,
/// snapped to one whole pixel.
fn inter_test_app() -> (App, Handle<Font>) {
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    (app, font)
}

/// Spawns one shaped text entity: Inter at 17 px with a 1.3 line
/// height (the Cupertino dialog title metrics), optionally marked
/// proportional, and settles it through real Bevy layout.
fn spawn_shaped(app: &mut App, font: &Handle<Font>, content: &str, marked: bool) -> Entity {
    let entity = app
        .world_mut()
        .spawn((
            Text::new(content),
            TextFont {
                font: FontSource::Handle(font.clone()),
                font_size: FontSize::Px(17.0),
                ..TextFont::default()
            },
            LineHeight::RelativeToFont(1.3),
            Node {
                width: Val::Px(400.0),
                height: Val::Px(80.0),
                ..Node::default()
            },
        ))
        .id();
    if marked {
        app.world_mut()
            .entity_mut(entity)
            .insert(UiProportionalLeading);
    }
    settle(app, 3);
    entity
}

/// Parley's quantized half-split baseline offset within a line box,
/// mirrored from `parley-0.11.1/src/layout/line_break.rs` (the
/// branch Bevy's `quantize: true` shaping takes).
fn half_split_within(ascent: f32, descent: f32, line_height: f32) -> f32 {
    let rounded_ascent = ascent.round();
    let rounded_descent = descent.round();
    let leading = line_height - (rounded_ascent + rounded_descent);
    rounded_ascent + (leading * 0.5).floor()
}

/// Flutter's proportional baseline offset within a line box:
/// ascent plus the ascent share of the leading.
fn proportional_within(ascent: f32, descent: f32, line_height: f32) -> f32 {
    let leading = line_height - (ascent + descent);
    leading.mul_add(ascent / (ascent + descent), ascent)
}

/// The shaped line metrics of `entity`'s first line.
fn first_line_metrics(app: &App, entity: Entity) -> (f32, f32, f32, f32) {
    let block = app
        .world()
        .entity(entity)
        .get::<ComputedTextBlock>()
        .expect("shaped text block");
    let line = block.buffer().lines().next().expect("one shaped line");
    let metrics = line.metrics();
    (
        metrics.ascent,
        metrics.descent,
        metrics.line_height,
        metrics.baseline,
    )
}

fn layout_of(app: &App, entity: Entity) -> &TextLayoutInfo {
    app.world()
        .entity(entity)
        .get::<TextLayoutInfo>()
        .expect("text layout info")
}

#[test]
fn proportional_text_baseline_snaps_to_whole_pixel_nearest_flutter() {
    let (mut app, font) = inter_test_app();
    let marked = spawn_shaped(&mut app, &font, "Hamburgefonstiv", true);
    let plain = spawn_shaped(&mut app, &font, "Hamburgefonstiv", false);

    let (ascent, descent, line_height, shaped_baseline) = first_line_metrics(&app, marked);
    let raw_delta = proportional_within(ascent, descent, line_height)
        - half_split_within(ascent, descent, line_height);
    // The fixture must actually exercise the shift: Inter at
    // 17 px and a 1.3 multiplier needs 0.69 px, snapping to one
    // whole pixel (a fractional shift greys the glyph stems).
    let expected_delta = raw_delta.round();
    assert!(
        expected_delta.abs() >= 1.0,
        "fixture must snap to at least one pixel, raw {raw_delta}"
    );

    let marked_baseline =
        text_layout_first_baseline_px(layout_of(&app, marked)).expect("marked baseline");
    let plain_baseline =
        text_layout_first_baseline_px(layout_of(&app, plain)).expect("plain baseline");

    assert!(
        (marked_baseline - (shaped_baseline + expected_delta)).abs() < 0.01,
        "marked baseline {marked_baseline} want {} (shaped {shaped_baseline} + snapped {expected_delta} of raw {raw_delta})",
        shaped_baseline + expected_delta
    );
    // Sharpness guard: the shift against the identical unmarked
    // text is a whole number of physical pixels, so every glyph
    // keeps its shaped texel alignment. A fractional offset (the
    // pre-snap behaviour) fails here.
    let baseline_shift = marked_baseline - plain_baseline;
    assert_eq!(
        baseline_shift.fract(),
        0.0,
        "shift {baseline_shift} is not a whole physical pixel"
    );
    let glyph_shift =
        layout_of(&app, marked).glyphs[0].position.y - layout_of(&app, plain).glyphs[0].position.y;
    assert_eq!(
        glyph_shift.fract(),
        0.0,
        "glyph shift {glyph_shift} is not a whole physical pixel"
    );
    assert_eq!(glyph_shift, expected_delta);
    // Unmarked (even) text keeps Parley's baseline exactly — the
    // Material 3 distribution.
    assert!(
        (plain_baseline - shaped_baseline).abs() < 0.01,
        "plain baseline {plain_baseline} want shaped {shaped_baseline}"
    );
    // The painted run top moved with the glyphs.
    let run = &layout_of(&app, marked).run_geometry[0];
    let block_top = app
        .world()
        .entity(marked)
        .get::<ComputedTextBlock>()
        .unwrap()
        .buffer()
        .lines()
        .next()
        .unwrap()
        .metrics()
        .block_min_coord;
    assert!(
        (run.bounds.min.y - (block_top + expected_delta)).abs() < 0.01,
        "run top {} want {}",
        run.bounds.min.y,
        block_top + expected_delta
    );
}

#[test]
fn proportional_shift_applies_per_line_and_never_twice() {
    let (mut app, font) = inter_test_app();
    let entity = spawn_shaped(&mut app, &font, "Hamburg\nfonstiv", true);

    let recover_baseline = |app: &App, line_index: u32| -> f32 {
        layout_of(app, entity)
            .glyphs
            .iter()
            .find(|glyph| glyph.line_index == line_index)
            .map(|glyph| {
                glyph
                    .atlas_info
                    .rect
                    .size()
                    .y
                    .mul_add(-0.5, glyph.position.y)
                    - glyph.atlas_info.offset.y
            })
            .expect("glyph on line")
    };

    let block = app
        .world()
        .entity(entity)
        .get::<ComputedTextBlock>()
        .unwrap();
    let lines: Vec<(f32, f32, f32, f32)> = block
        .buffer()
        .lines()
        .map(|line| {
            let m = line.metrics();
            (m.ascent, m.descent, m.line_height, m.baseline)
        })
        .collect();
    assert_eq!(lines.len(), 2, "fixture shapes two lines");
    for (index, (ascent, descent, line_height, shaped_baseline)) in lines.iter().enumerate() {
        let expected = shaped_baseline
            + (proportional_within(*ascent, *descent, *line_height)
                - half_split_within(*ascent, *descent, *line_height))
            .round();
        let painted = recover_baseline(&app, u32::try_from(index).expect("two lines"));
        assert!(
            (painted - expected).abs() < 0.01,
            "line {index} baseline {painted} want {expected}"
        );
    }

    // At rest the shift must not run again (no double shift, no
    // writes): glyph baselines and the layout change tick stay put
    // across further frames.
    let before: Vec<f32> = (0..2).map(|index| recover_baseline(&app, index)).collect();
    let tick_before = app
        .world()
        .entity(entity)
        .get_change_ticks::<TextLayoutInfo>()
        .expect("layout ticks")
        .changed
        .get();
    settle(&mut app, 3);
    let after: Vec<f32> = (0..2).map(|index| recover_baseline(&app, index)).collect();
    assert_eq!(before, after, "idle frames must not re-shift");
    let tick_after = app
        .world()
        .entity(entity)
        .get_change_ticks::<TextLayoutInfo>()
        .expect("layout ticks")
        .changed
        .get();
    assert_eq!(tick_before, tick_after, "idle frames must not write");
}

#[test]
fn proportional_caret_snapshot_follows_the_painted_tops() {
    let (mut app, font) = inter_test_app();
    let entity = spawn_shaped(&mut app, &font, "Hamburgefonstiv", true);

    let (block_top, _, _, _) = {
        let block = app
            .world()
            .entity(entity)
            .get::<ComputedTextBlock>()
            .unwrap();
        let line = block.buffer().lines().next().unwrap();
        let m = line.metrics();
        (m.block_min_coord, m.ascent, m.descent, m.line_height)
    };
    let metrics = TextLayoutMetrics::from_computed_text_block(
        app.world()
            .entity(entity)
            .get::<ComputedTextBlock>()
            .unwrap(),
        "Hamburgefonstiv",
    )
    .expect("snapshot")
    .aligned_to(layout_of(&app, entity));

    let painted_top = layout_of(&app, entity).run_geometry[0].bounds.min.y;
    // Inter 17/1.3 snaps to exactly one whole physical pixel.
    assert_eq!(painted_top - block_top, 1.0, "fixture snaps one pixel");
    assert!(
        (metrics.lines()[0].top - painted_top).abs() < 0.01,
        "snapshot top {} want painted {}",
        metrics.lines()[0].top,
        painted_top
    );
    let caret = metrics
        .caret_position(0, bevy_ui_foundation::TextAffinity::Downstream)
        .expect("caret");
    assert!(
        (caret.y - painted_top).abs() < 0.01,
        "caret y {} want painted {}",
        caret.y,
        painted_top
    );
}
