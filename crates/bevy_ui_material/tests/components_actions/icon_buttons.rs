use super::common::{activate, current_theme, spawn_parent, test_app};
use super::{EventCounter, assert_min_target, assert_painted_height_with_tap_target_footprint};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Children, Val};

use bevy::text::{FontVariationTag, FontVariations, TextFont};
use bevy_ui_material::components::actions::{
    IconButton, Md3ButtonIcon, Md3ButtonSize, Md3IconButton, Md3IconButtonVariant,
    Md3IconButtonWidth, md_icon_button,
};

use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;
use bevy_ui_material::core::assets::Md3ButtonIcon as CoreMd3ButtonIcon;
use bevy_ui_material::core::assets::Md3IconId;

/// Returns the icon child entity of an icon button `root` (the glyph
/// lives on the painted inner surface, md-buttons WP-2).
fn icon_child(app: &App, root: Entity) -> Entity {
    let painted = super::common::painted_of(app, root);
    app.world()
        .entity(painted)
        .get::<Children>()
        .expect("children")
        .iter()
        .copied()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child")
}

/// Expected Material Symbols `FILL` variation coordinates: `1.0` is the
/// filled design Flutter's `selectedIcon` codepoints paint, `0.0` the
/// outline design.
fn icon_fill_variations(filled: bool) -> FontVariations {
    FontVariations::builder()
        .set(
            FontVariationTag::new(b"FILL"),
            if filled { 1.0 } else { 0.0 },
        )
        .build()
}

/// Returns the `FILL` variation coordinates painted on `root`'s icon child.
fn icon_fill_of(app: &App, root: Entity) -> FontVariations {
    app.world()
        .get::<TextFont>(icon_child(app, root))
        .expect("icon font")
        .font_variations
        .clone()
}

#[test]
fn icon_buttons_cover_variants_widths_and_toggle() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let mut entities = Vec::new();
    for variant in Md3IconButtonVariant::ALL {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3IconButton::new(Md3IconId::Favorite)
                .variant(variant)
                .size(Md3ButtonSize::Small)
                .spawn(&mut commands, parent, &theme)
        };
        entities.push((entity, variant));
    }
    let wide = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Settings)
            .variant(Md3IconButtonVariant::Filled)
            .width(Md3IconButtonWidth::Wide)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (entity, variant) in entities {
        let spec = app.world().entity(entity).get::<IconButton>().unwrap();
        assert_eq!(spec.variant, variant);
        if variant.has_painted_surface() {
            // Filled/tonal/outlined paint the framework `minimumSize`
            // surface (40 dp at Small) inside the 48 dp tap-target
            // footprint, so the node itself is below the touch target and
            // only the footprint (painted box plus margins) reaches it.
            assert_painted_height_with_tap_target_footprint(
                &app,
                entity,
                Md3ButtonSize::Small.height_dp(),
            );
            let node = super::common::node(&app, entity);
            assert_eq!(node.width, Val::Px(40.0), "{variant:?} painted width");
        } else {
            // The transparent standard variant keeps its 48 dp hit box.
            assert_min_target(&app, entity, MIN_TOUCH_TARGET_DP);
        }
    }

    let spec = app.world().entity(wide).get::<IconButton>().unwrap();
    assert_eq!(spec.width, Md3IconButtonWidth::Wide);
    let node = super::common::node(&app, wide);
    // Wide at Small paints the expressive wide `minimumSize` (`52x40`),
    // not the 56 dp hit width (`icon_button_defaults_m3e.g.dart`).
    assert_eq!(
        node.width,
        Val::Px(Md3IconButtonWidth::Wide.painted_width_dp(Md3ButtonSize::Small))
    );
    assert_eq!(node.width, Val::Px(52.0));
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.min_height, Val::Px(40.0));

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, wide);
    activate(&mut app, wide);
    assert_eq!(toggled.get(), 1);
    assert!(
        app.world()
            .entity(wide)
            .get::<IconButton>()
            .unwrap()
            .is_selected()
    );
    assert_eq!(
        icon_fill_of(&app, wide),
        icon_fill_variations(false),
        "selection without a `selected_icon` keeps the outline glyph design"
    );

    let helper = {
        let mut commands = app.world_mut().commands();
        md_icon_button(&mut commands, parent, &theme, Md3IconId::Search)
    };
    app.update();
    assert!(app.world().entity(helper).get::<IconButton>().is_some());
}

#[test]
fn icon_button_selected_icon_paints_filled_at_spawn() {
    // Flutter's `IconButton.selectedIcon` paints the filled counterpart
    // codepoint (`Icons.check_box` over `Icons.check_box_outline_blank`): a
    // solid square whose check shows the container through its cut-out.
    // Material Symbols expresses that design as `FILL 1` on the same
    // codepoint, so a button spawned selected with a `selected_icon` must
    // carry `FILL 1` from the first frame, not only after a runtime toggle.
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let spawn_box = |app: &mut App, selected: bool| {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
            .variant(Md3IconButtonVariant::Standard)
            .selected_icon(Md3IconId::CheckBox)
            .toggle(selected)
            .spawn(&mut commands, parent, &theme)
    };
    let selected = spawn_box(&mut app, true);
    let unselected = spawn_box(&mut app, false);
    let star = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Filled)
            .toggle(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world()
            .get::<bevy::prelude::Text>(icon_child(&app, selected))
            .expect("glyph")
            .0,
        "\u{E834}",
        "spawned selected shows the selectedIcon glyph"
    );
    assert_eq!(
        icon_fill_of(&app, selected),
        icon_fill_variations(true),
        "spawned selected paints the filled (`FILL 1`) design"
    );
    assert_eq!(
        icon_fill_of(&app, unselected),
        icon_fill_variations(false),
        "unselected paints the outline (`FILL 0`) design"
    );
    assert_eq!(
        icon_fill_of(&app, star),
        icon_fill_variations(false),
        "selected without a `selected_icon` keeps the outline design \
         (gallery \"Star selected\" `star_border` specimen)"
    );
}

/// The historical `components::actions::Md3ButtonIcon` path and the canonical
/// `core::assets::Md3ButtonIcon` definition are one type: the actions path is
/// a re-export shim, so a value read through one path assigns to the other
/// and both paths share a `TypeId`.
#[test]
fn md3_button_icon_same_type() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let child = icon_child(&app, button);
    let via_actions = app
        .world()
        .get::<Md3ButtonIcon>(child)
        .expect("icon child marker")
        .clone();
    // Compile-time identity: this assignment only type-checks when both
    // paths name the same struct.
    let via_core: CoreMd3ButtonIcon = via_actions;
    assert_eq!(via_core.icon, Md3IconId::Favorite);
    assert_eq!(
        std::any::TypeId::of::<Md3ButtonIcon>(),
        std::any::TypeId::of::<CoreMd3ButtonIcon>(),
        "both Md3ButtonIcon paths resolve to the same type"
    );
}
