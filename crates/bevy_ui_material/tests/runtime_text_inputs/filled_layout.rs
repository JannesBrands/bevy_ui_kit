//! Layout of the text field with a label, compared with Flutter's
//! `InputDecorator` (`test/material/input_decorator_test.dart`).

use super::common::{component, text_field_container, tick};
use super::helpers::{install_bundled_font, notch_segments, rect_of};
use super::{blur, find_marked, focus};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::FocusCause;
use bevy::text::{LetterSpacing, TextLayoutInfo};
use bevy::ui::{AlignItems, FlexDirection, Node, Val};
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldLabelText, Md3TextFieldValueText, Md3TextFieldVariant,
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
    let floating = line_center(&app, root, label);
    assert!(
        (floating - 17.0).abs() < 1.0,
        "floating label at {floating}"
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
