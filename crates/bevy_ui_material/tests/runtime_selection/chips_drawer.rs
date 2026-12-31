//! Chip drawer-controller timing (extracted from `chips.rs` for the
//! per-file size limit).

use super::click_pointer;
use super::common::{children_of, current_theme, root, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Val};

use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};

/// Flutter runs the checkmark slot width from the separate 150 ms
/// avatar-drawer controller, not from the checkmark interval
/// (`chip.dart:1044-1080`): at 100 ms into a select run the drawer is
/// ~93 % open while the checkmark tail is only ~57 % through, and on
/// deselect the full-size checkmark fades over its 50 ms reverse tail
/// while the drawer is still ~90 % open at 30 ms
/// (`chip.dart:2134-2150`).
#[test]
fn chip_drawer_width_follows_its_own_controller() {
    use bevy::color::Alpha;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter)
            .checkmark()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let checkmark = children_of(&app, paint)[0];
    let plate = children_of(&app, checkmark)[0];
    let strokes = children_of(&app, plate);
    let long = strokes[1];
    let slot_width = |app: &App| match app
        .world()
        .get::<Node>(checkmark)
        .expect("checkmark node")
        .width
    {
        Val::Px(px) => px,
        other => panic!("slot width must be px, got {other:?}"),
    };

    click_pointer(&mut app, chip);
    tick(&mut app, Duration::from_millis(100));
    tick(&mut app, Duration::from_millis(300));
    let full_width = slot_width(&app);
    assert!(full_width > 0.0, "settled slot width {full_width}");
    let settled_alpha = app
        .world()
        .get::<BackgroundColor>(long)
        .expect("long stroke colour")
        .0
        .alpha();
    let settled_long = match app.world().get::<Node>(long).expect("long node").width {
        Val::Px(px) => px,
        other => panic!("long width must be px, got {other:?}"),
    };

    // Fresh select run, sampled at 100 ms: the drawer (150 ms
    // controller) must be nearly open, far ahead of the checkmark tail.
    click_pointer(&mut app, chip);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(slot_width(&app), 0.0, "settled deselected slot width");
    click_pointer(&mut app, chip);
    tick(&mut app, Duration::from_millis(100));
    let mid_width = slot_width(&app);
    assert!(
        mid_width > 0.85 * full_width,
        "drawer at 100 ms: {mid_width} of {full_width}"
    );

    // Deselect: at 30 ms the checkmark still paints at full size with
    // reduced alpha and the drawer is still mostly open.
    tick(&mut app, Duration::from_millis(200));
    click_pointer(&mut app, chip);
    tick(&mut app, Duration::from_millis(30));
    let reverse_width = slot_width(&app);
    assert!(
        reverse_width > 0.8 * full_width,
        "drawer at 30 ms reverse: {reverse_width} of {full_width}"
    );
    let reverse_long = match app.world().get::<Node>(long).expect("long node").width {
        Val::Px(px) => px,
        other => panic!("long width must be px, got {other:?}"),
    };
    assert!(
        (reverse_long - settled_long).abs() < 0.01,
        "reverse checkmark keeps the full long leg: {reverse_long} of {settled_long}"
    );
    let reverse_alpha = app
        .world()
        .get::<BackgroundColor>(long)
        .expect("long stroke colour")
        .0
        .alpha();
    assert!(
        reverse_alpha < settled_alpha && reverse_alpha > 0.3 * settled_alpha,
        "reverse fade alpha {reverse_alpha} of {settled_alpha}"
    );
}
