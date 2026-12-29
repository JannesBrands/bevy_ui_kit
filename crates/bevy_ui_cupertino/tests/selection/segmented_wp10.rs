//! WP-10 segmented tests, split from `segmented` for the LOC limit:
//! the `RadioGroup` consolidation (C21), sliding content effects and
//! geometry (C22/C23), separator binding / runtime RTL / width
//! adoption (C24), plus the re-audit follow-ups in the same files
//! (C-03 momentary dedup, C-28 min-height/ambient font, C-29
//! separator fade, C-47 no focus halo).

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use accesskit::{Role, Toggled};
use bevy::app::App;
use bevy::color::{Alpha as _, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::math::Vec2;
use bevy::ui::{
    BorderColor, BoxShadow, Checked, ComputedNode, FlexDirection, Node, Outline, UiRect,
    UiTransform, Val,
};
use bevy::ui_widgets::{Button, RadioButton, RadioGroup, ValueChange};

use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedChanged, CupertinoSegmentedControlState,
    CupertinoSlidingSegmentedControl, CupertinoSlidingSegmentedControlState,
};
use bevy_ui_foundation::flutter_box_shadow;

use bevy_ui_cupertino::foundation::{TextScaler, UiOpacity};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::colors::CupertinoDynamicColor;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoFocusHalo, CupertinoTextDirection, CupertinoThemeData,
};

use super::common::{node, selection_test_app, spawn_widget, tick};
use super::segmented::{classic_control, sliding_control};
use super::{
    activate, child_with, collect, collected, drag_at, hit_data, pointer_at, press, release_at,
};

// ── WP-10: RadioGroup consolidation, content effects, geometry ────

/// Exactly the selected segment carries Bevy `Checked`.
fn checked_segments(app: &App, control: Entity) -> Vec<u32> {
    [0, 1, 2]
        .into_iter()
        .filter(|value| {
            let segment = child_with(app, control, CupertinoControlPart::Segment(*value));
            app.world().entity(segment).contains::<Checked>()
        })
        .collect()
}

/// Exactly the selected sliding segment carries Bevy `Checked`.
fn checked_sliding_segments(app: &App, control: Entity) -> Vec<u32> {
    [10, 20, 30]
        .into_iter()
        .filter(|value| {
            let segment = child_with(app, control, CupertinoControlPart::SlidingSegment(*value));
            app.world().entity(segment).contains::<Checked>()
        })
        .collect()
}

#[test]
fn settled_sliding_state_reports_no_change_and_widths_match_share_math() {
    // Settled behaviour pin for the allocation-free advance/widths
    // refactor: `advance` must report `false` when every spring/tween
    // is settled (the step system repaints only on `true`), and the
    // on-the-fly per-index widths must match the collected vector.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    app.update();
    let mut state = app
        .world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state");
    assert!(
        !state.advance(1.0 / 60.0, false),
        "settled state advances without change"
    );
    let widths = state.segment_widths();
    for (index, width) in widths.iter().enumerate() {
        assert_eq!(
            state.segment_width_at(index),
            *width,
            "on-the-fly width {index} matches the collected vector"
        );
    }
    assert_eq!(
        state.segment_width(),
        widths.first().copied().unwrap_or(0.0)
    );
    assert_eq!(state.segment_width_at(widths.len()), 0.0);
}

#[test]
fn classic_radio_group_checked_moves_exclusively_on_click_and_value_change() {
    // WP-10/C21: the classic control rides Bevy `RadioGroup` +
    // `RadioButton` (one exclusivity owner), not per-segment `Button`.
    use bevy::picking::events::PointerClick;
    use bevy::picking::pointer::PointerButton;

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);

    assert!(app.world().entity(control).contains::<RadioGroup>());
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        assert!(
            app.world().entity(segment).contains::<RadioButton>(),
            "segment {value} is a Bevy RadioButton"
        );
        assert!(
            !app.world().entity(segment).contains::<Button>(),
            "segment {value} no longer carries Button"
        );
    }
    assert_eq!(checked_segments(&app, control), vec![0]);

    // A real pointer click: Bevy's radio observer proposes the segment
    // via `ValueChange<Entity>`; the group observer applies it once.
    let segment2 = child_with(&app, control, CupertinoControlPart::Segment(2));
    app.world_mut().trigger(PointerClick {
        entity: segment2,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.update();
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSegmentedControlState>()
            .expect("segmented state");
        assert_eq!(state.selected_index, Some(2));
    }
    assert_eq!(checked_segments(&app, control), vec![2]);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 2,
        }]
    );

    // A direct group proposal moves the selection the same way.
    let segment1 = child_with(&app, control, CupertinoControlPart::Segment(1));
    app.world_mut().trigger(ValueChange::<Entity> {
        source: control,
        value: segment1,
        is_final: true,
    });
    app.update();
    assert_eq!(checked_segments(&app, control), vec![1]);
    assert_eq!(collected(&events).len(), 2);
    assert_eq!(collected(&events)[1].value, 1);

    // Programmatic selection writes sync `Checked` in the step system
    // without emitting.
    app.world_mut()
        .get_mut::<CupertinoSegmentedControlState>(control)
        .expect("segmented state")
        .select_index(0);
    app.update();
    app.update();
    assert_eq!(checked_segments(&app, control), vec![0]);
    assert_eq!(collected(&events).len(), 2);
}

#[test]
fn classic_group_focused_arrows_and_home_end_navigate_via_radio_group() {
    // WP-10 acceptance: arrow/Home/End navigation over Bevy's
    // `RadioGroup` (group-focused key handler -> `ValueChange<Entity>`).
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(control, bevy::input_focus::FocusCause::Navigated);

    let key_on_root = |app: &mut App, key_code: KeyCode| {
        app.world_mut().trigger(FocusedInput::new(
            control,
            KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        app.update();
        app.update();
    };
    let selected = |app: &App| {
        app.world()
            .entity(control)
            .get::<CupertinoSegmentedControlState>()
            .expect("segmented state")
            .selected_index
    };

    key_on_root(&mut app, KeyCode::ArrowRight);
    assert_eq!(selected(&app), Some(1), "group ArrowRight selects next");
    key_on_root(&mut app, KeyCode::End);
    assert_eq!(selected(&app), Some(2), "group End selects last");
    key_on_root(&mut app, KeyCode::Home);
    assert_eq!(selected(&app), Some(0), "group Home selects first");
    key_on_root(&mut app, KeyCode::ArrowLeft);
    assert_eq!(selected(&app), Some(2), "group ArrowLeft wraps to last");
    assert_eq!(
        collected(&events)
            .iter()
            .map(|event| event.value)
            .collect::<Vec<_>>(),
        vec![1, 2, 0, 2]
    );
    assert_eq!(checked_segments(&app, control), vec![2]);
}

#[test]
fn sliding_radio_group_checked_moves_exclusively_on_click_and_value_change() {
    // F-16/WP-26-10: the sliding control rides Bevy `RadioGroup` +
    // `RadioButton` (one exclusivity owner), exactly like the
    // classic control above — not per-segment `Button`.
    use bevy::picking::events::PointerClick;
    use bevy::picking::pointer::PointerButton;

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();

    assert!(app.world().entity(control).contains::<RadioGroup>());
    for value in [10, 20, 30] {
        let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(value));
        assert!(
            app.world().entity(segment).contains::<RadioButton>(),
            "segment {value} is a Bevy RadioButton"
        );
        assert!(
            !app.world().entity(segment).contains::<Button>(),
            "segment {value} no longer carries Button"
        );
    }
    assert_eq!(checked_sliding_segments(&app, control), vec![10]);

    // Semantics ride the radio contract: RadioButton role, item
    // label, selected/toggled on the checked segment only
    // (Flutter `sliding_segmented_control.dart:891-901` semantics
    // inside a `RadioGroup`).
    let first = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let node = app
        .world()
        .get::<AccessibilityNode>(first)
        .expect("segment accessibility node");
    assert_eq!(node.role(), Role::RadioButton);
    assert_eq!(node.label(), Some("A"));
    assert_eq!(node.is_selected(), Some(true));
    assert_eq!(node.toggled(), Some(Toggled::True));
    let second = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    let node = app
        .world()
        .get::<AccessibilityNode>(second)
        .expect("segment accessibility node");
    assert_eq!(node.role(), Role::RadioButton);
    assert_eq!(node.label(), Some("B"));
    assert_eq!(node.is_selected(), Some(false));
    assert_eq!(node.toggled(), Some(Toggled::False));

    // A real pointer click: Bevy's radio observer proposes the
    // segment via `ValueChange<Entity>`; the group observer applies
    // it once.
    let segment30 = child_with(&app, control, CupertinoControlPart::SlidingSegment(30));
    app.world_mut().trigger(PointerClick {
        entity: segment30,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.update();
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert_eq!(state.selected_index, Some(2));
    }
    assert_eq!(checked_sliding_segments(&app, control), vec![30]);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 30,
        }]
    );

    // A direct group proposal moves the selection the same way.
    let segment20 = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    app.world_mut().trigger(ValueChange::<Entity> {
        source: control,
        value: segment20,
        is_final: true,
    });
    app.update();
    assert_eq!(checked_sliding_segments(&app, control), vec![20]);
    assert_eq!(collected(&events).len(), 2);
    assert_eq!(collected(&events)[1].value, 20);

    // Programmatic selection writes sync `Checked` in the step
    // system without emitting.
    app.world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state")
        .select_index(0);
    app.update();
    app.update();
    assert_eq!(checked_sliding_segments(&app, control), vec![10]);
    assert_eq!(collected(&events).len(), 2);

    // Clicking the already-checked segment proposes nothing (Bevy's
    // radio click gate): no new event, selection stays.
    let segment10 = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    app.world_mut().trigger(PointerClick {
        entity: segment10,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.update();
    assert_eq!(collected(&events).len(), 2);
    assert_eq!(checked_sliding_segments(&app, control), vec![10]);
}

#[test]
fn sliding_arrows_home_end_space_and_group_keys_navigate_via_radio_group() {
    // F-16/WP-26-10 acceptance: segment-focused arrows/`Home`/`End`
    // rove focus and selection through the `ValueChange` pair (the
    // classic-control mirror), focused `Space` rides Bevy's radio
    // key handler, and group-focused arrows ride Bevy's
    // `RadioGroup` handler — exactly one event per key.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();
    let first = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let second = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    let third = child_with(&app, control, CupertinoControlPart::SlidingSegment(30));

    let key_on = |app: &mut App, entity: Entity, key_code: KeyCode| {
        app.world_mut().trigger(FocusedInput::new(
            entity,
            KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        app.update();
        app.update();
    };
    let selected = |app: &App| {
        app.world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state")
            .selected_index
    };

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, bevy::input_focus::FocusCause::Navigated);
    key_on(&mut app, first, KeyCode::ArrowRight);
    assert_eq!(selected(&app), Some(1), "segment ArrowRight roves");
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(second));
    assert_eq!(checked_sliding_segments(&app, control), vec![20]);
    // Roving tab index follows the selection.
    assert_eq!(
        app.world().entity(second).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    assert_eq!(
        app.world().entity(first).get::<TabIndex>(),
        Some(&TabIndex(-1))
    );

    key_on(&mut app, second, KeyCode::End);
    assert_eq!(selected(&app), Some(2), "segment End selects last");
    key_on(&mut app, third, KeyCode::Home);
    assert_eq!(selected(&app), Some(0), "segment Home selects first");

    // Focused Space on an unchecked segment (Bevy radio key path).
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(second, bevy::input_focus::FocusCause::Navigated);
    key_on(&mut app, second, KeyCode::Space);
    assert_eq!(selected(&app), Some(1), "segment Space checks it");

    // Group-focused arrow (Bevy `RadioGroup` key handler).
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(control, bevy::input_focus::FocusCause::Navigated);
    key_on(&mut app, control, KeyCode::ArrowRight);
    assert_eq!(selected(&app), Some(2), "group ArrowRight selects next");

    assert_eq!(
        collected(&events)
            .iter()
            .map(|event| event.value)
            .collect::<Vec<_>>(),
        vec![20, 30, 10, 20, 30]
    );
    assert_eq!(checked_sliding_segments(&app, control), vec![30]);
}

#[test]
fn sliding_drag_end_outside_release_commits_highlighted_segment() {
    // Flutter's drag recognizer commits on `onEnd` wherever the
    // pointer is released (`sliding_segmented_control.dart:808-824`):
    // Bevy targets `PointerRelease` at previously hovered entities,
    // so an outside release reaches only the press entity's
    // `PointerDragEnd` — the finish commits the highlighted segment
    // there, exactly once (the switch `finish_switch_press` shape).
    use bevy::picking::events::PointerDragEnd;
    use bevy::picking::pointer::PointerButton;

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();
    let home = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));

    press(&mut app, home, 30.0);
    drag_at(&mut app, home, 120.0, 90.0);
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert_eq!(state.selected_index, Some(0), "not committed mid-drag");
        assert_eq!(state.highlighted_index(), Some(2));
    }
    assert!(collected(&events).is_empty(), "no event before the end");

    app.world_mut().trigger(PointerDragEnd {
        entity: home,
        pointer: pointer_at(120.0),
        button: PointerButton::Primary,
        distance: Vec2::new(90.0, 0.0),
    });
    app.update();
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert_eq!(state.selected_index, Some(2), "drag end commits");
        assert!(!state.dragging && !state.pressed, "press cycle closed");
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 30,
        }]
    );
    assert_eq!(checked_sliding_segments(&app, control), vec![30]);

    // A paired release afterwards (already finished) commits
    // nothing more.
    release_at(&mut app, home, 120.0);
    assert_eq!(collected(&events).len(), 1);
}

#[test]
fn classic_separator_border_color_follows_theme_flip() {
    // WP-10/C24: the separator colour is bound (`CupertinoBorderColor`)
    // so a runtime theme flip re-resolves it instead of leaving the
    // spawn-time colour stale.
    let border = CupertinoDynamicColor::with_dark(
        Color::srgba_u8(255, 0, 0, 255),
        Color::srgba_u8(0, 200, 0, 255),
    );
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control()
            .border_color(border)
            .spawn(commands, parent, theme)
    });
    let segment = child_with(&app, control, CupertinoControlPart::Segment(0));
    // Side strokes are outlines now (centred on each edge, no layout
    // width consumed); the outline colour follows the border binding.
    // The outer frame is the overlay border; separators share its colour.
    let right_border = |app: &App| {
        // The overlay frame node is the root child with a 1dp border
        // on every side (occluders and separators have none).
        let overlay = app
            .world()
            .entity(control)
            .get::<Children>()
            .expect("root children")
            .iter()
            .copied()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<Node>()
                    .is_some_and(|node| node.border == UiRect::all(Val::Px(1.0)))
            })
            .expect("overlay node");
        app.world()
            .entity(overlay)
            .get::<BorderColor>()
            .expect("overlay border")
            .top
    };
    let _ = segment;
    assert_eq!(right_border(&app), Color::srgba_u8(255, 0, 0, 255));

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    app.update();
    assert_eq!(
        right_border(&app),
        Color::srgba_u8(0, 200, 0, 255),
        "separator re-resolves to the dark variant after the flip"
    );
}

#[test]
fn classic_runtime_rtl_flip_updates_row_and_separator_side() {
    // WP-10/C24: a runtime direction flip re-derives the row
    // direction and the separator's physical side in the step system.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let first = child_with(&app, control, CupertinoControlPart::Segment(0));
    let last = child_with(&app, control, CupertinoControlPart::Segment(2));
    // Side strokes are outlines on every segment (centred on each
    // edge, symmetric under RTL), so segment borders stay zero and
    // the row direction alone carries the flip.
    assert_eq!(node(&app, control).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, first).border, UiRect::default());
    assert_eq!(node(&app, last).border, UiRect::default());
    assert!(
        app.world()
            .entity(control)
            .get::<Children>()
            .expect("root children")
            .last()
            .is_some_and(|overlay| app.world().entity(*overlay).get::<BorderColor>().is_some())
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    app.update();
    app.update();
    assert_eq!(
        node(&app, control).flex_direction,
        FlexDirection::RowReverse
    );
    assert_eq!(node(&app, first).border, UiRect::default());
    assert_eq!(node(&app, last).border, UiRect::default());

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Ltr;
    app.update();
    app.update();
    assert_eq!(node(&app, control).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, first).border, UiRect::default());
}

#[test]
fn classic_widths_are_adopted_from_computed_layout() {
    // WP-10/C24: root/segment widths are adopted post-layout from
    // `ComputedNode`, and the widest segment becomes the shared
    // flex basis (Flutter's equal widest-label segments).
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let fake_layout = |app: &mut App, entity: Entity, width: f32| {
        app.world_mut().entity_mut(entity).insert(ComputedNode {
            size: Vec2::new(width, 28.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    };
    fake_layout(&mut app, control, 300.0);
    for (value, width) in [(0, 80.0), (1, 100.0), (2, 120.0)] {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        fake_layout(&mut app, segment, width);
    }
    app.update();

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(state.width, 300.0);
    assert_eq!(state.segment_widths, vec![80.0, 100.0, 120.0]);
    // CUP-16: Flutter `_calculateChildSize` caps the widest intrinsic
    // width at the available per-segment share (`maxWidth / childCount`,
    // `segmented_control.dart:751-767`); the side borders ride inside
    // the segment bases, so all 300 dp divide across three segments.
    let capped_basis = 300.0 / 3.0;
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let basis = node(&app, segment).flex_basis;
        assert!(
            matches!(basis, Val::Px(width) if (width - capped_basis).abs() < 1e-4),
            "segment {value} basis capped at available share: {basis:?}"
        );
        assert_eq!(node(&app, segment).flex_grow, 0.0);
    }
}

#[test]
fn classic_min_height_and_ambient_font_size() {
    // Re-audit C-28: height is a floor (`max(28, intrinsic)`) and the
    // label font is the ambient theme text style (17 pt default),
    // not a hard 28 dp height / 14 pt font.
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size = 20.0;
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, control).height, Val::Auto);
    assert_eq!(node(&app, control).min_height, Val::Px(28.0));
    let segment = child_with(&app, control, CupertinoControlPart::Segment(0));
    let font = app
        .world()
        .entity(super::segment_label(&app, segment))
        .get::<bevy::text::TextFont>()
        .expect("segment font");
    assert_eq!(font.font_size, bevy::text::FontSize::Px(20.0));
}

#[test]
fn classic_segment_font_holds_under_no_scaling_until_removed() {
    // WP-3 rollout: a subtree `noScaling` scaler
    // (`painting/text_scaler.dart:32`) holds the classic segment
    // font at its authored ambient size (17 pt) against theme
    // scale 2.0, and removing the scaler re-scales it on the next
    // frame (the removal drain dues the font pass).
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let held = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((TextScaler::no_scaling(), Node::default()))
            .id()
    };
    let control = {
        let mut commands = app.world_mut().commands();
        classic_control().spawn(&mut commands, held, &theme)
    };
    app.world_mut().flush();
    app.update();
    let segment = child_with(&app, control, CupertinoControlPart::Segment(0));
    let label = super::segment_label(&app, segment);
    let font_of = |app: &App| {
        app.world()
            .entity(label)
            .get::<bevy::text::TextFont>()
            .expect("segment font")
            .font_size
    };
    assert_eq!(
        font_of(&app),
        bevy::text::FontSize::Px(17.0),
        "noScaling holds the authored size at theme scale 2.0"
    );

    app.world_mut().entity_mut(held).remove::<TextScaler>();
    app.update();
    assert_eq!(
        font_of(&app),
        bevy::text::FontSize::Px(34.0),
        "scaler removal re-scales to the ambient factor"
    );
}

#[test]
fn segmented_segments_carry_no_focus_halo() {
    // Re-audit C-47: Flutter paints no focus halo on classic or
    // sliding segments (the roving tab stop stays).
    let mut app = selection_test_app();
    let classic = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let sliding = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    app.update();
    for value in 0..3 {
        let segment = child_with(&app, classic, CupertinoControlPart::Segment(value));
        assert!(
            app.world()
                .entity(segment)
                .get::<CupertinoFocusHalo>()
                .is_none(),
            "classic segment {value} carries no halo"
        );
    }
    for value in [10, 20, 30] {
        let segment = child_with(&app, sliding, CupertinoControlPart::SlidingSegment(value));
        assert!(
            app.world()
                .entity(segment)
                .get::<CupertinoFocusHalo>()
                .is_none(),
            "sliding segment {value} carries no halo"
        );
    }
}

#[test]
fn sliding_thumb_and_separator_geometry_match_flutter() {
    // WP-10/C23 (`sliding_segmented_control.dart:34,47,1482-1496`):
    // at H=32 the thumb is top 2 / height 28 with two shadows and a
    // 0.5 rim; the separator is top 7 / height 18.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let thumb = child_with(&app, control, CupertinoControlPart::SlidingThumb);
    let thumb_node = node(&app, thumb);
    assert_eq!(thumb_node.top, Val::Px(2.0));
    assert_eq!(thumb_node.height, Val::Px(28.0));
    assert_eq!(thumb_node.width, Val::Px(58.0));
    assert_eq!(thumb_node.left, Val::Px(2.0));

    let shadows = app
        .world()
        .entity(thumb)
        .get::<BoxShadow>()
        .expect("thumb shadows");
    assert_eq!(shadows.0.len(), 2);
    for (shadow, (alpha, blur)) in shadows.0.iter().zip([(0x1F, 8.0), (0x0A, 1.0)]) {
        let color = Color::srgba_u8(0, 0, 0, alpha);
        assert_eq!(
            *shadow,
            flutter_box_shadow(color, Vec2::new(0.0, 3.0), blur, 0.0)
        );
    }
    let outline = app
        .world()
        .entity(thumb)
        .get::<Outline>()
        .expect("thumb rim outline");
    assert_eq!(outline.width, Val::Px(0.5));
    assert_eq!(outline.offset, Val::Px(0.5));
    assert_eq!(outline.color, Color::srgba_u8(0, 0, 0, 10));

    let separator = child_with(&app, control, CupertinoControlPart::SlidingSeparator);
    let separator_node = node(&app, separator);
    assert_eq!(separator_node.top, Val::Px(7.0));
    assert_eq!(separator_node.height, Val::Px(18.0));
    assert_eq!(separator_node.width, Val::Px(1.0));
}

#[test]
fn sliding_pressed_content_fades_and_momentary_content_scales() {
    // WP-10/C22: pressed unhighlighted content fades towards 0.2
    // over 470 ms (mid-value at 235 ms is strictly between), and a
    // momentary press scales content towards the 1.05 peak through
    // the segment spring.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    press(&mut app, control, 80.0);
    tick(&mut app, Duration::from_millis(235));
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    let mid_opacity = state.content_opacity_at(1);
    assert!(
        mid_opacity > 0.2 && mid_opacity < 0.7,
        "pressed fade mid-value at 235 ms: {mid_opacity}"
    );
    assert_eq!(state.content_opacity_at(0), 1.0);
    let segment20 = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    // The fade bakes into the solved text colour alpha (Flutter's
    // sRGB AnimatedOpacity blend over the track composite), so the
    // node `UiOpacity` stays 1 and the binding alpha sits above the
    // nominal opacity for dark text on the light track.
    assert_eq!(
        app.world()
            .entity(segment20)
            .get::<UiOpacity>()
            .expect("content opacity")
            .0,
        1.0
    );
    let binding_alpha = app
        .world()
        .entity(segment20)
        .get::<bevy_ui_cupertino::foundations::theme::CupertinoTextColor>()
        .expect("text binding")
        .0
        .color
        .alpha();
    assert!(
        binding_alpha > mid_opacity && binding_alpha < 1.0,
        "solved text alpha {binding_alpha} vs nominal {mid_opacity}"
    );

    release_at(&mut app, control, 80.0);
    tick(&mut app, Duration::from_millis(470));
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_index, Some(1));
    assert!(
        state.content_opacity_at(1) > 0.99,
        "fade returns to opaque after commit: {}",
        state.content_opacity_at(1)
    );

    // Momentary content scale peaks towards 1.05 on press.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .is_momentary(true)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    press(&mut app, control, 20.0);
    tick(&mut app, Duration::from_millis(100));
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    let mid_scale = state.content_scale_at(0);
    assert!(
        mid_scale > 1.01 && mid_scale < 1.05,
        "momentary content scale mid-spring: {mid_scale}"
    );
    let segment10 = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let transform = app
        .world()
        .entity(segment10)
        .get::<UiTransform>()
        .expect("segment transform");
    assert!((transform.scale.x - mid_scale).abs() < 1e-4);
}

#[test]
fn sliding_momentary_tap_emits_exactly_once() {
    // Re-audit C-03 + F-16/WP-26-10: a momentary tap must emit
    // exactly once across the paired click proposal and the
    // release commit (Bevy backend order: `PointerClick` ->
    // `ValueChange<Entity>` -> `PointerRelease` ->
    // `PointerDragEnd`), the dedup token's lifetime is bound to
    // the drag end, and a later keyboard/semantic `Activate` is
    // never eaten by it.
    use bevy::picking::events::{PointerClick, PointerDragEnd};
    use bevy::picking::pointer::PointerButton;

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .is_momentary(true)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();
    let segment20 = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));

    // Momentary mode carries no persistent `Checked` (Flutter's
    // null highlighted index), even on the group-value segment.
    assert!(
        checked_sliding_segments(&app, control).is_empty(),
        "momentary segments are never Checked"
    );

    press(&mut app, segment20, 80.0);
    // The paired click: Bevy's radio observer proposes segment 20
    // while the press cycle is still open — swallowed here, the
    // release finish owns the single momentary emission.
    app.world_mut().trigger(PointerClick {
        entity: segment20,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.update();
    assert!(
        collected(&events).is_empty(),
        "click proposal during the open press cycle does not emit"
    );

    release_at(&mut app, segment20, 80.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 20,
        }],
        "the release finish emits the tap exactly once"
    );
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert_eq!(
            state.selected_index,
            Some(0),
            "momentary keeps no selection"
        );
    }

    // The drag end binds the dedup token off (no click follows a
    // finished press), so the next activations fire again.
    app.world_mut().trigger(PointerDragEnd {
        entity: segment20,
        pointer: pointer_at(80.0),
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
    });
    app.update();
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert!(
            !state.momentary_press_emitted,
            "no dedup token survives the drag end"
        );
    }

    // A semantic `Activate` after the tap is genuine (a
    // `RadioButton` emits no automatic `Activate`): it fires, it
    // is not eaten by the dedup token (F-16 regression).
    activate(&mut app, segment20);
    assert_eq!(collected(&events).len(), 2, "semantic Activate fires");
    assert_eq!(collected(&events)[1].value, 20);
}

#[test]
fn sliding_momentary_keyboard_after_tap_is_not_eaten() {
    // F-16 stale-token regression: a momentary release arms the
    // dedup token for its paired click proposal; bound to the
    // drag end (and the idle pass), it must not eat the next
    // keyboard activation. The arrow rides the radio proposal
    // pair and emits in momentary mode without selecting.
    use bevy::picking::events::PointerDragEnd;
    use bevy::picking::pointer::PointerButton;

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .is_momentary(true)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();
    let segment10 = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let segment20 = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));

    press(&mut app, control, 80.0);
    release_at(&mut app, control, 80.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 20,
        }]
    );

    // Drag end closes the press cycle's token lifetime.
    app.world_mut().trigger(PointerDragEnd {
        entity: control,
        pointer: pointer_at(80.0),
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
    });
    app.update();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(segment10, bevy::input_focus::FocusCause::Navigated);
    app.world_mut().trigger(FocusedInput::new(
        segment10,
        KeyboardInput {
            key_code: KeyCode::ArrowRight,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
        Entity::PLACEHOLDER,
    ));
    app.update();
    app.update();
    assert_eq!(collected(&events).len(), 2, "arrow proposal fires");
    assert_eq!(collected(&events)[1].value, 20);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(segment20),
        "focus roved with the arrow"
    );
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(
        state.selected_index,
        Some(0),
        "momentary arrow keeps no selection"
    );
}

#[test]
fn sliding_separator_fades_over_412ms_next_to_the_highlight() {
    // WP-10/C22 (re-audit C-29): separators ease over 412 ms instead
    // of flipping binary — mid-fade values are strictly between.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let opacity = |app: &App, index: usize| {
        app.world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state")
            .separator_opacity_at(index)
    };
    // Separator 0 touches the highlighted segment 10: starts faded.
    assert_eq!(opacity(&app, 0), 0.0);
    assert_eq!(opacity(&app, 1), 1.0);

    let segment20 = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    activate(&mut app, segment20);
    tick(&mut app, Duration::from_millis(206));
    let mid = opacity(&app, 1);
    assert!(
        mid > 0.05 && mid < 0.5,
        "separator 1 mid-fade at 206 ms: {mid}"
    );
    tick(&mut app, Duration::from_millis(300));
    assert!(
        opacity(&app, 1) < 0.05,
        "separator 1 settled faded: {}",
        opacity(&app, 1)
    );
}
