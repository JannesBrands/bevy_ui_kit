//! Disabled controls are not tab stops, split from `selection`.
//!
//! Table test across the selection controls: an enabled control carries a
//! `TabIndex(0)` stop somewhere in its subtree (root, inner track, segment,
//! or menu trigger depending on the widget), and the same control spawned
//! disabled carries no `TabIndex(0)` anywhere in its subtree.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::ui::{FlexDirection, Node};

use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoMenuAnchor, CupertinoRadio, CupertinoSegmentedControl,
    CupertinoSlider, CupertinoSlidingSegmentedControl, CupertinoSwitch,
};

use super::common::{descendants, selection_test_app, spawn_widget, theme};

/// Returns `true` when `root` or any descendant carries `TabIndex(0)`.
fn subtree_has_tab_stop_zero(app: &App, root: Entity) -> bool {
    std::iter::once(root)
        .chain(descendants(app, root))
        .any(|entity| {
            app.world()
                .get::<TabIndex>(entity)
                .is_some_and(|tab| tab.0 == 0)
        })
}

fn spawn_checkbox(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let checkbox = CupertinoCheckbox::unchecked();
        let checkbox = if disabled {
            checkbox.disabled()
        } else {
            checkbox
        };
        checkbox.spawn(commands, parent, theme)
    })
}

fn spawn_switch(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let switch = CupertinoSwitch::new(false);
        let switch = if disabled { switch.disabled() } else { switch };
        switch.spawn(commands, parent, theme)
    })
}

fn spawn_radio(app: &mut App, disabled: bool) -> Entity {
    // The tab stop lives on the winner member (CUP-15), so the row
    // (group owner) is the subtree root for this case.
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    let owner = commands
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            ..Node::default()
        })
        .id();
    commands.entity(owner).insert(ChildOf(parent));
    let radio = CupertinoRadio::new(7);
    let radio = if disabled { radio.disabled() } else { radio };
    let _ = radio.spawn(&mut commands, owner, &theme);
    app.world_mut().flush();
    owner
}

fn spawn_slider(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let slider = CupertinoSlider::new(50.0).range(0.0, 100.0);
        let slider = if disabled { slider.disabled() } else { slider };
        slider.spawn(commands, parent, theme)
    })
}

fn spawn_segmented(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let control =
            CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0));
        let control = if disabled {
            control.disabled()
        } else {
            control
        };
        control.spawn(commands, parent, theme)
    })
}

fn spawn_sliding_segmented(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let control =
            CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
                .width(176.0);
        let control = if disabled {
            control.disabled()
        } else {
            control
        };
        control.spawn(commands, parent, theme)
    })
}

fn spawn_menu_anchor(app: &mut App, disabled: bool) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        let menu = CupertinoMenuAnchor::new("Actions")
            .item("Copy")
            .item("Paste");
        let menu = if disabled { menu.disabled() } else { menu };
        menu.spawn(commands, parent, theme)
    })
}

#[test]
fn disabled_controls_are_not_tab_stops() {
    let cases: [(&str, fn(&mut App, bool) -> Entity); 7] = [
        ("checkbox", spawn_checkbox),
        ("switch", spawn_switch),
        ("radio", spawn_radio),
        ("slider", spawn_slider),
        ("segmented", spawn_segmented),
        ("sliding segmented", spawn_sliding_segmented),
        ("menu trigger", spawn_menu_anchor),
    ];

    for (name, spawn) in cases {
        let mut app = selection_test_app();
        let enabled = spawn(&mut app, false);
        // A few frames: lazy group bindings (radio owner) land over more
        // than one deferred-command flush.
        for _ in 0..3 {
            app.update();
        }
        assert!(
            subtree_has_tab_stop_zero(&app, enabled),
            "{name}: an enabled control must be a tab stop"
        );

        let mut app = selection_test_app();
        let disabled = spawn(&mut app, true);
        for _ in 0..3 {
            app.update();
        }
        assert!(
            !subtree_has_tab_stop_zero(&app, disabled),
            "{name}: a disabled control must not be a tab stop anywhere in its subtree"
        );
    }
}
