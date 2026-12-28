//! WP-4 (md-buttons Z-04/Z-05, re-audit A01/A03): action specs carry
//! `tap_target_size: Option<Md3TapTargetSize>` and resolve `None`
//! against the theme's `materialTapTargetSize` at spawn (Flutter:
//! `tapTargetSize ?? theme.materialTapTargetSize`), and icon buttons /
//! FABs paint at their tier size under a compact theme because their
//! Flutter defaults pin `VisualDensity.standard`
//! (`icon_button.dart:1152`, `button.dart:70`), while common buttons,
//! segmented buttons, and chips keep the density-adjusted painted size
//! and footprint (`button_style_button.dart:456,579-588`,
//! `segmented_button.dart:653-686`, `chip.dart:1488-1499`).

use super::common::{current_theme, node, root, test_app};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Node, Val};

use bevy_ui_material::Md3MaterialTapTargetSize;
use bevy_ui_material::Md3VisualDensity;
use bevy_ui_material::components::actions::{
    CommonButton, Fab, IconButton, Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3FabSize,
    Md3IconButton, Md3SegmentedButton, Md3SegmentedButtonState, Md3TapTargetSize, SegmentedButton,
};
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
use bevy_ui_material::core::assets::Md3IconId;

/// Returns a clone of the *root* (footprint) node of an action.
fn root_node(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("action root node")
        .clone()
}

/// Spawns one specimen of every WP-4 widget family under `parent` with
/// the given builder tap-target override, returning the entities in
/// declaration order: common, icon, FAB, segmented group, chip.
fn spawn_family(
    app: &mut App,
    parent: Entity,
    theme: &bevy_ui_material::Md3Theme,
    tap_target: Option<Md3TapTargetSize>,
) -> [Entity; 5] {
    let mut commands = app.world_mut().commands();
    let mut common = Md3CommonButton::new("Save").variant(Md3ButtonVariant::Filled);
    let mut icon = Md3IconButton::new(Md3IconId::Favorite);
    let mut fab = Md3Fab::new(Md3IconId::Add).size(Md3FabSize::Small);
    let mut segmented = Md3SegmentedButton::new(Md3SegmentedButtonState::Single).segment("Day");
    let mut chip = Md3Chip::new("Tag", Md3ChipKind::Filter);
    if let Some(size) = tap_target {
        common = common.tap_target_size(size);
        icon = icon.tap_target_size(size);
        fab = fab.tap_target_size(size);
        segmented = segmented.tap_target_size(size);
        chip = chip.tap_target_size(size);
    }
    [
        common.spawn(&mut commands, parent, theme),
        icon.spawn(&mut commands, parent, theme),
        fab.spawn(&mut commands, parent, theme),
        segmented.spawn(&mut commands, parent, theme),
        chip.spawn(&mut commands, parent, theme),
    ]
}

#[test]
fn wp4_theme_shrink_wrap_is_the_default_for_unset_specs() {
    // Flutter's desktop default is compact density + shrink-wrap
    // (`theme_data.dart:403-410`); with standard density pinned here only
    // the tap-target policy deviates from the harness theme. Every spec
    // left at `None` must resolve to shrink-wrap: the footprint collapses
    // onto the painted size (40 dp actions, the 40 dp segmented bar, the
    // painted chip height).
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    let family = spawn_family(&mut app, parent, &theme, None);
    app.update();
    let [common, icon, fab, segmented, chip] = family;

    // The specs themselves stay unset; resolution happens at spawn.
    assert_eq!(
        app.world()
            .get::<CommonButton>(common)
            .expect("common spec")
            .tap_target_size,
        None
    );
    assert_eq!(
        app.world()
            .get::<IconButton>(icon)
            .expect("icon spec")
            .tap_target_size,
        None
    );
    assert_eq!(
        app.world()
            .get::<Fab>(fab)
            .expect("fab spec")
            .tap_target_size,
        None
    );
    assert_eq!(
        app.world()
            .get::<SegmentedButton>(segmented)
            .expect("segmented spec")
            .tap_target_size,
        None
    );

    assert_eq!(root_node(&app, common).min_height, Val::Px(40.0));
    assert_eq!(root_node(&app, icon).min_height, Val::Px(40.0));
    assert_eq!(root_node(&app, icon).min_width, Val::Px(40.0));
    assert_eq!(root_node(&app, fab).min_height, Val::Px(40.0));
    assert_eq!(root_node(&app, fab).min_width, Val::Px(40.0));
    assert_eq!(root_node(&app, segmented).height, Val::Px(40.0));
    assert_eq!(root_node(&app, chip).height, Val::Px(38.0));
    assert_eq!(root_node(&app, chip).min_width, Val::Px(0.0));
}

#[test]
fn wp4_explicit_padded_wins_over_shrink_wrap_theme() {
    // A per-widget `Some(Padded)` beats the theme policy: every family
    // member pads back out to the 48 dp footprint (standard density here).
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    let family = spawn_family(&mut app, parent, &theme, Some(Md3TapTargetSize::Padded));
    app.update();
    let [common, icon, fab, segmented, chip] = family;

    assert_eq!(
        app.world()
            .get::<CommonButton>(common)
            .expect("common spec")
            .tap_target_size,
        Some(Md3TapTargetSize::Padded)
    );
    assert_eq!(
        app.world()
            .get::<IconButton>(icon)
            .expect("icon spec")
            .tap_target_size,
        Some(Md3TapTargetSize::Padded)
    );
    assert_eq!(
        app.world()
            .get::<Fab>(fab)
            .expect("fab spec")
            .tap_target_size,
        Some(Md3TapTargetSize::Padded)
    );
    assert_eq!(
        app.world()
            .get::<SegmentedButton>(segmented)
            .expect("segmented spec")
            .tap_target_size,
        Some(Md3TapTargetSize::Padded)
    );

    assert_eq!(root_node(&app, common).min_height, Val::Px(48.0));
    assert_eq!(root_node(&app, icon).min_height, Val::Px(48.0));
    assert_eq!(root_node(&app, fab).min_height, Val::Px(48.0));
    assert_eq!(root_node(&app, segmented).height, Val::Px(48.0));
    assert_eq!(root_node(&app, chip).height, Val::Px(48.0));
}

#[test]
fn wp4_compact_density_only_shrinks_theme_density_widgets() {
    // Compact theme (`dy = -8`): common buttons paint 32 dp in a 40 dp
    // footprint, segmented paints a 32 dp bar in a 40 dp group, and chips
    // floor at 40 dp — but icon buttons and FABs pin
    // `VisualDensity.standard`, keeping the 40 dp tier surface inside the
    // unadjusted 48 dp footprint (`icon_button.dart:1152`,
    // `button.dart:70`).
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.visual_density = Md3VisualDensity::COMPACT;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    let family = spawn_family(&mut app, parent, &theme, None);
    app.update();
    let [common, icon, fab, segmented, chip] = family;

    // Common (TextButton chain): painted height `40 + dy`, footprint
    // `48 + dy`.
    assert_eq!(node(&app, common).min_height, Val::Px(32.0));
    assert_eq!(root_node(&app, common).min_height, Val::Px(40.0));

    // Icon button: painted tier size, standard-density footprint.
    assert_eq!(node(&app, icon).min_height, Val::Px(40.0));
    assert_eq!(node(&app, icon).width, Val::Px(40.0));
    assert_eq!(root_node(&app, icon).min_height, Val::Px(48.0));
    assert_eq!(root_node(&app, icon).min_width, Val::Px(48.0));

    // Small FAB: painted diameter, standard-density footprint.
    assert_eq!(node(&app, fab).width, Val::Px(40.0));
    assert_eq!(node(&app, fab).height, Val::Px(40.0));
    assert_eq!(root_node(&app, fab).min_height, Val::Px(48.0));
    assert_eq!(root_node(&app, fab).min_width, Val::Px(48.0));

    // Segmented: `40 + dy` bar in the `48 + dy` group box
    // (`segmented_button.dart:668-686`).
    assert_eq!(root_node(&app, segmented).height, Val::Px(40.0));

    // Chip: density-adjusted minimum (`chip.dart:1492-1495`).
    assert_eq!(root_node(&app, chip).height, Val::Px(40.0));
    assert_eq!(root_node(&app, chip).min_width, Val::Px(40.0));
}
