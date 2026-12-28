use super::super::common::{children_of, current_theme, root, test_app};

use bevy::prelude::{Entity, Node};
use bevy::ui::Val;

use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
use bevy_ui_material::foundations::color::SemanticToken;

/// Flutter's chip `Material` paints its shape border over the ink
/// (`borderOnForeground` defaults to true; buttons pass false), so a
/// foreground overlay repaints the border: it is the paint node's
/// last (topmost) child, offset −1 dp so its ring lands exactly on
/// the paint node's own 1 dp border (whose geometry is unchanged).
#[test]
fn chip_border_rides_foreground_overlay_over_the_ink() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let paint = children_of(&app, chip)[0];
    let paint_node = app.world().get::<Node>(paint).expect("paint node");
    assert_eq!(
        paint_node.border,
        bevy::ui::UiRect::all(Val::Px(1.0)),
        "the paint node keeps its 1 dp border (layout and fill inset)"
    );
    assert_eq!(
        paint_node.padding.left,
        Val::Px(8.0),
        "a slot-capable chip keeps the slot inset (8 dp inside the border); the collapsed checkmark slot plus the 8 dp column gap lands the label at the plain-chip inset"
    );

    let paint_children = children_of(&app, paint);
    let overlay = *paint_children
        .last()
        .expect("overlay is the paint node's last child");
    assert!(
        app.world()
            .entity(overlay)
            .contains::<bevy_ui_material::Md3ChipBorderOverlay>(),
        "the last paint child is the border overlay, over content and ink"
    );
    let overlay_node = app.world().get::<Node>(overlay).expect("overlay node");
    assert_eq!(overlay_node.position_type, bevy::ui::PositionType::Absolute);
    assert_eq!(
        overlay_node.left,
        Val::Px(-1.0),
        "the overlay expands over the paint node's border box"
    );
    assert_eq!(overlay_node.top, Val::Px(-1.0));
    assert_eq!(overlay_node.right, Val::Px(-1.0));
    assert_eq!(overlay_node.bottom, Val::Px(-1.0));
    assert_eq!(overlay_node.border, bevy::ui::UiRect::all(Val::Px(1.0)));
    assert_eq!(
        app.world()
            .get::<bevy::prelude::BorderColor>(overlay)
            .expect("overlay border colour")
            .top,
        current_theme(&app)
            .color_scheme()
            .color(SemanticToken::OutlineVariant),
        "the overlay paints the chip outline colour"
    );
}

/// A borderless chip (transparent side: elevated or selected) must
/// keep exactly the bordered chip's geometry: the 1 dp border slot
/// stays in the layout and in the fill inset whether or not a colour
/// paints there. The foreground overlay must not widen the chip —
/// grown padding on a borderless paint node would push its fill (and
/// the chip) 1 dp wider on every side, which is what this pins.
#[test]
fn borderless_chip_keeps_the_bordered_chip_width() {
    use bevy::ui::ComputedNode;

    let mut app = super::super::common::test_app_with_ui();
    // Install the bundled font synchronously so the label shapes and
    // measures (the truncation test's pattern).
    {
        use bevy::asset::AssetId;
        use bevy::text::Font;
        let bytes = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
        let _ = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .insert(AssetId::default(), Font::from_bytes(bytes.clone()));
        let inter = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(bytes));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    }
    app.update();
    let theme = current_theme(&app);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(800.0),
            height: Val::Px(48.0),
            flex_direction: bevy::prelude::FlexDirection::Row,
            ..Default::default()
        })
        .id();
    // Same label, same (hidden) slots: flat paints the outlineVariant
    // side, elevated paints a transparent side
    // (`filter_chip.dart:386-390`) — geometry must not notice.
    let flat = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Docs", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    let elevated = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Docs", Md3ChipKind::Filter)
            .elevated()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    for _ in 0..6 {
        app.update();
    }

    let paint_size = |chip: Entity| {
        let paint = children_of(&app, chip)[0];
        app.world()
            .get::<ComputedNode>(paint)
            .expect("laid-out paint node")
            .size()
    };
    let (flat_paint, elevated_paint) = (children_of(&app, flat)[0], children_of(&app, elevated)[0]);
    assert_eq!(
        paint_size(flat),
        paint_size(elevated),
        "the borderless elevated chip is exactly as wide/high as the bordered flat chip"
    );
    assert!(
        (paint_size(elevated).y - 38.0).abs() < 1e-3,
        "paint height is Flutter's painted chip height at standard density, got {}",
        paint_size(elevated).y
    );

    // The geometry behind the equality: both paint nodes keep the
    // 1 dp border slot and the slot-capable padding inside it (8 dp
    // left inset for the collapsed checkmark slot, labelPadding on
    // the right).
    for paint in <[Entity; 2]>::from((flat_paint, elevated_paint)) {
        let node = app.world().get::<Node>(paint).expect("paint node");
        assert_eq!(node.border, bevy::ui::UiRect::all(Val::Px(1.0)));
        assert_eq!(node.padding.left, Val::Px(8.0));
        assert_eq!(node.padding.right, Val::Px(16.0));
    }
}
