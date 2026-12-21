use super::TOLERANCE;
use super::common::{
    assert_close, children_of, current_theme, node, spawn_parent, spawn_tree_with_theme, test_app,
};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::prelude::FlexDirection;
use bevy::text::{FontSize, TextFont};
use bevy::ui::Val;

use bevy_ui_material::components::actions::{
    Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonShape, Md3ButtonSize, Md3CommonButton,
    Md3IconButton, Md3SplitButton, SplitButton,
};

use bevy_ui_material::components::containment::Md3Card;

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldLabelText};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::foundations::typography::TypeScaleToken;
use bevy_ui_material::{Md3RippleState, Md3Theme};

/// Returns the first `TextFont` font size found below `root`.
fn first_text_size(app: &App, root: Entity) -> Option<f32> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(font) = app.world().get::<TextFont>(entity) {
            return match font.font_size {
                FontSize::Px(size) => Some(size),
                _ => None,
            };
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

#[test]
fn button_groups_and_split_buttons_use_asymmetric_connected_geometry() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let connected = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Connected)
            .size(Md3ButtonSize::Small)
            .button(Md3CommonButton::new("One"))
            .button(Md3CommonButton::new("Two"))
            .icon_button(Md3IconButton::new(Md3IconId::MoreVert))
            .spawn(&mut commands, parent, &theme)
    };
    let standard = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Standard)
            .size(Md3ButtonSize::Small)
            .button(Md3CommonButton::new("One"))
            .button(Md3CommonButton::new("Two"))
            .spawn(&mut commands, parent, &theme)
    };
    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .size(Md3ButtonSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let connected_node = node(&app, connected);
    assert_eq!(connected_node.flex_direction, FlexDirection::Row);
    assert_eq!(connected_node.column_gap, Val::Px(2.0));
    let standard_node = node(&app, standard);
    assert_eq!(standard_node.flex_direction, FlexDirection::Row);
    assert_eq!(standard_node.column_gap, Val::Px(8.0));

    let radius = Md3ButtonShape::Round.corner_radius_dp(Md3ButtonSize::Small);
    let connected_items = children_of(&app, connected);
    assert_eq!(connected_items.len(), 3);
    let radii: Vec<[f32; 4]> = connected_items
        .iter()
        .map(|item| {
            app.world()
                .get::<Md3RippleState>(*item)
                .expect("connected item ripple")
                .corner_radii_array()
        })
        .collect();
    assert_eq!(radius, 20.0, "common Small buttons paint 40 dp tall");
    assert_eq!(radii[0], [radius, 0.0, 0.0, radius]);
    assert_eq!(radii[1], [0.0; 4]);
    // The trailing entry is a standard icon button: it rounds against its
    // painted 40 dp surface (20 dp), same as the common buttons.
    let icon_radius = Md3ButtonSize::Small.height_dp() * 0.5;
    assert_eq!(icon_radius, 20.0);
    assert_eq!(radii[2], [0.0, icon_radius, icon_radius, 0.0]);

    let standard_items = children_of(&app, standard);
    assert_eq!(standard_items.len(), 2);
    for item in standard_items {
        let ripple = app
            .world()
            .get::<Md3RippleState>(item)
            .expect("standard item ripple");
        assert_eq!(ripple.corner_radii_array(), [radius; 4]);
    }

    let split_node = node(&app, split);
    assert_eq!(split_node.flex_direction, FlexDirection::Row);
    assert_eq!(split_node.column_gap, Val::Px(2.0));
    let spec = app.world().get::<SplitButton>(split).expect("split button");
    let primary_ripple = app
        .world()
        .get::<Md3RippleState>(spec.primary)
        .expect("primary ripple");
    let trigger_ripple = app
        .world()
        .get::<Md3RippleState>(spec.trigger)
        .expect("trigger ripple");
    assert_eq!(
        primary_ripple.corner_radii_array(),
        [radius, 0.0, 0.0, radius]
    );
    // The split trigger paints its full hit height by design (48 dp box at
    // Small), so it rounds at 24 dp while the primary common button rounds
    // at its painted 20 dp.
    assert_eq!(trigger_ripple.corner_radii_array(), [0.0, 24.0, 24.0, 0.0]);
}

#[test]
// Direct field assignment is the point: `effective_text_scale` must repair
// a value that bypassed `set_text_scale`.
#[allow(
    clippy::field_reassign_with_default,
    deprecated,
    reason = "the test assigns the deprecated `text_scale` field directly to prove the effective-value clamp repairs bypassing the setter"
)]
fn text_scale_multiplies_and_sanitises_theme_sp_values() {
    let mut theme = Md3Theme::default();
    assert_close(theme.scaled_sp(10.0), 10.0, TOLERANCE, "layout value");

    theme.set_text_scale(1.5);
    assert_close(theme.scaled_sp(10.0), 15.0, TOLERANCE, "layout value");
    assert_close(theme.scaled_sp(14.0), 21.0, TOLERANCE, "layout value");

    theme.set_text_scale(2.0);
    assert_close(theme.scaled_sp(10.0), 20.0, TOLERANCE, "layout value");
    assert_close(theme.scaled_sp(22.0), 44.0, TOLERANCE, "layout value");

    // Sanitised, not clamped: extreme finite scales pass through.
    theme.set_text_scale(10.0);
    assert_close(
        theme.effective_text_scale(),
        10.0,
        TOLERANCE,
        "layout value",
    );
    assert_close(theme.scaled_sp(10.0), 100.0, TOLERANCE, "layout value");

    theme.set_text_scale(0.1);
    assert_close(theme.effective_text_scale(), 0.1, TOLERANCE, "layout value");
    assert_close(theme.scaled_sp(10.0), 1.0, TOLERANCE, "layout value");

    let mut directly_overscaled = Md3Theme::default();
    directly_overscaled.text_scale = 4.0;
    assert_close(
        directly_overscaled.effective_text_scale(),
        4.0,
        TOLERANCE,
        "layout value",
    );
    assert_close(
        directly_overscaled.scaled_sp(10.0),
        40.0,
        TOLERANCE,
        "layout value",
    );

    let mut non_finite = Md3Theme::default();
    non_finite.set_text_scale(f32::NAN);
    assert_close(
        non_finite.effective_text_scale(),
        1.0,
        TOLERANCE,
        "layout value",
    );
    assert_close(
        non_finite.scaled_sp(f32::NAN),
        0.0,
        TOLERANCE,
        "layout value",
    );
}

/// Returns the `TextFont` size of the field's label node below `root`.
fn field_label_text_size(app: &App, root: Entity) -> Option<f32> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if app.world().get::<Md3TextFieldLabelText>(entity).is_some()
            && let Some(font) = app.world().get::<TextFont>(entity)
        {
            return match font.font_size {
                FontSize::Px(size) => Some(size),
                _ => None,
            };
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

#[test]
fn button_card_and_textfield_labels_follow_the_text_scale() {
    for scale in [1.0, 1.5, 2.0] {
        let mut app = test_app();
        let mut scaled_theme = Md3Theme::default();
        scaled_theme.set_text_scale(scale);
        // Runtime typography sync reads the app resource; keep the builder
        // theme and the running theme in agreement.
        app.insert_resource(scaled_theme.clone());

        let mut card = Entity::PLACEHOLDER;
        let mut field = Entity::PLACEHOLDER;
        let root = spawn_tree_with_theme(&mut app, |parent, _theme| {
            card = Md3Card::<()>::new()
                .title("Card title")
                .spawn(parent, &scaled_theme);
            field = Md3TextField::new("Label").spawn(parent, &scaled_theme);
        });
        let button = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("Action")
                .size(Md3ButtonSize::Medium)
                .spawn(&mut commands, root, &scaled_theme)
        };
        app.update();

        let button_size = first_text_size(&app, button).expect("button label");
        assert_close(
            button_size,
            scaled_theme.scaled_sp(Md3ButtonSize::Medium.label_token().style().size_sp),
            TOLERANCE,
            "layout value",
        );

        let card_size = first_text_size(&app, card).expect("card title");
        assert_close(
            card_size,
            scaled_theme.scaled_sp(TypeScaleToken::TitleMedium.style().size_sp),
            TOLERANCE,
            "layout value",
        );

        let field_size = field_label_text_size(&app, field).expect("text field label");
        assert_close(
            field_size,
            scaled_theme.scaled_sp(16.0),
            TOLERANCE,
            "layout value",
        );
    }
}

/// WP-9 acceptance (F57): at the maximum text scale the four surfaces that
/// used to overflow keep growing instead of clipping — dialog horizontal
/// padding shrinks to its `_scalePadding` floor (8 dp, clamped at scale
/// 2 and above), menu row padding follows Flutter's `_scaledPadding`
/// 3x geometry (8 dp floor at scale 3, WP-11/M14), and list tile /
/// badge heights are minima (`min_height` + intrinsic height), never
/// tight fixes.
#[test]
fn dialog_menu_list_and_badge_do_not_overflow_at_max_text_scale() {
    use bevy::ui::{Node, UiRect};
    use bevy_ui_material::components::communication::Md3Badge;
    use bevy_ui_material::components::containment::{Md3Dialog, Md3ListItem};
    use bevy_ui_material::components::selection::{Md3Menu, Md3MenuItem};

    let mut app = test_app();
    let mut scaled_theme = Md3Theme::default();
    scaled_theme.set_text_scale(3.0);
    app.insert_resource(scaled_theme.clone());

    let mut dialog = Entity::PLACEHOLDER;
    let menu: Entity;
    let mut item = Entity::PLACEHOLDER;
    let badge: Entity;
    let root = spawn_tree_with_theme(&mut app, |parent, _theme| {
        dialog = Md3Dialog::new()
            .title("Title")
            .supporting_text("Body")
            .spawn(parent, &scaled_theme);
        item = Md3ListItem::<()>::new()
            .headline("Headline")
            .spawn(parent, &scaled_theme);
    });
    {
        let mut commands = app.world_mut().commands();
        menu = Md3Menu::new().item(Md3MenuItem::new("a", "Alpha")).spawn(
            &mut commands,
            root,
            &scaled_theme,
        );
        badge = Md3Badge::large("99+").spawn(&mut commands, root, &scaled_theme);
    }
    app.update();

    // Dialog: loose width; since WP-3/M03 the surface is unpadded and
    // the section wrappers carry the `_scalePadding`-scaled edges, so
    // the title/content wrappers floor at 8 dp (scale clamped at 2).
    let dialog_node = node(&app, dialog);
    assert_eq!(dialog_node.width, Val::Auto);
    assert_eq!(dialog_node.padding, UiRect::ZERO);
    let title_wrapper = children_of(&app, dialog)
        .into_iter()
        .next()
        .expect("dialog title wrapper");
    match node(&app, title_wrapper).padding.left {
        Val::Px(left) => assert!(
            (left - 8.0).abs() < 1e-3,
            "dialog section horizontal padding floors at 8 dp, got {left}"
        ),
        other => panic!("expected px padding, got {other:?}"),
    }

    // Menu: row padding at the `_scaledPadding` 3x geometry — the
    // 8 dp `_kMenuViewPadding` floor (`menu_anchor.dart:4219-4220,86`),
    // not the previously simplified clamped ×2 scaling (24 dp).
    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|n| n.min_height == Val::Px(48.0))
        })
        .expect("menu row");
    let row_node = node(&app, row);
    assert_eq!(row_node.padding.right, Val::Px(8.0));
    assert_eq!(row_node.min_height, Val::Px(48.0));

    // List tile: height is a minimum, never tight.
    let item_node = node(&app, item);
    assert_eq!(item_node.height, Val::Auto);
    assert_eq!(item_node.min_height, Val::Px(56.0));

    // Large badge: height is a minimum, never tight.
    let badge_node = node(&app, badge);
    assert_eq!(badge_node.height, Val::Auto);
    assert_eq!(badge_node.min_height, Val::Px(16.0));
    let _ = UiRect::ZERO;
}
