//! Cupertino radio built on Bevy's `RadioButton`/`RadioGroup` widgets.
//!
//! The spawn root carries [`CupertinoRadioState`] plus Bevy's
//! `RadioButton` component. Its group owner (the spawn parent by default,
//! or the entity given to [`CupertinoRadio::group`]) carries Bevy's
//! `RadioGroup` and a [`CupertinoRadioGroupState`].
//!
//! While `RadioButton` is present, Bevy's `RadioGroupPlugin` observers
//! own pointer clicks and `Space`/`Enter` on a focused item and
//! arrow/`Home`/`End` keys on a focused group, reporting through
//! `ValueChange<Entity>` on the group.
//!
//! The Cupertino observer on the group
//! ([`observers::on_cupertino_radio_group_value_change`]) applies the
//! selection to every member exactly once.
//!
//! Bevy never mutates `Checked` itself and its `radio_self_update` helper
//! is deliberately not registered: applying the proposal here (state,
//! `Checked`, paint, [`CupertinoRadioChanged`]) is the single write-back,
//! mirroring the checkbox slider-style observers.
//!
//! `toggleable` members additionally clear the group selection when
//! re-activated while selected. Bevy's click/`Space` observers suppress
//! proposals for checked items, so the entity observers in `observers.rs`
//! (which run after Bevy's globals at the same target) apply the deselect
//! directly.
//!
//! A re-proposal that does arrive through `ValueChange<Entity>` is
//! translated to `None` there too.
//!
//! Focus model (WAI-ARIA radio group, Flutter's
//! `_SkipUnselectedRadioPolicy`): the winner member — the selected
//! enabled item, else the first enabled one — is the single tab stop
//! (`TabIndex(0)`), so `Tab` lands directly on it.
//!
//! The other items carry the roving `TabIndex(-1)` so a click or
//! programmatic focus can land on one and `Space`/`Enter` still work
//! through Bevy, and the group owner carries no tab stop.
//!
//! Arrow/`Home`/`End` selection roves `InputFocus` to the winner: the
//! item-level `FocusedInput` observer (mirroring Bevy's group handler,
//! which only fires when the group itself is focused,
//! `bevy_ui_widgets-0.20.1/src/radio.rs`) and the group
//! `ValueChange<Entity>` observer both set it.
//!
//! Disabled items carry no `TabIndex` and no focus halo.
//!
//! Spawning a radio promotes its parent to the group owner: the first
//! spawn lazily inserts `RadioGroup`, `CupertinoRadioGroupState`, the
//! `ControlledSync<Option<u32>>` consensus marker (plus its membership
//! tracker), and the group observer (the MD3 lazy-binding pattern).
//!
//! A host may instead pre-spawn the parent with a
//! `CupertinoRadioGroupState`; a pre-set `selected_value` then wins over
//! builder `selected` flags on the first sync pass, and members spawned
//! later join at the group selection.
//!
//! Programmatic writes flow both ways through the sync system
//! ([`sync_cupertino_radio_bevy_system`]): `set_selected` on a member
//! moves the group, a group `selected_value` write moves the members, and
//! a direct `Checked` insert/remove moves both (Bevy side wins when both
//! sides moved in one frame, like the checkbox sync).

mod group;
mod observers;
mod paint;
mod spawn;
mod state;
mod sync;

pub use group::{CupertinoRadioGroup, CupertinoRadioGroupState};
pub use spawn::CupertinoRadio;
pub use state::{
    CupertinoRadioChanged, CupertinoRadioState, RADIO_BORDER_DP, RADIO_CHECKMARK_DP,
    RADIO_DEFAULT_ACTIVE_COLOR, RADIO_DEFAULT_BORDER_COLOR, RADIO_DEFAULT_FILL_COLOR,
    RADIO_DISABLED_BORDER_COLOR, RADIO_DISABLED_FILL_COLOR, RADIO_DOT_DP,
    RADIO_FOCUS_HALO_STROKE_WIDTH_DP, RADIO_OUTER_DIAMETER_DP, RADIO_OUTER_RADIUS_DP,
    RADIO_PRESSED_OVERLAY_OPACITY, RADIO_SIZE_DP,
};
pub(super) use sync::{step_cupertino_radio_system, sync_cupertino_radio_bevy_system};

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "inline tests assert on entities/components that must exist after spawn"
    )]
    use super::*;
    use crate::foundations::theme::{CupertinoFocusHalo, CupertinoThemeData};
    use crate::{CupertinoSelectionPlugin, foundations::CupertinoFoundationsPlugin};
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::input_focus::{FocusedInput, InputFocus};
    use bevy::math::Vec2;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::{Checked, Node};
    use bevy::ui_widgets::{Activate, RadioGroup as UiRadioGroup, ValueChange};
    use std::time::Duration;

    /// Headless app with the selection plugin (foundations + Bevy radio
    /// group observers).
    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
        app
    }

    /// Spawns a radio group owner with `values` under a fresh parent and
    /// returns the owner plus member entities in spawn order.
    fn spawn_group(app: &mut App, values: &[u32], selected: Option<u32>) -> (Entity, Vec<Entity>) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let owner = commands
            .spawn(Node {
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(owner).insert(ChildOf(parent));
        let members = values
            .iter()
            .map(|value| {
                CupertinoRadio::new(*value)
                    .selected(selected == Some(*value))
                    .spawn(&mut commands, owner, &theme)
            })
            .collect();
        app.world_mut().flush();
        (owner, members)
    }

    /// Like [`spawn_group`], with the member carrying `toggleable`
    /// value spawned `toggleable` (Flutter's `toggleable`).
    fn spawn_toggleable_group(
        app: &mut App,
        values: &[u32],
        selected: Option<u32>,
        toggleable: u32,
    ) -> (Entity, Vec<Entity>) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let owner = commands
            .spawn(Node {
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(owner).insert(ChildOf(parent));
        let members = values
            .iter()
            .map(|value| {
                CupertinoRadio::new(*value)
                    .selected(selected == Some(*value))
                    .toggleable(*value == toggleable)
                    .spawn(&mut commands, owner, &theme)
            })
            .collect();
        app.world_mut().flush();
        (owner, members)
    }

    /// Builds a synthetic primary pointer at a fixed position.
    fn pointer_at(position: Vec2) -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position,
            },
        )
    }

    /// Group selection read back from the owner state.
    fn group_selected(app: &App, owner: Entity) -> Option<u32> {
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value
    }

    /// Selected flags of `members` in order.
    fn selected_flags(app: &App, members: &[Entity]) -> Vec<bool> {
        members
            .iter()
            .map(|entity| {
                app.world()
                    .get::<CupertinoRadioState>(*entity)
                    .is_some_and(|state| state.selected)
            })
            .collect()
    }

    #[test]
    fn activating_a_sibling_deselects_the_previous_member() {
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20, 30], Some(10));
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![true, false, false]);
        assert!(app.world().entity(members[0]).contains::<Checked>());
        assert!(app.world().entity(owner).contains::<UiRadioGroup>());

        app.world_mut().trigger(Activate { entity: members[2] });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false, true]);
        assert!(!app.world().entity(members[0]).contains::<Checked>());
        assert!(app.world().entity(members[2]).contains::<Checked>());
        assert_eq!(
            app.world()
                .entity(owner)
                .get::<CupertinoRadioGroupState>()
                .expect("group state")
                .selected_value,
            Some(30)
        );
    }

    #[test]
    fn native_value_change_moves_the_selection_exclusively() {
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20], Some(10));
        app.update();

        app.world_mut().trigger(ValueChange::<Entity> {
            source: owner,
            value: members[1],
            is_final: true,
        });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, true]);
        assert!(app.world().entity(members[1]).contains::<Checked>());
    }

    #[test]
    fn arrow_key_on_a_focused_item_selects_the_next_member() {
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20, 30], Some(10));
        app.update();

        let key = KeyboardInput {
            key_code: KeyCode::ArrowDown,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut()
            .trigger(FocusedInput::new(members[0], key, Entity::PLACEHOLDER));
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, true, false]);
        assert_eq!(
            app.world()
                .entity(owner)
                .get::<CupertinoRadioGroupState>()
                .expect("group state")
                .selected_value,
            Some(20)
        );
        // CUP-15: the arrow roves keyboard focus to the winner, like
        // segmented/sliding (Flutter `nextFocus.requestFocus()`).
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(members[1]),
            "arrow key moves InputFocus to the newly selected member"
        );
    }

    #[test]
    fn group_value_change_proposal_moves_input_focus_to_the_winner() {
        // CUP-15: a Bevy `RadioGroupPlugin` proposal (e.g. arrows while
        // the group itself is focused) must land focus on the winner,
        // not leave it on the owner.
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20, 30], Some(10));
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(owner, bevy::input_focus::FocusCause::Navigated);

        app.world_mut().trigger(ValueChange::<Entity> {
            source: owner,
            value: members[2],
            is_final: true,
        });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false, true]);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(members[2]),
            "the proposal moves InputFocus to the winner member"
        );
    }

    #[test]
    fn tab_stop_rides_the_selected_member_else_the_first_enabled() {
        // CUP-15/Flutter `_SkipUnselectedRadioPolicy`: `Tab` lands on
        // the selected member (the single `TabIndex(0)`), never on
        // the owner; with no selection the first enabled member is
        // the stop.
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20, 30], Some(20));
        app.update();
        app.update();
        assert_eq!(app.world().entity(owner).get::<TabIndex>(), None);
        assert_eq!(
            app.world().entity(members[0]).get::<TabIndex>(),
            Some(&TabIndex(-1))
        );
        assert_eq!(
            app.world().entity(members[1]).get::<TabIndex>(),
            Some(&TabIndex(0)),
            "the selected member is the tab stop"
        );
        assert_eq!(
            app.world().entity(members[2]).get::<TabIndex>(),
            Some(&TabIndex(-1))
        );

        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20, 30], None);
        app.update();
        app.update();
        assert_eq!(app.world().entity(owner).get::<TabIndex>(), None);
        assert_eq!(
            app.world().entity(members[0]).get::<TabIndex>(),
            Some(&TabIndex(0)),
            "with no selection the first enabled member is the tab stop"
        );
        assert_eq!(
            app.world().entity(members[1]).get::<TabIndex>(),
            Some(&TabIndex(-1))
        );
    }

    #[test]
    fn programmatic_set_selected_moves_the_group() {
        let mut app = test_app();
        let (_, members) = spawn_group(&mut app, &[10, 20], Some(10));
        app.update();

        if let Some(mut state) = app.world_mut().get_mut::<CupertinoRadioState>(members[1]) {
            state.set_selected(true);
        }
        app.update();
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, true]);
    }

    #[test]
    fn disabled_radio_has_no_tab_stop() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let radio = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoRadio::new(1)
                .disabled()
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();
        assert!(app.world().entity(radio).get::<TabIndex>().is_none());
        assert!(
            app.world()
                .entity(radio)
                .get::<CupertinoFocusHalo>()
                .is_none()
        );
    }

    #[test]
    fn toggleable_value_change_reproposal_clears_the_selection() {
        // CUP-08: a `ValueChange<Entity>` proposal naming the already
        // selected toggleable member clears the group (Flutter's
        // `toggleable` deselect, `toggleable.dart:249-255`).
        let mut app = test_app();
        let (owner, members) = spawn_toggleable_group(&mut app, &[10, 20], Some(10), 10);
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![true, false]);

        app.world_mut().trigger(ValueChange::<Entity> {
            source: owner,
            value: members[0],
            is_final: true,
        });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false]);
        assert_eq!(group_selected(&app, owner), None);
        assert!(!app.world().entity(members[0]).contains::<Checked>());
    }

    #[test]
    fn toggleable_pointer_click_reclick_clears_the_selection() {
        // CUP-08 real-input path: Bevy's click observer suppresses a
        // proposal for the checked item, so the Cupertino entity
        // observer must clear the selection on the click itself.
        let mut app = test_app();
        let (owner, members) = spawn_toggleable_group(&mut app, &[10, 20], Some(10), 10);
        app.update();

        app.world_mut().trigger(PointerClick {
            entity: members[0],
            pointer: pointer_at(Vec2::new(8.0, 8.0)),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            duration: Duration::from_millis(10),
            count: 1,
        });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false]);
        assert_eq!(group_selected(&app, owner), None);
        assert!(!app.world().entity(members[0]).contains::<Checked>());
    }

    #[test]
    fn toggleable_space_on_selected_member_clears_the_selection() {
        // CUP-08 keyboard path: `Space` on the focused, selected,
        // toggleable member clears the group like a re-click.
        let mut app = test_app();
        let (owner, members) = spawn_toggleable_group(&mut app, &[10, 20], Some(10), 10);
        app.update();

        let key = KeyboardInput {
            key_code: KeyCode::Space,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut()
            .trigger(FocusedInput::new(members[0], key, Entity::PLACEHOLDER));
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false]);
        assert_eq!(group_selected(&app, owner), None);
    }

    #[test]
    fn toggleable_activate_clears_the_selection() {
        // Semantic activation of the selected toggleable member
        // clears the group (the pre-existing `Activate` path).
        let mut app = test_app();
        let (owner, members) = spawn_toggleable_group(&mut app, &[10, 20], Some(10), 10);
        app.update();

        app.world_mut().trigger(Activate { entity: members[0] });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![false, false]);
        assert_eq!(group_selected(&app, owner), None);
    }

    #[test]
    fn nontoggleable_reclick_keeps_the_selection() {
        // Without `toggleable`, re-activating the selected member is
        // a no-op on every path (Flutter's default radio behaviour).
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, &[10, 20], Some(10));
        app.update();

        app.world_mut().trigger(ValueChange::<Entity> {
            source: owner,
            value: members[0],
            is_final: true,
        });
        app.world_mut().trigger(PointerClick {
            entity: members[0],
            pointer: pointer_at(Vec2::new(8.0, 8.0)),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            duration: Duration::from_millis(10),
            count: 1,
        });
        app.world_mut().trigger(Activate { entity: members[0] });
        app.update();
        assert_eq!(selected_flags(&app, &members), vec![true, false]);
        assert_eq!(group_selected(&app, owner), Some(10));
        assert!(app.world().entity(members[0]).contains::<Checked>());
    }
}
