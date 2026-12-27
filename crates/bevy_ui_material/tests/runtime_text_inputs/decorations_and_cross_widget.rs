use super::common::{
    children_of, color_close, component, field_state, find_text, press_logical_key, settle,
    spawn_ui, test_app, text_content, text_field_container, tick, type_text,
};

use super::{
    EPSILON, click_pointer, descendants, find_marked, focus, observe_text_changed, with_field_state,
};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusCause;
use std::time::Duration;

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Node;

use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, UiRect, Val};

use bevy_ui_material::components::containment::lists::{
    Md3List, Md3ListItemIndex, Md3ListItemTextColorTransition,
};
use bevy_ui_material::components::containment::stepper::{
    Md3Step, Md3StepContent, Md3Stepper, Md3StepperState, Md3StepperTransition,
};
use bevy_ui_material::components::containment::table::{
    Md3DataTable, Md3DataTableSortArrow, Md3DataTableSortArrowTransition, Md3DataTableState,
};
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchState, Md3SearchTapped,
    Md3TextField, Md3TextFieldCaret, Md3TextFieldHoverLayer, Md3TextFieldMotion,
    Md3TextFieldPlaceholderText, Md3TextFieldTapped, Md3TextFieldValueText, Md3TextFieldVariant,
    digits_only,
};

use bevy_ui_material::core::events::Activate;

use bevy_ui_material::foundations::theme::ThemeColorAlpha;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeBorderColor};

/// Hovering a filled field blends the 4 % tint in over 15 ms and darkens the
/// unfocused indicator to `onSurface`; a hovered error field uses
/// `onErrorContainer`, and outlined fields only change their outline.
///
/// Sources: `_getHoverColor` (`input_decorator.dart:2137-2142`),
/// `ThemeData.hoverColor` (`theme_data.dart:468`), `_kHoverDuration = 15 ms`
/// (`input_decorator.dart:205`), and the hovered `activeIndicatorBorder` /
/// `outlineBorder` (`input_decorator.dart:5966-6000`).
#[test]
fn hover_tints_filled_field_and_darkens_the_indicator() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Hover").spawn(parent, theme)
    });
    let outlined = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Hover")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    let errored = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Hover")
            .error_text("Required")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let layer = find_marked::<Md3TextFieldHoverLayer>(&app, filled).expect("hover layer");
    assert!(
        find_marked::<Md3TextFieldHoverLayer>(&app, outlined).is_none(),
        "only filled fields blend the hover tint"
    );
    assert!(component::<BackgroundColor>(&app, layer).0.alpha() < EPSILON);
    assert_eq!(
        component::<ThemeBorderColor>(&app, filled).0,
        SemanticToken::OnSurfaceVariant
    );

    // The backend mirrors `PickingInteraction` into `Md3InteractionState`.
    app.world_mut()
        .entity_mut(filled)
        .insert(PickingInteraction::Hovered);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(10));
    let progress = component::<Md3TextFieldMotion>(&app, filled).hover_progress();
    assert!(
        (progress - 2.0 / 3.0).abs() < 0.05,
        "the 15 ms tint is two thirds done after 10 ms, got {progress}"
    );
    // Flutter paints the tint with `Color.alphaBlend` in sRGB space
    // (`input_decorator.dart:137`); Bevy blends the layer in linear
    // space, where a plain 4 % alpha would barely darken the light
    // fill. The layer alpha is re-solved so the painted result (the
    // layer blended over the container fill in linear space, read
    // back in sRGB) lands on the sRGB blend within an 8-bit step.
    fn painted_hover_matches(
        app: &App,
        layer: Entity,
        container: Entity,
        hover: Color,
        progress: f32,
    ) -> bool {
        let layer = component::<BackgroundColor>(app, layer).0;
        let fill = component::<BackgroundColor>(app, container).0;
        let (layer_lin, fill_lin) = (layer.to_linear(), fill.to_linear());
        let alpha = layer.alpha();
        let painted = bevy::color::Srgba::from(bevy::color::LinearRgba::new(
            alpha.mul_add(layer_lin.red, (1.0 - alpha) * fill_lin.red),
            alpha.mul_add(layer_lin.green, (1.0 - alpha) * fill_lin.green),
            alpha.mul_add(layer_lin.blue, (1.0 - alpha) * fill_lin.blue),
            1.0,
        ));
        let (hover_srgb, fill_srgb) = (hover.to_srgba(), fill.to_srgba());
        let expected =
            |hover_c: f32, fill_c: f32| (0.04 * progress).mul_add(hover_c - fill_c, fill_c);
        (painted.red - expected(hover_srgb.red, fill_srgb.red)).abs() < 0.005
            && (painted.green - expected(hover_srgb.green, fill_srgb.green)).abs() < 0.005
            && (painted.blue - expected(hover_srgb.blue, fill_srgb.blue)).abs() < 0.005
    }
    assert!(
        painted_hover_matches(
            &app,
            layer,
            text_field_container(&app, filled),
            scheme.on_surface,
            progress,
        ),
        "the painted hover tint matches Flutter's sRGB alphaBlend mid-fade"
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, filled).0,
        SemanticToken::OnSurface
    );
    tick(&mut app, Duration::from_millis(10));
    assert!(
        painted_hover_matches(
            &app,
            layer,
            text_field_container(&app, filled),
            scheme.on_surface,
            1.0,
        ),
        "the settled tint paints Flutter's 4 % sRGB blend, not a linear 4 %"
    );
    assert_eq!(
        component::<BorderColor>(&app, filled),
        BorderColor::all(scheme.on_surface)
    );

    // Leaving the field fades the tint out and restores the indicator.
    app.world_mut()
        .entity_mut(filled)
        .insert(PickingInteraction::None);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(20));
    assert!(component::<Md3TextFieldMotion>(&app, filled).hover_progress() < EPSILON);
    assert_eq!(
        component::<ThemeBorderColor>(&app, filled).0,
        SemanticToken::OnSurfaceVariant
    );

    // Hovered outlined and error fields keep the same 1 dp border but change
    // their colour.
    app.world_mut()
        .entity_mut(outlined)
        .insert(PickingInteraction::Hovered);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, outlined)).border,
        UiRect::new(Val::Px(1.0), Val::Px(1.0), Val::Px(1.0), Val::Px(1.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, outlined).0,
        SemanticToken::OnSurface
    );

    app.world_mut()
        .entity_mut(errored)
        .insert(PickingInteraction::Hovered);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component::<ThemeBorderColor>(&app, errored).0,
        SemanticToken::OnErrorContainer
    );
}

/// The hint is painted by its own text node, so the native editor mirror can
/// hold the real value without Bevy's `TextInputPlugin` erasing the hint.
#[test]
fn placeholder_lives_on_a_separate_text_node() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .placeholder("Ada Lovelace")
            .spawn(parent, theme)
    });
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search components")
            .spawn(parent, theme)
    });
    tick(&mut app, Duration::ZERO);

    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("field value");
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("field hint");
    assert_ne!(value, hint);
    assert_eq!(text_content(&app, value).expect("text content"), "");
    assert_eq!(
        text_content(&app, hint).expect("text content"),
        "Ada Lovelace"
    );

    let query = find_marked::<Md3SearchQueryText>(&app, search).expect("search query");
    let query_hint = find_marked::<Md3SearchPlaceholderText>(&app, search).expect("search hint");
    assert_ne!(query, query_hint);
    assert_eq!(text_content(&app, query).expect("text content"), "");
    assert_eq!(
        text_content(&app, query_hint).expect("text content"),
        "Search components"
    );

    // A value blanks the hint node without touching the editor mirror.
    with_field_state(&mut app, field, |state| {
        state.value = "Ada".to_owned();
        state.cursor = 3;
    });
    tick(&mut app, Duration::ZERO);
    assert_eq!(text_content(&app, value).expect("text content"), "Ada");
    assert_eq!(text_content(&app, hint).expect("text content"), "");

    {
        let mut entity = app.world_mut().entity_mut(search);
        let mut state = entity.get_mut::<Md3SearchState>().expect("search state");
        let _ = state.set_query(search, "car");
    }
    tick(&mut app, Duration::ZERO);
    assert_eq!(text_content(&app, query).expect("text content"), "car");
    assert_eq!(text_content(&app, query_hint).expect("text content"), "");
}

// ---------------------------------------------------------------------------
// Reconciliation T023: caret decoration
// ---------------------------------------------------------------------------

#[test]
fn caret_geometry_and_color_overrides_apply() {
    let mut app = test_app();
    let caret_color = Color::srgb(0.4, 0.5, 0.6);
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .cursor_width(4.0)
            .cursor_radius(2.0)
            .cursor_color(caret_color)
            .spawn(parent, theme)
    });
    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");
    let node = component::<Node>(&app, caret);
    assert_eq!(node.width, Val::Px(4.0), "cursorWidth override");
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(2.0)),
        "cursorRadius override"
    );
    assert!(
        color_close(component::<BackgroundColor>(&app, caret).0, caret_color),
        "cursorColor override"
    );
    assert!(
        app.world()
            .entity(caret)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "an explicit caret colour detaches the theme binding"
    );
}

#[test]
fn input_formatters_transform_user_edits() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Digits")
            .input_formatter(digits_only)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);

    type_text(&mut app, "a1b2");
    assert_eq!(field_state(&app, field).value, "12");
    assert_eq!(field_state(&app, field).cursor, 2);

    // Deletion runs the same pipeline and re-clamps the cursor.
    press_logical_key(&mut app, KeyCode::Backspace, Key::Backspace);
    assert_eq!(field_state(&app, field).value, "1");

    // A denied character leaves the value unchanged and emits no change.
    let changed = observe_text_changed(&mut app, field);
    type_text(&mut app, "x");
    assert_eq!(field_state(&app, field).value, "1");
    assert!(changed.lock().expect("text log").is_empty());

    // Programmatic writes bypass formatters, matching a controller write.
    with_field_state(&mut app, field, |state| {
        state.value = String::from("a9");
        state.cursor = 2;
    });
    assert_eq!(field_state(&app, field).value, "a9");
}

#[test]
fn field_and_search_taps_emit_entity_events() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });

    let field_taps = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&field_taps);
    app.world_mut()
        .entity_mut(field)
        .observe(move |_: On<Md3TextFieldTapped>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    let search_taps = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&search_taps);
    app.world_mut()
        .entity_mut(search)
        .observe(move |_: On<Md3SearchTapped>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    click_pointer(&mut app, field);
    assert_eq!(field_taps.load(Ordering::SeqCst), 1, "TextField.onTap");
    assert_eq!(search_taps.load(Ordering::SeqCst), 0);

    click_pointer(&mut app, search);
    assert_eq!(field_taps.load(Ordering::SeqCst), 1);
    assert_eq!(search_taps.load(Ordering::SeqCst), 1, "SearchBar.onTap");
}

// ---------------------------------------------------------------------------
// T073/T074 motion-semantics tests. The stepper/table/list cases exercise
// containment transitions from this suite.
// ---------------------------------------------------------------------------

/// A step change cross-fades the bodies over 200 ms: the outgoing body
/// fades on `Interval(0.0, 0.6)`, the incoming on `Interval(0.4, 1.0)`,
/// then the outgoing body collapses back to zero height (both bodies stay
/// mounted, like Flutter's cross-fade panels, `stepper.dart:791-841`).
///
/// Sources: `_CrossFade` curves and `kThemeAnimationDuration` controls
/// (`stepper.dart:526, 580, 823, 962`).
#[test]
fn stepper_step_change_cross_fades_bodies() {
    let mut app = test_app();
    let stepper = spawn_ui(&mut app, |parent, theme| {
        Md3Stepper::new()
            .step(Md3Step::new("One").content("First body").active(true))
            .step(Md3Step::new("Two").content("Second body"))
            .spawn(parent, theme)
    });
    settle(&mut app);

    fn body_of(app: &App, root: Entity, step: usize) -> Option<Entity> {
        descendants(app, root).into_iter().find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3StepContent>()
                .is_some_and(|content| content.0 == step)
        })
    }

    let exiting = body_of(&app, stepper, 0).expect("first body");
    // The incoming body is already mounted, collapsed to zero height.
    let entering_mounted = body_of(&app, stepper, 1).expect("second body mounted");
    assert_eq!(
        component::<Node>(&app, entering_mounted).height,
        Val::Px(0.0),
        "inactive body collapsed"
    );
    assert_eq!(
        component::<Node>(&app, entering_mounted).padding,
        UiRect::ZERO
    );

    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3StepperState>(stepper)
            .expect("stepper state");
        state.current_step = 1;
    }
    // 50 ms into the 200 ms cross-fade: progress 0.25, the incoming body is
    // still transparent and the outgoing one is part-way out.
    tick(&mut app, Duration::from_millis(50));
    tick(&mut app, Duration::ZERO);
    let transition = component::<Md3StepperTransition>(&app, stepper);
    assert!(transition.is_transitioning());
    assert!((transition.progress() - 0.25).abs() < EPSILON);
    assert!(
        transition.incoming_opacity().abs() < EPSILON,
        "incoming interval has not started at progress 0.25"
    );
    let outgoing = transition.outgoing_opacity();
    assert!(
        (0.15..0.45).contains(&outgoing),
        "outgoing interval part-way faded at progress 0.25, got {outgoing}"
    );
    let entering = body_of(&app, stepper, 1).expect("entering body un-collapsed");
    assert!(
        (component::<ThemeColorAlpha>(&app, exiting).0 - outgoing).abs() < 0.02,
        "exiting body alpha follows the outgoing interval"
    );
    assert!(
        component::<ThemeColorAlpha>(&app, entering).0.abs() < 0.01,
        "entering body alpha follows the incoming interval"
    );

    // 150 ms in (progress 0.75): the incoming interval is nearly complete.
    tick(&mut app, Duration::from_millis(100));
    let transition = component::<Md3StepperTransition>(&app, stepper);
    assert!((transition.progress() - 0.75).abs() < EPSILON);
    assert!(transition.outgoing_opacity().abs() < EPSILON);
    assert!(
        transition.incoming_opacity() > 0.8,
        "incoming interval nearly in at progress 0.75, got {}",
        transition.incoming_opacity()
    );

    // 200 ms: the transition settles on the new step and the old body
    // collapses back to zero height in place.
    tick(&mut app, Duration::from_millis(50));
    let transition = component::<Md3StepperTransition>(&app, stepper);
    assert!(!transition.is_transitioning());
    assert_eq!(transition.displayed_step(), 1);
    let exited = body_of(&app, stepper, 0).expect("exiting body stays mounted");
    assert_eq!(
        component::<Node>(&app, exited).height,
        Val::Px(0.0),
        "exiting body collapsed"
    );
    assert_eq!(component::<Node>(&app, exited).padding, UiRect::ZERO);
    let settled = body_of(&app, stepper, 1).expect("settled body");
    assert!(
        (component::<ThemeColorAlpha>(&app, settled).0 - 1.0).abs() < EPSILON,
        "settled body fully opaque"
    );
}

/// Flipping the sort direction rotates the same arrow by π over 150 ms on
/// `Curves.easeIn` (`π * easeIn(0.5) ≈ 0.99 rad` at the 75 ms midpoint)
/// without changing its opacity.
///
/// Sources: `_SortArrow` rotation and 150 ms fade (`data_table.dart:834,
/// 1353-1356`; `Curves.easeIn` is `Cubic(0.42, 0.0, 1.0, 1.0)`,
/// `curves.dart:1527`).
#[test]
fn data_table_sort_arrow_rotates_halfway_at_75ms() {
    let mut app = test_app();
    let table = spawn_ui(&mut app, |parent, theme| {
        Md3DataTable::new()
            .column("Dessert")
            .numeric_column("Calories")
            .row(["Frozen yoghurt", "159"])
            .sort(1, true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    // Every heading pre-spawns an arrow now; column 1 is the sorted one.
    let arrow = descendants(&app, table)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3DataTableSortArrow>()
                .is_some_and(|arrow| arrow.column == 1)
        })
        .expect("sorted column sort arrow");
    let transition = component::<Md3DataTableSortArrowTransition>(&app, arrow);
    assert!(
        transition.angle_radians().abs() < EPSILON,
        "ascending starts at 0"
    );
    assert!((transition.opacity() - 1.0).abs() < EPSILON);

    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DataTableState>(table)
            .expect("table state");
        state.sort_ascending = false;
    }
    tick(&mut app, Duration::from_millis(75));
    let transition = component::<Md3DataTableSortArrowTransition>(&app, arrow);
    assert!((transition.progress() - 0.5).abs() < EPSILON);
    assert!(
        (transition.angle_radians() - 0.9907).abs() < 0.01,
        "easeIn rotation at 75 ms is π * easeIn(0.5) ≈ 0.99 rad, got {}",
        transition.angle_radians()
    );
    assert!(
        (transition.opacity() - 1.0).abs() < EPSILON,
        "opacity stays full at the rotation midpoint, got {}",
        transition.opacity()
    );

    tick(&mut app, Duration::from_millis(75));
    let transition = component::<Md3DataTableSortArrowTransition>(&app, arrow);
    assert!(
        (transition.angle_radians() - std::f32::consts::PI).abs() < EPSILON,
        "descending settles at π"
    );
    assert!((transition.opacity() - 1.0).abs() < EPSILON);
}

/// Selecting a list item cross-fades its text colours over 200 ms: at
/// 100 ms the headline sits between the two endpoint colours, then settles
/// at `primary` with the transition component removed.
///
/// Sources: `AnimatedDefaultTextStyle` on selection (`list_tile.dart:916`).
#[test]
fn list_selection_text_color_lerps_over_200ms() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let list = spawn_ui(&mut app, |parent, theme| {
        Md3List::new()
            .items(3)
            .selected_index(0)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let items: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|child| {
            app.world()
                .entity(*child)
                .get::<Md3ListItemIndex>()
                .is_some()
        })
        .collect();
    assert_eq!(items.len(), 3);
    let headline = find_text(&app, items[1], "Item 1").expect("second headline");
    assert!(color_close(
        component::<TextColor>(&app, headline).0,
        scheme.on_surface
    ));

    app.world_mut().trigger(Activate { entity: items[1] });
    app.world_mut().flush();
    tick(&mut app, Duration::from_millis(100));

    let transition = component::<Md3ListItemTextColorTransition>(&app, headline);
    assert!(
        (transition.progress() - 0.5).abs() < EPSILON,
        "colour lerp halfway at 100 ms, got {}",
        transition.progress()
    );
    let mid = component::<TextColor>(&app, headline).0;
    assert!(
        !color_close(mid, scheme.on_surface),
        "mid-lerp colour has left the resting colour"
    );
    assert!(
        !color_close(mid, scheme.primary),
        "mid-lerp colour has not reached the selected colour"
    );

    tick(&mut app, Duration::from_millis(100));
    assert!(
        app.world()
            .entity(headline)
            .get::<Md3ListItemTextColorTransition>()
            .is_none(),
        "the transition component is removed at the target colour"
    );
    assert!(color_close(
        component::<TextColor>(&app, headline).0,
        scheme.primary
    ));
}
