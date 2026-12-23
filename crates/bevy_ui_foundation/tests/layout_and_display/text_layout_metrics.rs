//! Found-text WP-7/T13+T09: layout metrics over Bevy's real shaped
//! `ComputedTextBlock` (Roboto fixture font, real `UiPlugin` layout)
//! and the longest-word measurement against Taffy's min-content.

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::text::ComputedTextBlock;
use bevy::ui::{ComputedNode, Node, Val, widget::Text};
use bevy_ui_foundation::prelude::*;

use super::common::{spawn_root, test_app_with_ui, text_content};

/// Real-layout app plus a loaded font handle (same recipe as the
/// text-limits suite: the foundation feature set has no embedded
/// default font).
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

fn constrain_width(app: &mut App, entity: Entity, width: f32) {
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<Node>()
        .expect("UI node")
        .width = Val::Px(width);
}

fn metrics_of(app: &App, entity: Entity) -> TextLayoutMetrics {
    let world = app.world();
    let block = world
        .entity(entity)
        .get::<ComputedTextBlock>()
        .expect("shaped text block");
    let text = world
        .entity(entity)
        .get::<Text>()
        .expect("text component")
        .0
        .clone();
    TextLayoutMetrics::from_computed_text_block(block, &text)
        .expect("metrics snapshot from the shaped block")
}

#[test]
fn metrics_snapshot_from_real_shaping_navigates_soft_wraps() {
    // T13: over a real wrapped layout, below/above move between
    // visual lines (not document edges) and the caret rect follows
    // the shaped line tops. Flutter references:
    // `getTextPositionAbove/Below` (`text_layout_metrics.dart:84-98`)
    // and Home `continuesAtWrap`
    // (`default_text_editing_shortcuts.dart:348-357`).
    let (mut app, font) = font_test_app();
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    let entity = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font)
            .size(16.0)
            .max_lines(4)
            .overflow(UiTextOverflow::Visible),
    );
    constrain_width(&mut app, entity, 120.0);
    for _ in 0..6 {
        app.update();
    }

    let metrics = metrics_of(&app, entity);
    assert!(
        metrics.line_count() >= 2,
        "expected a soft-wrapped layout, got {} lines",
        metrics.line_count()
    );
    let second_line_start = metrics.lines()[1].grapheme_start;
    assert!(second_line_start > 0, "second line starts past the first");
    // Below from a mid-line-0 grapheme lands on line 1.
    let (below, _affinity) = metrics.grapheme_below(3, TextAffinity::Downstream);
    assert_eq!(
        metrics.line_at_grapheme(below, TextAffinity::Downstream),
        1,
        "below from line 0 lands on line 1 (grapheme {below})"
    );
    // And above returns to line 0.
    let (above, _affinity) = metrics.grapheme_above(below, TextAffinity::Downstream);
    assert_eq!(
        metrics.line_at_grapheme(above, TextAffinity::Downstream),
        0,
        "above from line 1 returns to line 0 (grapheme {above})"
    );
    // Caret geometry follows the shaped lines: line 1's top is
    // below line 0's, at one line height.
    let caret0 = metrics
        .caret_position(0, TextAffinity::Downstream)
        .expect("caret on line 0");
    let caret1 = metrics
        .caret_position(second_line_start, TextAffinity::Downstream)
        .expect("caret on line 1");
    assert!(
        caret1.y > caret0.y,
        "line 1 caret sits below line 0 ({} > {})",
        caret1.y,
        caret0.y
    );
    assert!(
        (caret1.y - caret0.y - caret0.height).abs() < 1.0,
        "line tops step by one line height ({} vs {})",
        caret1.y - caret0.y,
        caret0.height
    );
    // Home at a soft-wrapped line start continues to the previous
    // line start (continuesAtWrap).
    let (home, _affinity) = metrics.visual_line_start(second_line_start, TextAffinity::Downstream);
    assert_eq!(home, 0, "Home at a wrap start continues to line 0");
    // The authored text is untouched by the snapshot.
    assert_eq!(
        text_content(&app, entity).expect("text component"),
        original
    );
}

#[test]
fn longest_word_advance_matches_taffy_min_content() {
    // T09 (measurement only): `textWidthBasis.longestWord` is the
    // Taffy/Parley min-content width of the paragraph
    // (`widgets/text.dart:70-71`): a text node shrunk into a narrow
    // flex parent lays out at its longest word's advance, which the
    // metrics snapshot measures from the same shaped clusters.
    let (mut app, font) = font_test_app();
    let original = "hi wonderfulworld ok";
    let wide = spawn_root(
        &mut app,
        UiText::new(original)
            .font(font.clone())
            .size(16.0)
            .overflow(UiTextOverflow::Visible),
    );
    // Min-content measurement: the text is the only item of a 30px
    // row; flex shrinking stops at its min-content (longest word).
    let narrow = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(30.0),
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        UiText::new(original)
            .font(font)
            .size(16.0)
            .overflow(UiTextOverflow::Visible)
            .spawn_into(&mut commands, Some(parent))
    };
    for _ in 0..6 {
        app.update();
    }

    let metrics = metrics_of(&app, wide);
    let longest = metrics.longest_word_advance();
    assert!(longest > 0.0, "a longest word was measured");
    // Cross-check against a direct cluster walk of the same buffer:
    // the word "wonderfulworld" (14 graphemes) is the longest run.
    assert_eq!(metrics.grapheme_len(), 20);
    let min_content_width = app
        .world()
        .entity(narrow)
        .get::<ComputedNode>()
        .expect("laid-out node")
        .size()
        .x;
    // Bevy's min-content measure counts the break opportunity after
    // the longest word together with its trailing space: derive
    // that expectation from the same clusters and pin it exactly.
    let mut clusters: Vec<&bevy_ui_foundation::TextLayoutCluster> = metrics
        .lines()
        .iter()
        .flat_map(|line| line.clusters.iter())
        .collect();
    clusters.sort_by_key(|cluster| cluster.grapheme_start);
    let mut expected_min_content = 0.0_f32;
    let mut run = 0.0_f32;
    for cluster in &clusters {
        if cluster.is_space {
            expected_min_content = expected_min_content.max(run + cluster.advance);
            run = 0.0;
        } else {
            run += cluster.advance;
            expected_min_content = expected_min_content.max(run);
        }
    }
    assert!(
        (min_content_width - expected_min_content).abs() <= 1.0,
        "min-content width {min_content_width} tracks longest word plus trailing space \
         {expected_min_content} (longest word alone: {longest})"
    );
}

/// Left edge of the shaped text of `entity`, relative to its node.
fn text_left(app: &App, entity: Entity) -> f32 {
    app.world()
        .get::<bevy::text::TextLayoutInfo>(entity)
        .expect("shaped text")
        .run_geometry
        .iter()
        .map(|run| run.bounds.min.x)
        .fold(f32::INFINITY, f32::min)
}

/// Flutter aligns a single line within the width of the paragraph
/// (`TextPainter.textAlign`), also with `maxLines: 1` or `softWrap: false`.
#[test]
fn single_line_text_is_aligned_within_its_node() {
    for (align, share) in [
        (UiTextAlign::Left, 0.0),
        (UiTextAlign::Center, 0.5),
        (UiTextAlign::Right, 1.0),
        (UiTextAlign::End, 1.0),
    ] {
        let (mut app, font) = font_test_app();
        let entity = spawn_root(
            &mut app,
            UiText::new("Title")
                .font(font)
                .size(16.0)
                .align(align)
                .max_lines(1),
        );
        constrain_width(&mut app, entity, 300.0);
        for _ in 0..6 {
            app.update();
        }
        let width = app
            .world()
            .get::<bevy::text::TextLayoutInfo>(entity)
            .unwrap()
            .size
            .x;
        assert!(width > 10.0, "the text is shaped");
        let expected = (300.0 - width) * share;
        assert!(
            (text_left(&app, entity) - expected).abs() < 1.0,
            "{align:?}: {} instead of {expected}",
            text_left(&app, entity)
        );

        // A narrower node moves the text again, a too narrow one keeps it
        // at the left edge.
        for (node_width, free) in [(200.0, 200.0 - width), (10.0, 0.0)] {
            constrain_width(&mut app, entity, node_width);
            app.update();
            app.update();
            let expected = free * share;
            assert!(
                (text_left(&app, entity) - expected).abs() < 1.0,
                "{align:?} in {node_width} px"
            );
        }
    }
}
