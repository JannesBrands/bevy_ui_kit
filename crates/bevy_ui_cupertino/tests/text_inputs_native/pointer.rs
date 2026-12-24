//! Clicks and the selection toolbar in a text field with Bevy's native editor.

use super::{
    focus_native, inter, native_app, native_of, order_text_systems, settle, spawn_field, state_of,
};

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::color::Alpha as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::text::{
    ComputedTextBlock, EditableText, TextBackgroundColor, TextCursorStyle, TextFont, TextLayoutInfo,
};
use bevy::ui::{
    AlignItems, ComputedNode, ComputedStackIndex, FlexDirection, Node, UiGlobalTransform, UiRect,
    Val,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchTextField, CupertinoTapOutside, CupertinoTextField, CupertinoTextFieldState,
    CupertinoTextFieldSurface, CupertinoTextSelectionActionKind, CupertinoTextSelectionFormFactor,
    CupertinoTextSelectionToolbarAuto, CupertinoTextSelectionToolbarButton,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_foundation::test_support::pointer_at;

/// A field "hello world" with a real font, its editor, its surface, and the
/// position of the second word.
fn spawn_words(
    app: &mut App,
    form_factor: CupertinoTextSelectionFormFactor,
    search: bool,
) -> (Entity, Entity, Entity, Vec2) {
    let owner = spawn_field(app, |commands, parent, theme| {
        if search {
            CupertinoSearchTextField::new()
                .query("hello world")
                .selection_form_factor(form_factor)
                .spawn(commands, parent, theme)
        } else {
            CupertinoTextField::new()
                .value("hello world")
                .selection_form_factor(form_factor)
                .spawn(commands, parent, theme)
        }
    });
    // A toolbar stays inside the root, so the root needs a size.
    let root = app.world().get::<ChildOf>(owner).unwrap().parent();
    let mut node = app.world_mut().get_mut::<Node>(root).unwrap();
    node.width = Val::Px(800.0);
    node.height = Val::Px(600.0);
    let native = native_of(app, owner);
    let font = inter(app);
    app.world_mut().get_mut::<TextFont>(native).unwrap().font = font;
    settle(app, 3);
    let (surface, _) = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFieldSurface)>()
        .single(app.world())
        .unwrap();
    let node = app.world().get::<ComputedNode>(native).unwrap();
    let transform = app.world().get::<UiGlobalTransform>(native).unwrap();
    let width = app.world().get::<TextLayoutInfo>(native).unwrap().size.x;
    let start = node.size().x.mul_add(-0.5, transform.translation.x);
    let word = Vec2::new(width.mul_add(0.75, start), transform.translation.y);
    (owner, native, surface, word)
}

/// Presses and releases `button` on `entity`. Bevy moves the focus to the
/// field on each press.
fn click(app: &mut App, entity: Entity, position: Vec2, button: PointerButton, count: u8) {
    let hit = HitData::new(entity, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(position),
        button,
        hit: hit.clone(),
        count,
    });
    settle(app, 3);
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer_at(position),
        button,
        hit,
        duration: Duration::from_millis(50),
        count,
    });
    settle(app, 3);
}

/// Whether the selection of the editor `native` is painted: as background of
/// a span, or by Bevy from the rectangles of the editor.
fn selection_is_painted(app: &App, native: Entity) -> bool {
    let world = app.world();
    let layout = world.get::<TextLayoutInfo>(native).unwrap();
    let block = world.get::<ComputedTextBlock>(native).unwrap();
    let by_editor = !layout.selection_rects.is_empty()
        && world
            .get::<TextCursorStyle>(native)
            .is_some_and(|style| !style.selection_color.is_fully_transparent());
    let by_span = layout.run_geometry.iter().any(|run| {
        block
            .entities()
            .get(run.section_index as usize)
            .is_some_and(|section| world.get::<TextBackgroundColor>(section.entity).is_some())
    });
    by_editor || by_span
}

/// The field moves the focus back to its editor after each press. The editor
/// keeps its selection meanwhile.
#[test]
fn a_double_click_selects_the_word_under_the_pointer() {
    let form_factor = CupertinoTextSelectionFormFactor::Mobile;
    for editor_first in [false, true] {
        let mut app = native_app();
        order_text_systems(&mut app, editor_first);
        let (owner, native, surface, word) = spawn_words(&mut app, form_factor, false);
        for count in [1, 2] {
            click(&mut app, surface, word, PointerButton::Primary, count);
        }
        assert_eq!(state_of(&app, owner).selection_range(), Some((6, 11)));
        assert!(
            selection_is_painted(&app, native),
            "editor first: {editor_first}"
        );

        // The focus leaves for good: the selection of the editor goes.
        app.world_mut().resource_mut::<InputFocus>().clear();
        settle(&mut app, 3);
        let editable = app.world().get::<EditableText>(native).unwrap();
        assert!(editable.editor().raw_selection().is_collapsed());
        assert!(!selection_is_painted(&app, native));
    }
}

/// The mobile toolbar does not cover the field, also if the field is at the
/// top of its parent. It is painted over what comes later.
#[test]
fn selection_toolbars_do_not_cover_the_field() {
    for (space, above) in [(200.0, true), (0.0, false)] {
        let mut app = native_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                padding: UiRect::top(Val::Px(space)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                ..Node::default()
            })
            .id();
        let mut section = || {
            commands
                .spawn((
                    Node {
                        width: Val::Px(400.0),
                        height: Val::Px(150.0),
                        flex_direction: FlexDirection::Column,
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id()
        };
        let (card, next) = (section(), section());
        let owner =
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, card, &theme);
        app.world_mut().flush();
        settle(&mut app, 2);
        focus_native(&mut app, owner);
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(owner)
            .unwrap()
            .select_all();
        settle(&mut app, 5);
        let toolbar = app
            .world_mut()
            .query::<(Entity, &CupertinoTextSelectionToolbarAuto)>()
            .single(app.world())
            .unwrap()
            .0;
        let vertical = |entity: Entity| {
            let node = app.world().get::<ComputedNode>(entity).unwrap();
            let transform = app.world().get::<UiGlobalTransform>(entity).unwrap();
            let half = node.size().y * 0.5;
            (
                transform.translation.y - half,
                transform.translation.y + half,
            )
        };
        let (field, bar) = (vertical(owner), vertical(toolbar));
        assert!(bar.1 - bar.0 > 30.0, "the toolbar has a size");
        let gap = if above {
            field.0 - bar.1
        } else {
            bar.0 - field.1
        };
        assert!(
            (gap - 8.0).abs() < 1.5,
            "space {space}: toolbar {bar:?} next to the field {field:?}"
        );
        let stack = |entity: Entity| {
            app.world()
                .get::<ComputedStackIndex>(entity)
                .map(|index| index.0)
        };
        assert!(stack(toolbar) > stack(next), "space {space}: paint order");
    }
}

/// A secondary press opens the desktop menu at the pointer, also with the
/// native editor, and the menu stays open.
#[test]
fn a_secondary_press_opens_the_desktop_menu() {
    let desktop = CupertinoTextSelectionFormFactor::Desktop;
    for search in [false, true] {
        let mut app = native_app();
        let (owner, _, surface, word) = spawn_words(&mut app, desktop, search);
        for position in [word, word + Vec2::new(4.0, 0.0)] {
            click(&mut app, surface, position, PointerButton::Secondary, 1);
            assert_eq!(state_of(&app, owner).selected_text(), "world");
            let (toolbar, _) = app
                .world_mut()
                .query::<(Entity, &CupertinoTextSelectionToolbarAuto)>()
                .single(app.world())
                .unwrap();
            let node = app.world().get::<ComputedNode>(toolbar).unwrap();
            let transform = app.world().get::<UiGlobalTransform>(toolbar).unwrap();
            let corner = transform.translation - node.size() * 0.5;
            assert!(
                (corner - position).abs().max_element() <= 1.0,
                "search {search}: menu {corner} at the pointer {position}"
            );
        }
    }
}

/// A press on a toolbar leaves the focus in the field, so its action reaches
/// the field. It is not a press outside the field.
#[test]
fn a_toolbar_button_applies_its_action_to_the_field() {
    use CupertinoTextSelectionActionKind::{Copy, SelectAll};

    for form_factor in [
        CupertinoTextSelectionFormFactor::Mobile,
        CupertinoTextSelectionFormFactor::Desktop,
    ] {
        for (action, expected) in [(Copy, (6, 11)), (SelectAll, (0, 11))] {
            let mut app = native_app();
            let outside = Arc::new(Mutex::new(0));
            let count = Arc::clone(&outside);
            app.add_observer(move |_: On<CupertinoTapOutside>| *count.lock().unwrap() += 1);
            let (owner, native, surface, word) = spawn_words(&mut app, form_factor, false);
            click(&mut app, surface, word, PointerButton::Secondary, 1);
            let (button, _) = app
                .world_mut()
                .query::<(Entity, &CupertinoTextSelectionToolbarButton)>()
                .iter(app.world())
                .find(|(_, button)| button.action == action)
                .unwrap();
            click(&mut app, button, word, PointerButton::Primary, 1);
            assert_eq!(state_of(&app, owner).selection_range(), Some(expected));
            assert_eq!(app.world().resource::<InputFocus>().get(), Some(native));
            assert_eq!(*outside.lock().unwrap(), 0);
        }
    }
}
