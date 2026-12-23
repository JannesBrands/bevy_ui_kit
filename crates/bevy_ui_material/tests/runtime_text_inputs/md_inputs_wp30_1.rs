//! md-inputs WP-30-1 acceptance tests (`plans/md-inputs.md` §Wave30,
//! re-audit #12 MAT-32/MAT-24-Rest/MAT-34).
//!
//! MAT-32: the selection toolbar hides on blur and clears the secondary-tap
//! visibility override on blur and text/selection changes.
//!
//! MAT-24: prefix/suffix inherit `hintStyle` and counter inherits
//! `helperStyle`; prefix entity slots feed the caret metric; the bare
//! `decoration: null` path drops width constraints and the placeholder node
//! and documents its spawn-only child boundary.
//!
//! MAT-34: `Md3Theme.platform` (Flutter `ThemeData.platform`) drives the
//! secondary-tap and tap-outside platform split (including web/wasm
//! hosts where the compile-target fallback cannot see the browser OS).

use super::common::{
    component, field_state, hit_data, pointer_at, settle, spawn_ui, test_app, type_text,
};
use super::{find_marked, focus, with_field_state};

use bevy::app::App;
use bevy::asset::AssetId;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::text::{FontSize, GlyphAtlasInfo, PositionedGlyph, TextColor, TextFont, TextLayoutInfo};
use bevy::ui::{ComputedNode, Display, Val};
use bevy_ui_foundation::OverlayPortal;
use bevy_ui_foundation::numeric::usize_to_f32;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::text_inputs::{
    Md3AnchoredSelectionToolbar, Md3TextField, Md3TextFieldCaret, Md3TextFieldCounterText,
    Md3TextFieldFooterRow, Md3TextFieldLabelText, Md3TextFieldPlaceholderText,
    Md3TextFieldPrefixText, Md3TextFieldState, Md3TextFieldSuffixText, Md3TextFieldValueText,
};
use bevy_ui_material::foundations::input_decoration_theme::Md3InputDecorationThemeData;
use bevy_ui_material::foundations::text_theme::PartialTypeStyle;
use bevy_ui_material::foundations::typography::TypeScaleToken;
use bevy_ui_material::foundations::typography_aggregate::Md3TargetPlatform;

fn set_theme_input_data(app: &mut App, data: Md3InputDecorationThemeData) {
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme = Some(data);
}

/// Synthetic one-line layout on the value entity so pointer hits and the
/// caret fallback have deterministic glyph geometry.
fn insert_line_layout(app: &mut App, field: Entity, count: usize) {
    insert_scaled_line_layout(app, field, count, 1.0);
}

/// [`insert_line_layout`] in the physical pixels of a window with the
/// scale factor `scale`.
fn insert_scaled_line_layout(app: &mut App, field: Entity, count: usize, scale: f32) {
    let value = find_marked::<Md3TextFieldValueText>(app, field).expect("value text");
    let width = usize_to_f32(count) * 10.0;
    let layout = TextLayoutInfo {
        scale_factor: scale,
        glyphs: (0..count)
            .map(|index| PositionedGlyph {
                position: Vec2::new((usize_to_f32(index) + 0.5) * 10.0, 10.0) * scale,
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
        size: Vec2::new(width, 20.0) * scale,
        ..TextLayoutInfo::default()
    };
    let computed = ComputedNode {
        size: Vec2::new(width, 20.0) * scale,
        content_size: Vec2::new(width, 20.0) * scale,
        inverse_scale_factor: 1.0 / scale,
        ..ComputedNode::default()
    };
    app.world_mut().entity_mut(value).insert((
        layout,
        computed,
        bevy::ui::UiGlobalTransform::from_translation(Vec2::new(width, 20.0) * scale * 0.5),
    ));
}

fn pointer_with(id: PointerId, position: Vec2) -> bevy::picking::events::Pointer {
    bevy::picking::events::Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

fn secondary_press(app: &mut App, field: Entity, position: Vec2) {
    app.world_mut().trigger(PointerPress {
        entity: field,
        pointer: pointer_at(position),
        button: PointerButton::Secondary,
        hit: hit_data(),
        count: 1,
    });
    settle(app);
}

fn portal_open(app: &App, portal: Entity) -> bool {
    app.world()
        .entity(portal)
        .get::<OverlayPortal>()
        .expect("portal")
        .open
}

/// MAT-32: blur/tap-outside hides the toolbar and clears the secondary-tap
/// override; a later secondary click on the unfocused field opens fresh
/// instead of inheriting the stale override.
#[test]
fn selection_toolbar_hides_on_blur_and_clears_override() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .spawn(parent, theme)
    });
    let outside = app.world_mut().spawn(Node::default()).id();
    settle(&mut app);
    insert_line_layout(&mut app, field, 11);
    let portal =
        find_marked::<Md3AnchoredSelectionToolbar>(&app, field).expect("default toolbar portal");

    secondary_press(&mut app, field, Vec2::new(65.0, 10.0));
    let state = field_state(&app, field);
    assert!(state.focused);
    assert_eq!(state.selection_toolbar_override, Some(true));
    assert!(state.selection_toolbar_open());
    assert!(portal_open(&app, portal), "secondary tap opens the toolbar");

    // Tap outside unfocuses the desktop field; blur hides the toolbar and
    // drops the override (Flutter `_updateOrDisposeSelectionOverlayIfNeeded`,
    // `editable_text.dart:5002-5006`).
    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: pointer_at(Vec2::new(300.0, 300.0)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    settle(&mut app);
    let state = field_state(&app, field);
    assert!(!state.focused, "tap outside unfocuses");
    assert_eq!(
        state.selection_toolbar_override, None,
        "blur clears the secondary-tap override"
    );
    assert!(
        !state.selection_toolbar_open(),
        "unfocused field never reports an open toolbar"
    );
    assert!(!portal_open(&app, portal), "blur closes the portal");

    // A secondary click after blur must open: `was_open` reads the
    // selection-derived state, not a stale Some(true) override.
    secondary_press(&mut app, field, Vec2::new(65.0, 10.0));
    let state = field_state(&app, field);
    assert!(state.focused);
    assert_eq!(state.selection_toolbar_override, Some(true));
    assert!(state.selection_toolbar_open());
    assert!(
        portal_open(&app, portal),
        "secondary click after blur opens the toolbar"
    );
}

/// MAT-32: typing, programmatic writes, and selection motion clear the
/// explicit toolbar override so visibility returns to the selection-derived
/// rule.
#[test]
fn text_and_selection_changes_clear_selection_toolbar_override() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .select_all_on_focus(false)
            .spawn(parent, theme)
    });
    settle(&mut app);
    insert_line_layout(&mut app, field, 11);
    let portal = find_marked::<Md3AnchoredSelectionToolbar>(&app, field).expect("toolbar portal");

    focus(&mut app, field, FocusCause::Pressed);
    secondary_press(&mut app, field, Vec2::new(65.0, 10.0));
    assert_eq!(
        field_state(&app, field).selection_toolbar_override,
        Some(true)
    );
    assert!(portal_open(&app, portal));

    // Keyboard typing clears the override and collapses the selection, so
    // the toolbar closes.
    type_text(&mut app, "x");
    settle(&mut app);
    let state = field_state(&app, field);
    assert_eq!(
        state.selection_toolbar_override, None,
        "typing clears the toolbar override"
    );
    assert_eq!(state.selection, None);
    assert!(!state.selection_toolbar_open());
    assert!(!portal_open(&app, portal), "typing hides the toolbar");

    // Programmatic `set_value` clears the override as well.
    focus(&mut app, field, FocusCause::Pressed);
    secondary_press(&mut app, field, Vec2::new(25.0, 10.0));
    assert_eq!(
        field_state(&app, field).selection_toolbar_override,
        Some(true)
    );
    with_field_state(&mut app, field, |state| {
        let _ = state.set_value(field, "changed");
    });
    settle(&mut app);
    let state = field_state(&app, field);
    assert_eq!(state.selection_toolbar_override, None);
    assert!(!state.selection_toolbar_open());
    assert!(!portal_open(&app, portal));

    // A selection-derived open can be toggled closed with an override; a
    // keyboard selection move retires that override and the live selection
    // opens the toolbar again.
    with_field_state(&mut app, field, Md3TextFieldState::select_all);
    settle(&mut app);
    assert!(field_state(&app, field).selection.is_some());
    assert!(portal_open(&app, portal));
    secondary_press(&mut app, field, Vec2::new(35.0, 10.0));
    assert_eq!(
        field_state(&app, field).selection_toolbar_override,
        Some(false)
    );
    assert!(
        !portal_open(&app, portal),
        "secondary tap toggles it closed"
    );
    with_field_state(&mut app, field, Md3TextFieldState::extend_selection_left);
    settle(&mut app);
    let state = field_state(&app, field);
    assert_eq!(
        state.selection_toolbar_override, None,
        "selection motion clears the toolbar override"
    );
    assert!(state.selection_toolbar_open());
    assert!(portal_open(&app, portal));
}

/// MAT-24: style merge chains — prefix/suffix fall back to `hintStyle`,
/// counter inherits `helperStyle` (`input_decorator.dart:2420,2431,
/// 2559-2562`), and explicit slot styles still win.
#[test]
fn decoration_style_merge_chains_inherit_hint_and_helper() {
    let mut app = test_app();
    let hint_color = Color::srgb(0.31, 0.42, 0.53);
    let helper_color = Color::srgb(0.61, 0.72, 0.83);
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            hint_style: Some(
                PartialTypeStyle::new()
                    .with_color(hint_color)
                    .with_size_sp(20.0),
            ),
            helper_style: Some(
                PartialTypeStyle::new()
                    .with_color(helper_color)
                    .with_size_sp(14.0),
            ),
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
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, field).expect("prefix");
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, field).expect("suffix");
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("hint");
    let counter = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter");
    for (name, entity) in [
        ("prefix", prefix),
        ("suffix", suffix),
        ("hint", hint),
        ("counter", counter),
    ] {
        let expected = if name == "counter" {
            helper_color
        } else {
            hint_color
        };
        assert_eq!(
            component::<TextColor>(&app, entity).0,
            expected,
            "{name} inherits its merge-chain colour"
        );
        assert!(
            app.world()
                .entity(entity)
                .get::<bevy_ui_material::ThemeTextColor>()
                .is_none(),
            "{name} inherited style colour stays unbound"
        );
    }
    assert_eq!(
        component::<TextFont>(&app, prefix).font_size,
        FontSize::Px(20.0),
        "prefix inherits hintStyle size"
    );
    assert_eq!(
        component::<TextFont>(&app, suffix).font_size,
        FontSize::Px(20.0),
        "suffix inherits hintStyle size"
    );
    assert_eq!(
        component::<TextFont>(&app, counter).font_size,
        FontSize::Px(14.0),
        "counter inherits helperStyle size"
    );

    // Explicit prefix/suffix/counter styles win over the fallbacks.
    let explicit_prefix = Color::srgb(0.11, 0.22, 0.33);
    let explicit_suffix = Color::srgb(0.21, 0.32, 0.43);
    let explicit_counter = Color::srgb(0.41, 0.52, 0.63);
    set_theme_input_data(
        &mut app,
        Md3InputDecorationThemeData {
            hint_style: Some(PartialTypeStyle::new().with_color(hint_color)),
            helper_style: Some(PartialTypeStyle::new().with_color(helper_color)),
            prefix_style: Some(PartialTypeStyle::new().with_color(explicit_prefix)),
            suffix_style: Some(PartialTypeStyle::new().with_color(explicit_suffix)),
            counter_style: Some(PartialTypeStyle::new().with_color(explicit_counter)),
            ..Md3InputDecorationThemeData::default()
        },
    );
    let explicit = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("ab")
            .prefix("Dr.")
            .suffix("PhD")
            .max_chars(10)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, explicit).expect("prefix");
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, explicit).expect("suffix");
    let counter = find_marked::<Md3TextFieldCounterText>(&app, explicit).expect("counter");
    assert_eq!(component::<TextColor>(&app, prefix).0, explicit_prefix);
    assert_eq!(component::<TextColor>(&app, suffix).0, explicit_suffix);
    assert_eq!(component::<TextColor>(&app, counter).0, explicit_counter);
}

/// MAT-24: a pre-spawned prefix entity slot's measured width offsets the
/// caret metric (instead of the ignored string affix estimate).
#[test]
fn prefix_entity_slot_width_offsets_caret_metric() {
    let mut app = test_app();
    let prefix_slot = app.world_mut().spawn(Node::default()).id();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .prefix("ignored")
            .prefix_entity(prefix_slot)
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.world_mut().entity_mut(prefix_slot).insert((
        Node {
            display: Display::Flex,
            ..Node::default()
        },
        ComputedNode {
            size: Vec2::new(37.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
    ));
    insert_line_layout(&mut app, field, 5);
    focus(&mut app, field, FocusCause::Pressed);
    settle(&mut app);
    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    let node = component::<Node>(&app, caret);
    assert_eq!(
        node.left,
        Val::Px(87.0),
        "caret x = measured slot width (37) + value layout width (50)"
    );
}

/// MAT-24: the bare path drops width constraints and the placeholder node,
/// while a runtime enable restores only the shell reserves and never
/// creates the omitted decoration children (documented spawn-only contract).
#[test]
fn bare_path_omits_width_and_placeholder_and_documents_spawn_only_boundary() {
    let mut app = test_app();
    let bare = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .placeholder("Hint")
            .supporting_text("Help")
            .max_chars(10)
            .prefix("Dr.")
            .min_width(320.0)
            .max_width(480.0)
            .decoration_enabled(false)
            .spawn(parent, theme)
    });
    let dressed = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .placeholder("Hint")
            .min_width(320.0)
            .max_width(480.0)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let bare_node = component::<Node>(&app, bare);
    assert_eq!(
        bare_node.min_width,
        Val::Auto,
        "bare path drops the decoration min width"
    );
    assert_eq!(bare_node.max_width, Val::Auto);
    assert_eq!(
        find_marked::<Md3TextFieldPlaceholderText>(&app, bare),
        None,
        "bare path spawns no placeholder node"
    );
    assert_eq!(find_marked::<Md3TextFieldLabelText>(&app, bare), None);
    assert_eq!(find_marked::<Md3TextFieldFooterRow>(&app, bare), None);

    let dressed_node = component::<Node>(&app, dressed);
    assert_eq!(dressed_node.min_width, Val::Px(320.0));
    assert_eq!(dressed_node.max_width, Val::Px(480.0));

    with_field_state(&mut app, bare, |state| {
        state.decoration_enabled = true;
    });
    settle(&mut app);
    let restored = component::<Node>(&app, bare);
    assert_eq!(
        restored.min_width,
        Val::Px(320.0),
        "runtime enable restores the shell width reserves"
    );
    assert_eq!(restored.max_width, Val::Px(480.0));
    assert_eq!(
        find_marked::<Md3TextFieldLabelText>(&app, bare),
        None,
        "runtime enable on a bare-spawned field creates no label child"
    );
    assert_eq!(
        find_marked::<Md3TextFieldPlaceholderText>(&app, bare),
        None,
        "runtime enable on a bare-spawned field creates no placeholder"
    );
    assert_eq!(find_marked::<Md3TextFieldFooterRow>(&app, bare), None);
}

/// MAT-34: `Md3Theme.platform` overrides the compile-target platform for
/// the secondary-tap split (macOS/iOS selectWord + toolbar) and the
/// tap-outside gate (mobile keeps touch focus), and drives the platform
/// typography default.
#[test]
fn theme_platform_override_drives_input_platform_splits() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().platform = Some(Md3TargetPlatform::MacOs);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .spawn(parent, theme)
    });
    let outside = app.world_mut().spawn(Node::default()).id();
    settle(&mut app);
    insert_line_layout(&mut app, field, 11);

    secondary_press(&mut app, field, Vec2::new(65.0, 10.0));
    let state = field_state(&app, field);
    assert!(state.focused);
    assert!(
        state.selection.is_some(),
        "macOS override selects the word on secondary tap"
    );
    assert_eq!(state.selection_toolbar_override, Some(true));
    assert!(state.selection_toolbar_open());

    // Android override + touch pointer keeps focus on tap outside; mouse
    // still unfocuses (mobile pointer-art gate, now driven by the theme).
    app.world_mut().resource_mut::<Md3Theme>().platform = Some(Md3TargetPlatform::Android);
    let focused_before = app.world().resource::<InputFocus>().get();
    assert!(focused_before.is_some());
    app.world_mut().trigger(PointerPress {
        entity: outside,
        pointer: pointer_with(PointerId::Touch(1), Vec2::new(300.0, 300.0)),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    settle(&mut app);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        focused_before,
        "Android override keeps focus for outside touch"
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
        "mouse still unfocuses on the Android override"
    );

    let windows = Md3Theme::default().with_platform(Md3TargetPlatform::Windows);
    let body = windows
        .effective_text_theme()
        .and_then(|theme| theme.slot(TypeScaleToken::BodyMedium).cloned())
        .and_then(|patch| patch.font_family);
    assert_eq!(
        body.as_deref(),
        Some("Segoe UI"),
        "ThemeData.platform also drives the default typography family"
    );
    assert_eq!(
        Md3Theme::default().effective_target_platform(),
        Md3TargetPlatform::current(),
        "unset platform falls back to the compile target"
    );
}

/// Pointer positions are logical window pixels, the text layout is
/// physical (issue #134).
#[test]
fn press_hits_the_pointed_character_on_hidpi() {
    for scale in [1.25, 2.0] {
        let mut app = test_app();
        let field = spawn_ui(&mut app, |parent, theme| {
            Md3TextField::new("Name")
                .value("hello world")
                .spawn(parent, theme)
        });
        settle(&mut app);
        insert_scaled_line_layout(&mut app, field, 11, scale);

        app.world_mut().trigger(PointerPress {
            entity: field,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            hit: hit_data(),
            count: 1,
        });
        app.world_mut().flush();
        assert_eq!(field_state(&app, field).cursor, 6, "scale factor {scale}");
    }
}
