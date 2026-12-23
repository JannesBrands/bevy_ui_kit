//! md-inputs WP-29-1 acceptance tests (`plans/md-inputs.md` §Wave29,
//! re-audit #11 MAT-12-Rest/MAT-24-Rest/MAT-25-Rest).
//!
//! MAT-12: `error_style.color` fills Flutter's caret error chain
//! (`cursorErrorColor ?? errorStyle.color ?? scheme.error`,
//! `material/text_field.dart:1198-1201`).
//!
//! MAT-24: `PartialTypeStyle.color` drives every input-decoration text
//! slot, and `decoration_enabled(false)` is the complete Flutter
//! `decoration: null` path (`material/text_field.dart:421-428,1763-1777`)
//! including shell height/radius and the runtime fill/hover/notch flip.
//!
//! MAT-25: the selection toolbar/context menu is on by default, a
//! secondary click follows Flutter's platform split
//! (`widgets/text_selection.dart:2910-2933`), and tap-outside unfocus
//! is gated by pointer kind/platform (`widgets/editable_text.dart:6958-6989`).

use super::common::{
    component, field_state, hit_data, pointer_at, settle, spawn_ui, test_app, text_field_container,
};
use super::helpers::pointer_of;
use super::md_inputs_wp1_native_sync::native_app;

use super::{find_marked, focus, with_field_state};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::asset::AssetId;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::picking::events::{PointerPress, PointerRelease};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextColor, TextLayoutInfo};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ComputedNode, ComputedStackIndex,
    Display, UiGlobalTransform, UiRect, Val,
};
use bevy_ui_foundation::OverlayPortal;
use bevy_ui_foundation::numeric::usize_to_f32;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::text_inputs::{
    MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP, Md3AnchoredSelectionToolbar, Md3TextField,
    Md3TextFieldCaret, Md3TextFieldCounterText, Md3TextFieldFooterRow, Md3TextFieldHoverLayer,
    Md3TextFieldLabelText, Md3TextFieldNotchSegment, Md3TextFieldPlaceholderText,
    Md3TextFieldPrefixText, Md3TextFieldSuffixText, Md3TextFieldSupportingText,
    Md3TextFieldTapOutside, Md3TextFieldTapUpOutside, Md3TextFieldValueText,
};
use bevy_ui_material::foundations::input_decoration_theme::{
    Md3InputDecorationConstraints, Md3InputDecorationThemeData,
};
use bevy_ui_material::foundations::text_theme::PartialTypeStyle;
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeBorderColor};

fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(children) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in children.iter().copied() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

fn descendants_with<T: Component>(app: &App, root: Entity) -> Vec<Entity> {
    descendants(app, root)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<T>())
        .collect()
}

fn insert_line_layout(app: &mut App, field: Entity, count: usize) {
    let value = find_marked::<Md3TextFieldValueText>(app, field).expect("value text");
    let width = usize_to_f32(count) * 10.0;
    let layout = TextLayoutInfo {
        scale_factor: 1.0,
        glyphs: (0..count)
            .map(|index| PositionedGlyph {
                position: Vec2::new((usize_to_f32(index) + 0.5) * 10.0, 10.0),
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            })
            .collect(),
        size: Vec2::new(width, 20.0),
        ..TextLayoutInfo::default()
    };
    let computed = ComputedNode {
        size: Vec2::new(width, 20.0),
        content_size: Vec2::new(width, 20.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    };
    app.world_mut().entity_mut(value).insert((
        layout,
        computed,
        UiGlobalTransform::from_translation(Vec2::new(width, 20.0) * 0.5),
    ));
}

fn set_theme_input_data(app: &mut App, data: Md3InputDecorationThemeData) {
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme = Some(data);
}

/// MAT-12-Rest: `errorStyle.color` sits between `cursorErrorColor` and
/// `scheme.error` in the caret chain, repaints on runtime error flips,
/// stays unbound, and loses to an explicit `cursorErrorColor`.
#[test]
fn caret_error_color_uses_input_decoration_error_style_color() {
    let mut app = test_app();
    let style_error = Color::srgb(0.8, 0.15, 0.1);
    let explicit_error = Color::srgb(0.1, 0.15, 0.8);
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            error_style: Some(PartialTypeStyle::new().with_color(style_error)),
            ..Md3InputDecorationThemeData::default()
        },
    );
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("a@b").spawn(parent, theme)
    });
    let explicit = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .value("a@b")
            .error_text("Invalid")
            .cursor_error_color(explicit_error)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        scheme.primary,
        "resting caret stays primary"
    );

    with_field_state(&mut app, field, |state| {
        state.error_text = "Invalid".to_owned();
    });
    settle(&mut app);
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        style_error,
        "error caret uses errorStyle.color (text_field.dart:1199)"
    );
    assert!(
        app.world()
            .entity(caret)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "a style-coloured caret is unbound"
    );

    with_field_state(&mut app, field, |state| {
        state.error_text.clear();
        state.error_decoration = false;
    });
    settle(&mut app);
    assert_eq!(
        component::<BackgroundColor>(&app, caret).0,
        scheme.primary,
        "leaving error restores the primary caret"
    );

    let explicit_caret = find_marked::<Md3TextFieldCaret>(&app, explicit).expect("explicit caret");
    assert_eq!(
        component::<BackgroundColor>(&app, explicit_caret).0,
        explicit_error,
        "cursorErrorColor wins over errorStyle.color"
    );
    assert!(
        app.world()
            .entity(explicit_caret)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "explicit caret stays unbound"
    );
}

/// MAT-24-Rest: each input-decoration text-style colour wins over the
/// slot's role token in spawn/visual sync; style-coloured children carry
/// no `ThemeTextColor` binding and update when error/helper flips.
#[test]
fn input_decoration_text_styles_apply_style_colors() {
    let mut app = test_app();
    let label_color = Color::srgb(0.11, 0.22, 0.33);
    let floating_color = Color::srgb(0.21, 0.32, 0.43);
    let hint_color = Color::srgb(0.31, 0.42, 0.53);
    let prefix_color = Color::srgb(0.41, 0.52, 0.63);
    let suffix_color = Color::srgb(0.51, 0.62, 0.73);
    let helper_color = Color::srgb(0.61, 0.72, 0.83);
    let error_color = Color::srgb(0.71, 0.82, 0.93);
    let counter_color = Color::srgb(0.81, 0.92, 0.13);
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            label_style: Some(PartialTypeStyle::new().with_color(label_color)),
            floating_label_style: Some(PartialTypeStyle::new().with_color(floating_color)),
            hint_style: Some(PartialTypeStyle::new().with_color(hint_color)),
            prefix_style: Some(PartialTypeStyle::new().with_color(prefix_color)),
            suffix_style: Some(PartialTypeStyle::new().with_color(suffix_color)),
            helper_style: Some(PartialTypeStyle::new().with_color(helper_color)),
            error_style: Some(PartialTypeStyle::new().with_color(error_color)),
            counter_style: Some(PartialTypeStyle::new().with_color(counter_color)),
            ..Md3InputDecorationThemeData::default()
        },
    );
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("ab")
            .placeholder("Hint")
            .prefix("Dr.")
            .suffix("PhD")
            .supporting_text("Help")
            .max_chars(10)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("hint");
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, field).expect("prefix");
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, field).expect("suffix");
    let supporting = find_marked::<Md3TextFieldSupportingText>(&app, field).expect("supporting");
    let counter = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter");
    for (name, entity, expected) in [
        ("label", label, floating_color),
        ("hint", hint, hint_color),
        ("prefix", prefix, prefix_color),
        ("suffix", suffix, suffix_color),
        ("supporting", supporting, helper_color),
        ("counter", counter, counter_color),
    ] {
        assert_eq!(
            component::<TextColor>(&app, entity).0,
            expected,
            "{name} uses its PartialTypeStyle.color"
        );
        assert!(
            app.world()
                .entity(entity)
                .get::<bevy_ui_material::ThemeTextColor>()
                .is_none(),
            "{name} style colour stays unbound"
        );
    }

    with_field_state(&mut app, field, |state| {
        state.error_text = "Invalid".to_owned();
    });
    settle(&mut app);
    assert_eq!(
        component::<TextColor>(&app, supporting).0,
        error_color,
        "error supporting text uses errorStyle.color"
    );
}

/// MAT-24-Rest + MAT-12: a floating errored label falls back to
/// `errorStyle.color` when neither label style sets its own colour, and
/// the inline label keeps `labelStyle.color`.
#[test]
fn floating_error_label_uses_error_style_color_fallback() {
    let mut app = test_app();
    let style_error = Color::srgb(0.9, 0.2, 0.2);
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            error_style: Some(PartialTypeStyle::new().with_color(style_error)),
            ..Md3InputDecorationThemeData::default()
        },
    );
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .error_text("Invalid")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    assert_eq!(component::<TextColor>(&app, label).0, style_error);
}

/// MAT-24-Rest: `decoration_enabled(false)` is the complete bare
/// `decoration: null` path — spawn omits the shell reserves and children,
/// and the runtime flip hides/restores fill, hover, notch, shell padding,
/// extra height, and corner radius.
#[test]
fn decoration_disabled_is_complete_bare_path_and_runtime_flip_restores() {
    let mut app = test_app();
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            constraints: Some(Md3InputDecorationConstraints {
                min_height_dp: Some(60.0),
                max_height_dp: Some(90.0),
                ..Md3InputDecorationConstraints::default()
            }),
            ..Md3InputDecorationThemeData::default()
        },
    );
    let build = |decoration: bool,
                 parent: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>,
                 theme: &Md3Theme| {
        Md3TextField::new("Name")
            .variant(bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Outlined)
            .filled(true)
            .value("Ada")
            .floating_label_behavior(
                bevy_ui_material::components::text_inputs::Md3FloatingLabelBehavior::Always,
            )
            .supporting_text("Help")
            .max_chars(10)
            .prefix("Dr.")
            .suffix("PhD")
            .decoration_enabled(decoration)
            .spawn(parent, theme)
    };
    let bare = spawn_ui(&mut app, |parent, theme| build(false, parent, theme));
    let dressed = spawn_ui(&mut app, |parent, theme| build(true, parent, theme));
    settle(&mut app);

    // B25-01: height reserves live on the field wrapper; the
    // decorated shell (border/radius/padding/fill) lives on the
    // container child.
    let bare_container = text_field_container(&app, bare);
    let dressed_container = text_field_container(&app, dressed);
    let bare_node = component::<Node>(&app, bare);
    let bare_shell = component::<Node>(&app, bare_container);
    assert_eq!(bare_shell.border, UiRect::ZERO);
    assert_eq!(bare_shell.border_radius, BorderRadius::ZERO);
    assert_eq!(bare_shell.padding, UiRect::ZERO);
    assert_eq!(bare_node.min_height, Val::Auto);
    assert_eq!(bare_node.max_height, Val::Auto);
    assert_eq!(
        component::<BackgroundColor>(&app, bare_container).0,
        Color::NONE
    );
    assert!(
        app.world()
            .entity(bare_container)
            .get::<ThemeBackgroundColor>()
            .is_none()
    );
    assert!(app.world().entity(bare).get::<ThemeBorderColor>().is_none());
    for missing in [
        find_marked::<Md3TextFieldLabelText>(&app, bare),
        find_marked::<Md3TextFieldSupportingText>(&app, bare),
        find_marked::<Md3TextFieldCounterText>(&app, bare),
        find_marked::<Md3TextFieldFooterRow>(&app, bare),
        find_marked::<Md3TextFieldPrefixText>(&app, bare),
        find_marked::<Md3TextFieldSuffixText>(&app, bare),
        find_marked::<Md3TextFieldHoverLayer>(&app, bare),
        find_marked::<Md3TextFieldNotchSegment>(&app, bare),
    ] {
        assert_eq!(missing, None, "bare field spawns no decoration child");
    }

    let initial = component::<Node>(&app, dressed_container);
    let dressed_fill = component::<BackgroundColor>(&app, dressed_container).0;
    assert_ne!(initial.min_height, Val::Auto);
    assert_eq!(initial.max_height, Val::Px(90.0));
    assert_ne!(initial.padding, UiRect::ZERO);
    assert_ne!(initial.border_radius, BorderRadius::ZERO);
    assert_ne!(dressed_fill, Color::NONE);
    assert!(
        app.world()
            .entity(dressed_container)
            .get::<ThemeBackgroundColor>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(dressed)
            .get::<ThemeBorderColor>()
            .is_some()
    );
    let hover = find_marked::<Md3TextFieldHoverLayer>(&app, dressed).expect("hover layer");
    let notches = descendants_with::<Md3TextFieldNotchSegment>(&app, dressed);
    assert!(
        !notches.is_empty(),
        "outlined floating label spawns notch segments"
    );
    let label = find_marked::<Md3TextFieldLabelText>(&app, dressed).expect("label");
    let footer = find_marked::<Md3TextFieldFooterRow>(&app, dressed).expect("footer");
    assert_eq!(component::<Node>(&app, hover).display, Display::Flex);
    for notch in &notches {
        assert_eq!(component::<Node>(&app, *notch).display, Display::Flex);
    }

    with_field_state(&mut app, dressed, |state| {
        state.decoration_enabled = false;
    });
    settle(&mut app);
    let hidden_node = component::<Node>(&app, dressed_container);
    assert_eq!(hidden_node.border, UiRect::ZERO);
    assert_eq!(hidden_node.border_radius, BorderRadius::ZERO);
    assert_eq!(hidden_node.padding, UiRect::ZERO);
    assert_eq!(hidden_node.min_height, Val::Auto);
    assert_eq!(hidden_node.max_height, Val::Auto);
    assert_eq!(
        component::<BackgroundColor>(&app, dressed_container).0,
        Color::NONE
    );
    assert_eq!(
        component::<BorderColor>(&app, dressed),
        BorderColor::all(Color::NONE)
    );
    assert!(
        app.world()
            .entity(dressed_container)
            .get::<ThemeBackgroundColor>()
            .is_none()
    );
    assert!(
        app.world()
            .entity(dressed)
            .get::<ThemeBorderColor>()
            .is_none()
    );
    assert_eq!(component::<Node>(&app, hover).display, Display::None);
    for notch in &notches {
        assert_eq!(component::<Node>(&app, *notch).display, Display::None);
    }
    assert_eq!(component::<Node>(&app, label).display, Display::None);
    assert_eq!(component::<Node>(&app, footer).display, Display::None);

    with_field_state(&mut app, dressed, |state| {
        state.decoration_enabled = true;
    });
    settle(&mut app);
    let restored = component::<Node>(&app, dressed_container);
    assert_eq!(restored.padding, initial.padding);
    assert_eq!(restored.min_height, initial.min_height);
    assert_eq!(restored.max_height, initial.max_height);
    assert_eq!(restored.border_radius, initial.border_radius);
    assert_eq!(restored.border, initial.border);
    assert_eq!(
        component::<BackgroundColor>(&app, dressed_container).0,
        dressed_fill
    );
    assert!(
        app.world()
            .entity(dressed_container)
            .get::<ThemeBackgroundColor>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(dressed)
            .get::<ThemeBorderColor>()
            .is_some()
    );
    assert_eq!(component::<Node>(&app, hover).display, Display::Flex);
    for notch in &notches {
        assert_eq!(component::<Node>(&app, *notch).display, Display::Flex);
    }
    assert_eq!(component::<Node>(&app, label).display, Display::Flex);
    assert_eq!(component::<Node>(&app, footer).display, Display::Flex);
}

/// MAT-25-Rest: the anchored selection toolbar/context menu is on by
/// default; a Linux/Windows secondary click toggles it even with a
/// collapsed caret and never selects a word, while the explicit opt-out
/// removes the portal.
#[test]
fn secondary_click_defaults_toolbar_on_and_toggles_with_collapsed_caret() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .spawn(parent, theme)
    });
    let opted_out = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .selection_toolbar(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    insert_line_layout(&mut app, field, 11);

    let portal = find_marked::<Md3AnchoredSelectionToolbar>(&app, field)
        .expect("selection toolbar is spawned by default");
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "toolbar starts closed without selection or secondary tap"
    );
    assert!(
        find_marked::<Md3AnchoredSelectionToolbar>(&app, opted_out).is_none(),
        "selection_toolbar(false) removes the portal"
    );

    let secondary_press = |app: &mut App, position: Vec2| {
        app.world_mut().trigger(PointerPress {
            entity: field,
            pointer: pointer_of(PointerId::Mouse, position),
            button: PointerButton::Secondary,
            hit: hit_data(),
            count: 1,
        });
        settle(app);
    };

    secondary_press(&mut app, Vec2::new(65.0, 10.0));
    let state = field_state(&app, field);
    assert!(state.focused);
    assert_eq!(
        state.cursor, 6,
        "unfocused secondary tap places the position"
    );
    assert_eq!(state.selection, None);
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "toggleToolbar opens over the collapsed caret"
    );

    secondary_press(&mut app, Vec2::new(95.0, 10.0));
    let state = field_state(&app, field);
    assert_eq!(state.selection, None, "Linux/Windows does not selectWord");
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "a second secondary tap toggles the toolbar closed"
    );
}

/// MAT-25-Rest: tap-outside unfocus is gated by pointer kind/platform —
/// touch on a mobile profile keeps focus while the `TapOutside`/
/// `TapUpOutside` notifications still fire; mouse still unfocuses.
#[test]
fn tap_outside_unfocus_gates_mobile_touch_but_keeps_notifications() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .preferred_touch_profile = Some(true);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Query").spawn(parent, theme)
    });
    let outside = app.world_mut().spawn(Node::default()).id();
    settle(&mut app);
    let downs: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let ups: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&downs);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldTapOutside>| {
            sink.lock().expect("down log").push(event.entity);
        });
    let sink = Arc::clone(&ups);
    app.world_mut()
        .add_observer(move |event: On<Md3TextFieldTapUpOutside>| {
            sink.lock().expect("up log").push(event.entity);
        });
    focus(&mut app, field, FocusCause::Pressed);

    let touch = pointer_of(PointerId::Touch(1), Vec2::new(300.0, 300.0));
    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: touch.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    assert_eq!(*downs.lock().expect("down log"), vec![field]);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "touch on mobile keeps focus (editable_text.dart:6968-6975)"
    );
    app.world_mut().trigger(PointerRelease {
        entity: outside,
        pointer: touch,
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    settle(&mut app);
    assert_eq!(*ups.lock().expect("up log"), vec![field]);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "mobile touch release leaves focus intact"
    );

    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: pointer_at(Vec2::new(300.0, 300.0)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "mouse on mobile still unfocuses"
    );
}

/// The toolbar leaves the field and never covers the selected text. It is
/// above the text, or below it at the top of the screen, and painted over
/// the field.
#[test]
fn selection_toolbars_do_not_cover_the_text() {
    for (space, above) in [(200.0, true), (0.0, false)] {
        let mut app = native_app();
        let theme = app.world().resource::<Md3Theme>().clone();
        let field = {
            let mut commands = app.world_mut().commands();
            let mut field = Entity::PLACEHOLDER;
            commands
                .spawn(Node {
                    width: Val::Px(600.0),
                    height: Val::Px(600.0),
                    align_items: AlignItems::FlexStart,
                    padding: UiRect::top(Val::Px(space)),
                    ..Node::default()
                })
                .with_children(|root| {
                    field = Md3TextField::new("Name")
                        .value("hello world")
                        .spawn(root, &theme);
                });
            field
        };
        app.world_mut().flush();
        settle(&mut app);
        let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value");
        // The native editor selects shaped text only, and Bevy has a default
        // font only with a feature that this crate does not enable.
        let font = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
            .add(bevy::text::Font::from_bytes(
                include_bytes!("../../assets/fonts/Roboto-Regular.ttf").to_vec(),
            ));
        app.world_mut()
            .get_mut::<bevy::text::TextFont>(value)
            .expect("value font")
            .font = bevy::text::FontSource::Handle(font);
        settle(&mut app);
        focus(&mut app, value, FocusCause::Pressed);
        with_field_state(&mut app, field, |state| state.selection = Some((0, 5)));
        for _ in 0..4 {
            settle(&mut app);
        }
        let portal = find_marked::<Md3AnchoredSelectionToolbar>(&app, field).expect("toolbar");
        let world = app.world();
        assert!(
            world
                .get::<OverlayPortal>(portal)
                .is_some_and(|portal| portal.open)
        );
        let vertical = |entity: Entity| {
            let node = world.get::<ComputedNode>(entity).expect("laid out");
            let transform = world.get::<UiGlobalTransform>(entity).expect("laid out");
            let half = node.size().y * 0.5;
            (
                transform.translation.y - half,
                transform.translation.y + half,
            )
        };
        let (text, toolbar) = (vertical(value), vertical(portal));
        assert!(toolbar.1 - toolbar.0 > 40.0, "the toolbar has a size");
        let gap = if above {
            text.0 - toolbar.1
        } else {
            toolbar.0 - text.1
        };
        assert!(
            (gap - MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP).abs() < 1.5,
            "space {space}: toolbar {toolbar:?} next to the text {text:?}"
        );
        let stack = |entity: Entity| world.get::<ComputedStackIndex>(entity).map(|index| index.0);
        assert!(stack(portal) > stack(value), "space {space}: paint order");
    }
}
