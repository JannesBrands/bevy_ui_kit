//! Layout of the text field with a label, compared with Flutter's
//! `InputDecorator` (`test/material/input_decorator_test.dart`).

use super::common::{component, hit_data, pointer_at, text_field_container, tick};
use super::helpers::{install_bundled_font, notch_segments, rect_of};
use super::{blur, find_marked, focus};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::FocusCause;
use bevy::math::Vec2;
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerButton;
use bevy::text::{LetterSpacing, LineHeight, TextLayoutInfo};
use bevy::ui::{AlignItems, AlignSelf, FlexDirection, Node, Val};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldCaret, Md3TextFieldCounterText, Md3TextFieldLabelText,
    Md3TextFieldPlaceholderText, Md3TextFieldPrefixText, Md3TextFieldState, Md3TextFieldSuffixText,
    Md3TextFieldSupportingText, Md3TextFieldValueText, Md3TextFieldVariant,
};
use bevy_ui_material::core::assets::Md3IconId;
use std::time::Duration;

/// Spawns `field` in a column of 400 dp with a real font.
fn spawn(field: &Md3TextField) -> (App, Entity) {
    let mut app = super::common::test_app_with_ui();
    install_bundled_font(&mut app);
    app.update();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    commands
        .spawn(Node {
            width: Val::Px(400.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        })
        .with_children(|parent| root = field.spawn(parent, &theme));
    settle(&mut app);
    (app, root)
}

/// Like [`spawn`], with the theme direction preset.
fn spawn_dir(field: &Md3TextField, rtl: bool) -> (App, Entity) {
    let mut app = super::common::test_app_with_ui();
    install_bundled_font(&mut app);
    app.update();
    if rtl {
        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_direction(bevy_ui_material::LayoutDirection::Rtl);
    }
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    commands
        .spawn(Node {
            width: Val::Px(400.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        })
        .with_children(|parent| root = field.spawn(parent, &theme));
    settle(&mut app);
    (app, root)
}

/// Spawns `field` under a caller-shaped panel (optionally followed by a
/// 40 dp sibling box) with a real font.
fn spawn_panel(field: &Md3TextField, panel: Node, sibling: bool) -> (App, Entity, Option<Entity>) {
    let mut app = super::common::test_app_with_ui();
    install_bundled_font(&mut app);
    app.update();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    let mut box_entity = None;
    let mut commands = app.world_mut().commands();
    commands.spawn(panel).with_children(|parent| {
        root = field.spawn(parent, &theme);
        if sibling {
            box_entity = Some(
                parent
                    .spawn(Node {
                        width: Val::Px(40.0),
                        height: Val::Px(40.0),
                        ..Node::default()
                    })
                    .id(),
            );
        }
    });
    settle(&mut app);
    (app, root, box_entity)
}

/// Finishes the animation of the label and the layout after it.
fn settle(app: &mut App) {
    tick(app, Duration::from_millis(400));
    for _ in 0..6 {
        tick(app, Duration::ZERO);
    }
}

/// Vertical centre of the painted line of `text`, from the top of the field.
fn line_center(app: &App, field: Entity, text: Entity) -> f32 {
    let line = app.world().get::<TextLayoutInfo>(text).expect("text");
    assert!(line.size.y > 0.0, "the text is shaped");
    let top = rect_of(app, text_field_container(app, field)).min.y;
    line.size.y.mul_add(0.5, rect_of(app, text).min.y - top)
}

/// Flutter's `_RenderDecoration` sizes to `constraints.maxWidth`
/// (`input_decorator.dart` `_layout` return), so a field in a bounded
/// column fills the width even when the column does not stretch its
/// children; `align_self: FlexStart` on the returned root is the Bevy
/// opt-out back to the hug width, and explicit host widths and the
/// builder min/max bounds still win. In a row the field keeps its hug
/// width (Flutter asserts on an unbounded row child instead): it must
/// neither collapse to zero nor push its sibling out.
#[test]
fn text_field_fills_column_width_like_flutter() {
    let loose_column = || Node {
        width: Val::Px(280.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexStart,
        ..Node::default()
    };
    for (name, field) in [
        ("filled", Md3TextField::new("Name")),
        (
            "outlined",
            Md3TextField::new("Name").variant(Md3TextFieldVariant::Outlined),
        ),
    ] {
        let (app, root, _) = spawn_panel(&field, loose_column(), false);
        let root_rect = rect_of(&app, root);
        assert!(
            (root_rect.width() - 280.0).abs() < 0.1,
            "{name}: root fills the loose column, got {}",
            root_rect.width()
        );
        let container_width = rect_of(&app, text_field_container(&app, root)).width();
        assert!(
            (container_width - 280.0).abs() < 0.1,
            "{name}: painted container fills the root, got {container_width}"
        );
        assert_eq!(
            component::<Node>(&app, root).align_self,
            AlignSelf::Stretch,
            "{name}: the root carries the stretch"
        );

        // The builder maximum caps the fill.
        let capped = field.clone().max_width(200.0);
        let (app, root, _) = spawn_panel(&capped, loose_column(), false);
        let width = rect_of(&app, root).width();
        assert!(
            (width - 200.0).abs() < 0.1,
            "{name}: max_width caps the fill at 200, got {width}"
        );

        // An explicit host width beats the fill.
        let (mut app, root, _) = spawn_panel(&field, loose_column(), false);
        app.world_mut()
            .get_mut::<Node>(root)
            .expect("field root node")
            .width = Val::Px(180.0);
        settle(&mut app);
        let width = rect_of(&app, root).width();
        assert!(
            (width - 180.0).abs() < 0.1,
            "{name}: host width wins at 180, got {width}"
        );

        // `align_self: FlexStart` on the root restores the hug width,
        // floored by the builder minimum.
        let (mut app, root, _) = spawn_panel(&field, loose_column(), false);
        {
            let mut node = app
                .world_mut()
                .get_mut::<Node>(root)
                .expect("field root node");
            node.align_self = AlignSelf::FlexStart;
        }
        settle(&mut app);
        let width = rect_of(&app, root).width();
        assert!(
            width > 0.0 && width < 280.0,
            "{name}: FlexStart root hugs instead of filling, got {width}"
        );
        let floored = field.min_width(120.0);
        let (mut app, root, _) = spawn_panel(&floored, loose_column(), false);
        app.world_mut()
            .get_mut::<Node>(root)
            .expect("field root node")
            .align_self = AlignSelf::FlexStart;
        settle(&mut app);
        let width = rect_of(&app, root).width();
        assert!(
            (width - 120.0).abs() < 0.1,
            "{name}: min_width floors the hug at 120, got {width}"
        );
    }

    // Bounded row: the field hugs its content width on the main axis
    // and the sibling sits directly behind it inside the row.
    let outlined = Md3TextField::new("Name").variant(Md3TextFieldVariant::Outlined);
    let (app, root, sibling) = spawn_panel(
        &outlined,
        Node {
            width: Val::Px(280.0),
            flex_direction: FlexDirection::Row,
            ..Node::default()
        },
        true,
    );
    let sibling = sibling.expect("sibling box");
    assert_eq!(
        component::<Node>(&app, root).align_self,
        AlignSelf::Auto,
        "a row parent gets no stretch: the field keeps hugging on both axes"
    );
    let field_rect = rect_of(&app, root);
    let sibling_rect = rect_of(&app, sibling);
    assert!(
        field_rect.width() > 0.0 && field_rect.width() < 240.0,
        "row field hugs without claiming the row, got {}",
        field_rect.width()
    );
    assert!(
        (sibling_rect.min.x - field_rect.max.x).abs() < 0.1,
        "sibling sits directly behind the field (field ends {}, sibling starts {})",
        field_rect.max.x,
        sibling_rect.min.x
    );
    assert!(
        sibling_rect.max.x <= 280.1,
        "sibling stays inside the row, ends at {}",
        sibling_rect.max.x
    );

    // Unbounded row (the row itself hugs): the field keeps a real
    // width instead of collapsing to zero.
    let (app, root, sibling) = spawn_panel(
        &outlined,
        Node {
            flex_direction: FlexDirection::Row,
            ..Node::default()
        },
        true,
    );
    let sibling = sibling.expect("sibling box");
    let field_width = rect_of(&app, root).width();
    assert!(
        field_width > 0.0,
        "unbounded row field does not collapse, got {field_width}"
    );
    assert!(
        rect_of(&app, sibling).max.x > field_width,
        "sibling still follows the field in an unbounded row"
    );
}

#[test]
fn a_field_with_a_label_is_56_dp_high() {
    let field = Md3TextField::new("Email");
    for (name, field) in [
        ("empty", field.clone()),
        ("value", field.clone().value("Ada")),
        (
            "outlined clear button",
            field
                .clone()
                .variant(Md3TextFieldVariant::Outlined)
                .value("Ada")
                .clear_button(true),
        ),
        (
            "clear button",
            field.clone().value("Ada").clear_button(true),
        ),
        ("icons", {
            let icon = Md3IconId::Search;
            field.prefix_icon(icon.clone()).suffix_icon(icon)
        }),
    ] {
        let (mut app, root) = spawn(&field);
        let height = |app: &App| rect_of(app, text_field_container(app, root)).height();
        assert!(
            (height(&app) - 56.0).abs() < 0.1,
            "{name}: {}",
            height(&app)
        );
        focus(&mut app, root, FocusCause::Navigated);
        settle(&mut app);
        let focused = height(&app);
        assert!((focused - 56.0).abs() < 0.1, "{name} with focus: {focused}");
    }
}

#[test]
fn the_label_and_the_value_of_a_filled_field_are_where_flutter_has_them() {
    let (mut app, root) = spawn(&Md3TextField::new("Email"));
    let label = find_marked::<Md3TextFieldLabelText>(&app, root).expect("label");
    let resting = line_center(&app, root, label);
    assert!((resting - 28.0).abs() < 1.0, "resting label at {resting}");

    focus(&mut app, root, FocusCause::Navigated);
    settle(&mut app);
    // Flutter's floated label box is the 16 dp `height: 1` line scaled
    // by 0.75 at `contentPadding.top` (8 dp): a 12 dp box from 8 to
    // 20 dp, centred at 14 dp (`input_decorator.dart:2236, 2275,
    // 1661-1688`). With the kit's old 1.5 line-height factor the
    // centre sat 3 dp lower and the glyphs about 2.5 dp too deep.
    let floating = line_center(&app, root, label);
    assert!(
        (floating - 14.0).abs() < 1.0,
        "floating label at {floating}, expected 14"
    );
    blur(&mut app);
    settle(&mut app);
    let resting = line_center(&app, root, label);
    assert!((resting - 28.0).abs() < 1.0, "label back at {resting}");

    let (mut app, root) = spawn(&Md3TextField::new("Email").value("Ada"));
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    for name in ["blurred", "focused"] {
        let center = line_center(&app, root, value);
        assert!((center - 36.0).abs() < 1.0, "{name} value at {center}");
        focus(&mut app, root, FocusCause::Navigated);
        settle(&mut app);
    }
}

/// The label starts at Flutter's content start — `contentPadding.start`
/// (12 dp) plus the M3 `inputGap` (4 dp) — inline and floated, for
/// both the filled and the outlined field, and the outlined notch gap
/// opens `gapPadding` (4 dp) before it at 12 dp from the outer edge.
///
/// Sources: `_RenderDecoration` label layout
/// (`input_decorator.dart:1513-1519`), the floated label keeping the
/// inline x (`input_decorator.dart:1634`), `_kInputExtraPadding`
/// (`input_decorator.dart:49`), and `borderGap.start`
/// (`input_decorator.dart:1574-1578`).
#[test]
fn the_label_sits_at_flutter_content_start() {
    let label_x = |app: &App, root: Entity| {
        let label = find_marked::<Md3TextFieldLabelText>(app, root).expect("label");
        rect_of(app, label).min.x - rect_of(app, text_field_container(app, root)).min.x
    };

    let (mut app, root) = spawn(&Md3TextField::new("Email"));
    let inline = label_x(&app, root);
    assert!(
        (inline - 16.0).abs() < 0.6,
        "filled inline label at {inline}, expected 16 from the container edge"
    );
    // `bodyLarge` tracking (0.5 sp, `typography.dart:2109`) scales
    // with the animated font size: 0.5 dp inline, 0.375 dp floated.
    let label = find_marked::<Md3TextFieldLabelText>(&app, root).expect("label");
    let spacing = |app: &App| match component::<LetterSpacing>(app, label) {
        LetterSpacing::Px(px) => px,
        rem @ LetterSpacing::Rem(_) => {
            panic!("expected px letter spacing, got {rem:?}")
        }
    };
    assert!(
        (spacing(&app) - 0.5).abs() < 1.0e-4,
        "inline label tracking {}, expected 0.5",
        spacing(&app)
    );
    focus(&mut app, root, FocusCause::Navigated);
    settle(&mut app);
    let floated = label_x(&app, root);
    assert!(
        (floated - 16.0).abs() < 0.6,
        "filled floated label at {floated}, expected 16 from the container edge"
    );
    assert!(
        (spacing(&app) - 0.375).abs() < 1.0e-4,
        "floated label tracking {}, expected 0.375",
        spacing(&app)
    );

    let (mut app, root) = spawn(&Md3TextField::new("Email").variant(Md3TextFieldVariant::Outlined));
    let inline = label_x(&app, root);
    assert!(
        (inline - 16.0).abs() < 0.6,
        "outlined inline label at {inline}, expected 16 from the container edge"
    );
    focus(&mut app, root, FocusCause::Navigated);
    settle(&mut app);
    let floated = label_x(&app, root);
    assert!(
        (floated - 16.0).abs() < 0.6,
        "outlined floated label at {floated}, expected 16 from the container edge"
    );
    let container_x = rect_of(&app, text_field_container(&app, root)).min.x;
    let segments = notch_segments(&app, root);
    let gap_x = segments[1].1.min.x - container_x;
    assert!(
        (gap_x - 12.0).abs() < 0.6,
        "notch gap at {gap_x}, expected 12 from the container edge"
    );
}

/// The tracking component of `text`, as px (the suite runs at scale 1).
fn tracking_of(app: &App, text: Entity) -> f32 {
    match component::<LetterSpacing>(app, text) {
        LetterSpacing::Px(px) => px,
        rem @ LetterSpacing::Rem(_) => panic!("expected px letter spacing, got {rem:?}"),
    }
}

/// The value (and the hint in its place) starts at Flutter's content
/// start — `contentPadding.start` (12 dp) plus the M3 `inputGap`
/// (4 dp), 16 dp from the container edge — for filled, outlined, and
/// multiline fields, and carries the `bodyLarge` tracking
/// (0.5 sp, `typography.dart:2109`; input style
/// `text_field.dart:1892`, hint merge `input_decorator.dart:2194-2205`).
/// With a prefix text the input follows the prefix with no gap at
/// all, and a suffix text follows the input with no gap either
/// (`input_decorator.dart:1566-1571, 1582-1584`); with a prefix icon
/// the row adds no start inset on top of the icon (`:1508-1511`) and
/// the icon keeps its 4 dp `prefixToInputGap` / `inputToSuffixGap`
/// (`:743-744`).
#[test]
fn value_hint_and_prefix_at_flutter_content_start() {
    let inset_of = |app: &App, root: Entity, text: Entity| {
        rect_of(app, text).min.x - rect_of(app, text_field_container(app, root)).min.x
    };
    for (name, field) in [
        ("filled", Md3TextField::new("Email").value("Ada")),
        (
            "outlined",
            Md3TextField::new("Email")
                .variant(Md3TextFieldVariant::Outlined)
                .value("Ada"),
        ),
        (
            "multiline",
            Md3TextField::new("Email")
                .value("Ada\nLovelace")
                .max_lines(3),
        ),
    ] {
        let (app, root) = spawn(&field);
        let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
        let inset = inset_of(&app, root, value);
        assert!(
            (inset - 16.0).abs() < 0.6,
            "{name} value at {inset}, expected 16 from the container edge"
        );
        let tracking = tracking_of(&app, value);
        assert!(
            (tracking - 0.5).abs() < 1.0e-4,
            "{name} value tracking {tracking}, expected 0.5"
        );
    }

    let (app, root) = spawn(&Md3TextField::new("Email").placeholder("Your email"));
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, root).expect("hint");
    let inset = inset_of(&app, root, hint);
    assert!(
        (inset - 16.0).abs() < 0.6,
        "hint at {inset}, expected 16 from the container edge"
    );
    let tracking = tracking_of(&app, hint);
    assert!(
        (tracking - 0.5).abs() < 1.0e-4,
        "hint tracking {tracking}, expected 0.5"
    );

    let (app, root) = spawn(
        &Md3TextField::new("Email")
            .value("Ada")
            .prefix("Dr.")
            .suffix("."),
    );
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, root).expect("prefix");
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let gap = rect_of(&app, value).min.x - rect_of(&app, prefix).max.x;
    assert!(
        gap.abs() < 0.6,
        "value after prefix text at gap {gap}, expected 0"
    );
    let inset = inset_of(&app, root, prefix);
    assert!(
        (inset - 16.0).abs() < 0.6,
        "prefix text at {inset}, expected 16 from the container edge"
    );
    let tracking = tracking_of(&app, prefix);
    assert!(
        (tracking - 0.5).abs() < 1.0e-4,
        "prefix text tracking {tracking}, expected 0.5"
    );
    // The suffix text sits directly behind the input box: its left
    // edge is the value viewport's right edge.
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, root).expect("suffix");
    let suffix_gap = rect_of(&app, suffix).min.x - rect_of(&app, value).max.x;
    assert!(
        suffix_gap.abs() < 0.6,
        "suffix text after value at gap {suffix_gap}, expected 0"
    );

    let icon = Md3IconId::Search;
    let (app, root) = spawn(
        &Md3TextField::new("Email")
            .value("Ada")
            .prefix_icon(icon.clone()),
    );
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, root).expect("prefix icon");
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let gap = rect_of(&app, value).min.x - rect_of(&app, prefix).max.x;
    assert!(
        (gap - 4.0).abs() < 0.6,
        "value after prefix icon at gap {gap}, expected 4 (no extra start inset)"
    );

    let (app, root) = spawn(&Md3TextField::new("Email").value("Ada").suffix_icon(icon));
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, root).expect("suffix icon");
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let suffix_gap = rect_of(&app, suffix).min.x - rect_of(&app, value).max.x;
    assert!(
        (suffix_gap - 4.0).abs() < 0.6,
        "suffix icon after value at gap {suffix_gap}, expected 4"
    );
}

/// The supporting text starts at `contentPadding.start + inputGap`
/// and the counter ends at the mirrored end inset — 16 dp from each
/// container edge with the default 12 dp padding
/// (`input_decorator.dart:1432-1443`, RTL mirror `:1445-1455`) — and
/// both carry the `bodySmall` tracking (0.4 sp,
/// `typography.dart:2111`; counter merges the helper style,
/// `input_decorator.dart:2559-2562`). Vertically the footer line box
/// starts at Flutter's M3 `subtextGap` of 4 dp below the container
/// (`input_decorator.dart:737,943-946,1424-1436`) with the `bodySmall`
/// line height `1.33` (`typography.dart:2111`), so the glyphs sit at
/// the baseline offset Flutter paints.
#[test]
fn supporting_and_counter_at_flutter_subtext_insets() {
    let field = Md3TextField::new("Email")
        .value("Ada")
        .supporting_text("Required")
        .max_chars(10);
    let (app, root) = spawn(&field);
    let container = rect_of(&app, text_field_container(&app, root));
    let supporting =
        find_marked::<Md3TextFieldSupportingText>(&app, root).expect("supporting text");
    let left = rect_of(&app, supporting).min.x - container.min.x;
    assert!(
        (left - 16.0).abs() < 0.6,
        "supporting text at {left}, expected 16 from the container edge"
    );
    let tracking = tracking_of(&app, supporting);
    assert!(
        (tracking - 0.4).abs() < 1.0e-4,
        "supporting tracking {tracking}, expected 0.4"
    );
    let counter = find_marked::<Md3TextFieldCounterText>(&app, root).expect("counter");
    let right = container.max.x - rect_of(&app, counter).max.x;
    assert!(
        (right - 16.0).abs() < 0.6,
        "counter ends {right} from the container edge, expected 16"
    );
    let tracking = tracking_of(&app, counter);
    assert!(
        (tracking - 0.4).abs() < 1.0e-4,
        "counter tracking {tracking}, expected 0.4"
    );
    for (entity, name) in [(supporting, "supporting"), (counter, "counter")] {
        let top_gap = rect_of(&app, entity).min.y - container.max.y;
        assert!(
            (top_gap - 4.0).abs() < 0.6,
            "{name} line box starts {top_gap} below the container, expected the 4 dp subtextGap"
        );
        assert_eq!(
            app.world().get::<LineHeight>(entity),
            Some(&LineHeight::RelativeToFont(1.33)),
            "{name} carries the bodySmall line height"
        );
    }
}

/// Under RTL the insets mirror: the value and the supporting text end
/// 16 dp from the container's right edge, the counter starts 16 dp
/// from its left edge (`input_decorator.dart:1445-1455` and the RTL
/// input layout at `:1469-1504`).
#[test]
fn rtl_value_and_supporting_at_flutter_subtext_insets() {
    let field = Md3TextField::new("Email")
        .value("Ada")
        .supporting_text("Required")
        .max_chars(10);
    let (app, root) = spawn_dir(&field, true);
    let container = rect_of(&app, text_field_container(&app, root));
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let right = container.max.x - rect_of(&app, value).max.x;
    assert!(
        (right - 16.0).abs() < 0.6,
        "rtl value ends {right} from the container right edge, expected 16"
    );
    let supporting =
        find_marked::<Md3TextFieldSupportingText>(&app, root).expect("supporting text");
    let right = container.max.x - rect_of(&app, supporting).max.x;
    assert!(
        (right - 16.0).abs() < 0.6,
        "rtl supporting text ends {right} from the right edge, expected 16"
    );
    let counter = find_marked::<Md3TextFieldCounterText>(&app, root).expect("counter");
    let left = rect_of(&app, counter).min.x - container.min.x;
    assert!(
        (left - 16.0).abs() < 0.6,
        "rtl counter at {left}, expected 16 from the left edge"
    );
}

/// The caret paints after the tracked text at the shifted value
/// start, and a press 3 dp into the first glyph (right of the true
/// content start, left of the glyph midpoint) lands at grapheme 0 —
/// hit-testing reads the same laid-out value node the caret paints
/// from, so both follow the `inputGap` shift.
#[test]
fn caret_and_click_at_flutter_value_start() {
    let (mut app, root) = spawn(&Md3TextField::new("Email").value("Ada"));
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let container = rect_of(&app, text_field_container(&app, root));
    focus(&mut app, root, FocusCause::Navigated);
    settle(&mut app);
    let caret = find_marked::<Md3TextFieldCaret>(&app, root).expect("caret");
    let layout_width = app
        .world()
        .get::<TextLayoutInfo>(value)
        .expect("value layout")
        .size
        .x;
    let caret_at = rect_of(&app, caret).min.x - container.min.x;
    // The layout width includes the trailing tracking after the last
    // glyph; the caret rests at the glyph end, up to that tracking
    // (0.5 dp here) plus rounding before it.
    let expected = 16.0 + layout_width;
    assert!(
        (caret_at - expected).abs() < 1.5,
        "caret at {caret_at}, expected {expected} (16 + tracked text width {layout_width})"
    );

    // The native editor renders through its own style set, which
    // Bevy syncs from `TextFont` without letter tracking; the spawn
    // seeds the same tracking there.
    let mut editable = component::<bevy::text::EditableText>(&app, value);
    let styles = format!("{:?}", editable.editor_mut().edit_styles());
    assert!(
        styles.contains("LetterSpacing(0.5)"),
        "editor styles carry the bodyLarge tracking: {styles}"
    );

    let value_rect = rect_of(&app, value);
    app.world_mut().trigger(PointerPress {
        entity: root,
        pointer: pointer_at(Vec2::new(container.min.x + 19.0, value_rect.center().y)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    let state = component::<Md3TextFieldState>(&app, root);
    assert_eq!(
        state.cursor, 0,
        "press 3 dp into the first glyph places the caret at grapheme 0"
    );
}

/// With a prefix text the value starts right behind the prefix
/// (`input_decorator.dart:1566-1571`), and the caret and click
/// placement follow that start: the caret rests after the tracked
/// value at prefix-end + value width, and a press 3 dp into the
/// first glyph — measured from the container edge, not from the
/// laid-out value node — lands at grapheme 0 inside the value.
#[test]
fn caret_and_click_after_prefix_text() {
    let (mut app, root) = spawn(&Md3TextField::new("Email").value("Ada").prefix("Dr."));
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, root).expect("prefix");
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let container = rect_of(&app, text_field_container(&app, root));
    // Flutter's value start: content start (16 dp) + prefix width.
    let value_start = rect_of(&app, prefix).max.x - container.min.x;
    assert!(
        (value_start - 16.0).abs() > 1.0,
        "prefix occupies the content start, value start at {value_start}"
    );
    let gap = rect_of(&app, value).min.x - rect_of(&app, prefix).max.x;
    assert!(
        gap.abs() < 0.6,
        "value after prefix text at gap {gap}, expected 0"
    );

    focus(&mut app, root, FocusCause::Navigated);
    settle(&mut app);
    let caret = find_marked::<Md3TextFieldCaret>(&app, root).expect("caret");
    let layout_width = app
        .world()
        .get::<TextLayoutInfo>(value)
        .expect("value layout")
        .size
        .x;
    let caret_at = rect_of(&app, caret).min.x - container.min.x;
    let expected = value_start + layout_width;
    assert!(
        (caret_at - expected).abs() < 1.5,
        "caret at {caret_at}, expected {expected} (prefix end + tracked width {layout_width})"
    );

    // A press 3 dp into the first glyph, from the fixed Flutter
    // position, must land inside the laid-out value node and place
    // the caret at grapheme 0.
    let press_x = container.min.x + value_start + 3.0;
    let value_rect = rect_of(&app, value);
    assert!(
        press_x >= value_rect.min.x,
        "press at {press_x} is left of the value node at {}",
        value_rect.min.x
    );
    app.world_mut().trigger(PointerPress {
        entity: root,
        pointer: pointer_at(Vec2::new(press_x, value_rect.center().y)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    let state = component::<Md3TextFieldState>(&app, root);
    assert_eq!(
        state.cursor, 0,
        "press 3 dp into the first glyph after the prefix places the caret at grapheme 0"
    );
}

/// Under RTL the same contiguity mirrors (`input_decorator.dart:
/// 1529-1547`): the prefix text ends 16 dp from the container's
/// right edge with the input directly behind it, and the suffix
/// text sits directly behind the input at the left.
#[test]
fn rtl_prefix_and_suffix_text_touch_the_input() {
    let field = Md3TextField::new("Email")
        .value("Ada")
        .prefix("Dr.")
        .suffix(".");
    let (app, root) = spawn_dir(&field, true);
    let container = rect_of(&app, text_field_container(&app, root));
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, root).expect("prefix");
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, root).expect("suffix");
    let value = find_marked::<Md3TextFieldValueText>(&app, root).expect("value");
    let value_rect = rect_of(&app, value);

    let prefix_inset = container.max.x - rect_of(&app, prefix).max.x;
    assert!(
        (prefix_inset - 16.0).abs() < 0.6,
        "rtl prefix text ends {prefix_inset} from the right edge, expected 16"
    );
    let prefix_gap = rect_of(&app, prefix).min.x - value_rect.max.x;
    assert!(
        prefix_gap.abs() < 0.6,
        "rtl value behind prefix text at gap {prefix_gap}, expected 0"
    );
    let suffix_gap = value_rect.min.x - rect_of(&app, suffix).max.x;
    assert!(
        suffix_gap.abs() < 0.6,
        "rtl suffix text behind value at gap {suffix_gap}, expected 0"
    );
}
