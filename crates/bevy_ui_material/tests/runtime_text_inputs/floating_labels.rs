use super::common::{
    color_close, component, settle, spawn_ui, test_app, text_content, text_field_container, tick,
    type_text,
};
use super::helpers::{install_bundled_font, notch_segments, rect_of};

use super::{EPSILON, blur, click_pointer, find_marked, focus, with_field_state};

use bevy::app::App;
use bevy::color::{Alpha, Color};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::input_focus::FocusCause;

use bevy::math::Rect;
use bevy::prelude::Node;

use bevy::text::{FontSize, TextColor, TextFont};

use bevy::ui::{BorderColor, PositionType, UiRect, UiTransform, Val};

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldCounterText, Md3TextFieldLabelText, Md3TextFieldMotion,
    Md3TextFieldNotchSegment, Md3TextFieldPlaceholderText, Md3TextFieldValueText,
};

use bevy_ui_material::{Md3Theme, SemanticToken, ThemeTextColor};

/// Returns the pixel font size of a text entity.
fn font_px(app: &App, entity: Entity) -> f32 {
    match component::<TextFont>(app, entity).font_size {
        FontSize::Px(px) => px,
        other => panic!("expected a pixel font size, got {other:?}"),
    }
}

/// Returns the vertical translation of a UI node in logical pixels.
fn translate_y(app: &App, entity: Entity) -> f32 {
    let transform = component::<UiTransform>(app, entity);
    match transform.translation.y {
        Val::Px(px) => px,
        other => panic!("expected a pixel translation, got {other:?}"),
    }
}

/// Focus animates the label over Flutter's 167 ms `fastOutSlowIn` transition
/// (flipped curve in reverse); the character counter has no pulse in Flutter
/// and keeps its resting colour while typing. Reduced Motion resolves the
/// transition immediately.
///
/// Sources: Flutter's `InputDecorator` animates the floating label over
/// `_kTransitionDuration = 167 ms` (`input_decorator.dart:40, 2021`) through
/// `Curves.fastOutSlowIn` with a flipped reverse curve; at 83 ms the eased
/// travel is already `fastOutSlowIn(0.5) ≈ 0.775`, not the `Standard` curve
/// midpoint. The runtime brief requires the end state without a frame delay
/// under Reduced Motion.
#[test]
fn label_and_counter_transitions_respect_duration_and_reduced_motion() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion")
            .placeholder("Value")
            .max_chars(3)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let counter = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter");
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    assert_eq!(
        component::<Md3TextFieldMotion>(&app, field).focus_progress(),
        0.0
    );

    // Click focus with frozen time: the border starts its 167 ms transition
    // at the unfocused 1 dp `onSurfaceVariant` side (Flutter's
    // `_BorderContainer` lerp, `input_decorator.dart:222-251`), and the
    // label colour starts at the resting colour.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0))
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.on_surface_variant)
    );
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));
    let progress = component::<Md3TextFieldMotion>(&app, field).focus_progress();
    assert!((progress - 0.0).abs() < EPSILON);

    // Half of the 167 ms controller travel (83 ms): the linear controller is
    // at ~0.497 while the eased `fastOutSlowIn` value is already ~0.775 of
    // the way to `primary` — an intermediate colour, not either endpoint.
    tick(&mut app, Duration::from_millis(83));
    let mid = component::<TextColor>(&app, label).0;
    assert!(
        !color_close(mid, scheme.on_surface_variant),
        "the label leaves its resting colour"
    );
    assert!(
        !color_close(mid, scheme.primary),
        "the label is not final halfway through"
    );
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(
        (motion.focus_progress() - 83.0 / 167.0).abs() < 0.002,
        "linear controller at half travel, got {}",
        motion.focus_progress()
    );
    assert!(
        (motion.eased_focus_progress() - 0.775).abs() < 0.01,
        "fastOutSlowIn(0.5) ≈ 0.775 of the colour travel, got {}",
        motion.eased_focus_progress()
    );
    // The border side lerps on the same eased progress: width
    // `1.0 + fastOutSlowIn(0.5) ≈ 1.775`, colour strictly between the
    // unfocused `onSurfaceVariant` and focused `primary` endpoints.
    let mid_border = component::<Node>(&app, text_field_container(&app, field))
        .border
        .bottom;
    let Val::Px(mid_width) = mid_border else {
        panic!("expected a px border width, got {mid_border:?}");
    };
    assert!(
        (mid_width - 1.775).abs() < 0.02,
        "border width halfway through the transition, got {mid_width}"
    );
    let mid_border_color = component::<BorderColor>(&app, field).bottom;
    assert!(
        !color_close(mid_border_color, scheme.on_surface_variant)
            && !color_close(mid_border_color, scheme.primary),
        "border colour is intermediate halfway through, got {mid_border_color:?}"
    );

    // The full 167 ms reaches `primary` for the label and the 2 dp border.
    tick(&mut app, Duration::from_millis(84));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0))
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.primary)
    );
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.primary
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Primary
    );
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 1.0).abs() < EPSILON);

    // The counter has no pulse in Flutter: typing changes its text but the
    // colour stays at the resting `onSurfaceVariant` at every instant.
    type_text(&mut app, "a");
    assert_eq!(text_content(&app, counter).expect("text content"), "1/3");
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    tick(&mut app, Duration::from_millis(75));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    tick(&mut app, Duration::from_millis(75));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));

    // Reduced Motion resolves both transitions in the end state immediately.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    blur(&mut app);
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 0.0).abs() < EPSILON);
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));

    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 1.0).abs() < EPSILON);
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.primary
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Primary
    );

    type_text(&mut app, "b");
    assert_eq!(text_content(&app, counter).expect("text content"), "2/3");
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
}

/// The floating label scales `1.0 → 0.75` and travels from its inline position
/// to the floated one over the Material duration, while the hint fades in over
/// 20 ms. A filled field keeps the label floated after blurring.
///
/// Sources: `_RenderDecoration` label transform
/// (`input_decorator.dart:1595-1625`), `_kFinalLabelScale = 0.75`
/// (`input_decorator.dart:42`), `_kTransitionDuration = 167 ms` (`:40`), and
/// `_kHintFadeTransitionDuration = 20 ms` (`:63`).
#[test]
fn floating_label_scales_and_travels_and_hides_the_inline_hint() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion")
            .placeholder("Value")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value");
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("hint");
    assert_eq!(
        text_content(&app, value).expect("text content"),
        "",
        "the editor only holds the value"
    );
    assert_eq!(text_content(&app, hint).expect("text content"), "Value");
    assert!((font_px(&app, label) - 16.0).abs() < EPSILON);
    assert!((translate_y(&app, label) - 12.0).abs() < EPSILON);
    assert!(
        component::<TextColor>(&app, hint).0.alpha() < EPSILON,
        "the inline label suppresses the hint"
    );
    assert_eq!(
        component::<Md3TextFieldMotion>(&app, field).label_float(),
        0.0
    );

    // Half of the 167 ms controller travel (83 ms): the linear controller is
    // at ~0.497, but the eased `fastOutSlowIn(0.5) ≈ 0.775` drives the scale
    // and travel — the font is already ~12.9 sp and only ~2.7 dp of the
    // 12 dp inline travel offset remains.
    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 83.0 / 167.0).abs() < 0.002);
    assert!(
        (motion.label_progress() - 0.775).abs() < 0.01,
        "eased label travel at half the controller, got {}",
        motion.label_progress()
    );
    assert!(
        (font_px(&app, label) - 12.9).abs() < 0.2,
        "label font follows the eased scale, got {}",
        font_px(&app, label)
    );
    assert!(
        (translate_y(&app, label) - 2.7).abs() < 0.1,
        "label offset follows the eased travel, got {}",
        translate_y(&app, label)
    );
    assert!(
        (component::<TextColor>(&app, hint).0.alpha() - 1.0).abs() < EPSILON,
        "the independent 20 ms hint fade already finished halfway through the label motion"
    );

    // The end state floats the label at 12 sp with no offset.
    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 1.0).abs() < EPSILON);
    assert!((font_px(&app, label) - 12.0).abs() < EPSILON);
    assert!(translate_y(&app, label).abs() < EPSILON);

    // A non-empty value keeps the label floated after blurring.
    with_field_state(&mut app, field, |state| {
        state.value = "Ada".to_owned();
        state.cursor = 3;
    });
    tick(&mut app, Duration::from_millis(75));
    blur(&mut app);
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 1.0).abs() < EPSILON);
    assert!((font_px(&app, label) - 12.0).abs() < EPSILON);

    // Reduced Motion resolves the return to the inline position at once.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    with_field_state(&mut app, field, |state| {
        let _ = state.clear(Entity::PLACEHOLDER);
    });
    tick(&mut app, Duration::ZERO);
    assert!(
        component::<Md3TextFieldMotion>(&app, field)
            .label_float()
            .abs()
            < EPSILON
    );
    assert!((font_px(&app, label) - 16.0).abs() < EPSILON);
    assert!((translate_y(&app, label) - 12.0).abs() < EPSILON);
}

/// Returns the pixel x translation of a UI node.
fn translate_x(app: &App, entity: Entity) -> f32 {
    let transform = component::<UiTransform>(app, entity);
    match transform.translation.x {
        Val::Px(px) => px,
        other => panic!("expected a pixel translation, got {other:?}"),
    }
}

/// The label reverse transition uses the flipped `fastOutSlowIn` curve:
/// halfway back (controller ≈ 0.5 travelling down) the eased travel is
/// `1 - fastOutSlowIn(0.5) ≈ 0.225`, not the forward midpoint 0.775.
///
/// Sources: `CurvedAnimation(reverseCurve: FlippedCurve(Curves.fastOutSlowIn))`
/// (`input_decorator.dart:222`).
#[test]
fn label_reverse_transition_uses_flipped_curve() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion").spawn(parent, theme)
    });
    settle(&mut app);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");

    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(83));
    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_progress() - 1.0).abs() < EPSILON);

    blur(&mut app);
    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(
        (motion.label_float() - (1.0 - 83.0 / 167.0)).abs() < 0.002,
        "linear controller halfway back, got {}",
        motion.label_float()
    );
    assert!(
        (motion.label_progress() - 0.225).abs() < 0.02,
        "flipped-curve eased travel halfway back, got {}",
        motion.label_progress()
    );
    assert!(
        (font_px(&app, label) - 15.1).abs() < 0.3,
        "label scale follows the flipped curve, got {}",
        font_px(&app, label)
    );
}

/// A newly appearing error message shakes the floating label horizontally
/// over 167 ms and settles back to zero offset.
///
/// Sources: `_shakingLabelController` (167 ms) feeding a matrix transition
/// on the floating label (`input_decorator.dart:2029, 2380`).
#[test]
fn error_text_shakes_the_floating_label_for_167ms() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("ada").spawn(parent, theme)
    });
    settle(&mut app);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    // The filled label transform carries Flutter's 4 dp `inputGap`
    // past the container padding at rest (`input_decorator.dart:49,
    // 1513-1519`); the shake offsets from that base.
    assert!(
        (translate_x(&app, label) - 4.0).abs() < EPSILON,
        "resting label x is the input gap, got {}",
        translate_x(&app, label)
    );

    with_field_state(&mut app, field, |state| {
        state.error_text = "Required".to_owned();
    });
    tick(&mut app, Duration::ZERO);
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(motion.is_shaking(), "the error appearance starts the shake");

    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(motion.is_shaking());
    assert!(
        (motion.shake_progress() - 83.0 / 167.0).abs() < 0.002,
        "shake progress at half travel, got {}",
        motion.shake_progress()
    );
    assert!(
        motion.shake_offset_dp().abs() > 0.5,
        "nonzero shake offset mid-transition, got {}",
        motion.shake_offset_dp()
    );
    assert!(
        ((translate_x(&app, label) - 4.0) - motion.shake_offset_dp()).abs() < 1.0e-4,
        "the label node carries the shake offset on its input-gap base, got {}",
        translate_x(&app, label)
    );

    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(!motion.is_shaking(), "the shake finishes after 167 ms");
    assert!(motion.shake_offset_dp().abs() < EPSILON);
    assert!((translate_x(&app, label) - 4.0).abs() < EPSILON);
}

/// Issue #20: the floated label of an outlined field must sit centred on the
/// top border inside the notch gap, and the field must keep its 56 dp height
/// instead of growing by the 22 dp label row.
#[test]
fn outlined_floating_label_sits_in_the_notch_without_a_label_row() {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    fn laid_out_rect(app: &App, entity: Entity) -> Rect {
        let entity_ref = app.world().entity(entity);
        let computed = entity_ref.get::<ComputedNode>().expect("computed node");
        let inverse = computed.inverse_scale_factor;
        let centre = entity_ref
            .get::<UiGlobalTransform>()
            .expect("global transform")
            .translation
            * inverse;
        Rect::from_center_size(centre, computed.size() * inverse)
    }

    let mut app = super::common::test_app_with_ui();
    // Install the bundled font synchronously (as the sample runtime does):
    // without a loaded font the label never shapes and measures zero.
    {
        use bevy::asset::AssetId;
        use bevy::text::Font;
        let bytes = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
        let _ = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .insert(AssetId::default(), Font::from_bytes(bytes.clone()));
        let inter = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(bytes));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    }
    app.update();
    let theme = app.world().resource::<Md3Theme>().clone();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(400.0),
            flex_direction: bevy::ui::FlexDirection::Column,
            align_items: bevy::ui::AlignItems::Stretch,
            ..Node::default()
        })
        .id();
    let mut field = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    commands.entity(parent).with_children(|spawner| {
        field = Md3TextField::new("Outlined label")
            .variant(bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Outlined)
            .value("Value")
            .spawn(spawner, &theme);
    });
    for _ in 0..6 {
        app.update();
    }

    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let notches = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3TextFieldNotchSegment)>();
        query
            .iter(world)
            .map(|(entity, _)| entity)
            .collect::<Vec<_>>()
    };
    assert_eq!(notches.len(), 3, "outlined notch has three segments");
    // The ECS query order is archetype order, not spawn order: identify
    // the left segment, gap, and right segment by their x position.
    let mut notch_rects: Vec<Rect> = notches
        .iter()
        .map(|notch| laid_out_rect(&app, *notch))
        .collect();
    notch_rects.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));

    let container_rect = laid_out_rect(&app, container);
    let label_rect = laid_out_rect(&app, label);
    let first_notch = notch_rects[0];
    let gap_notch = notch_rects[1];

    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "outlined field keeps its 56 dp shell height, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.min.y).abs() <= 1.5,
        "floated label is centred on the top border: label {:?} vs border {}",
        label_rect,
        container_rect.min.y
    );
    assert!(
        label_rect.min.x >= first_notch.max.x - 0.5 && label_rect.max.x <= gap_notch.max.x + 0.5,
        "floated label sits inside the notch gap: label {:?} gap {}..{}",
        label_rect,
        first_notch.max.x,
        gap_notch.max.x
    );
}

/// Spawns one field of `variant` under a 400 dp column in a UI app.
fn ui_field(
    variant: bevy_ui_material::components::text_inputs::Md3TextFieldVariant,
    value: &str,
) -> (App, Entity) {
    let mut app = super::common::test_app_with_ui();
    install_bundled_font(&mut app);
    app.update();
    let theme = app.world().resource::<Md3Theme>().clone();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(400.0),
            flex_direction: bevy::ui::FlexDirection::Column,
            align_items: bevy::ui::AlignItems::Stretch,
            ..Node::default()
        })
        .id();
    let mut field = Entity::PLACEHOLDER;
    let mut commands = app.world_mut().commands();
    commands.entity(parent).with_children(|spawner| {
        field = Md3TextField::new("Outlined label")
            .variant(variant)
            .value(value)
            .spawn(spawner, &theme);
    });
    for _ in 0..6 {
        tick(&mut app, Duration::ZERO);
    }
    (app, field)
}

/// Returns the inner corner node painting an outer notch segment
/// (the segment itself is its clip wrapper).
fn segment_corner(app: &App, segment: Entity) -> Entity {
    app.world()
        .entity(segment)
        .get::<Children>()
        .and_then(|children| children.iter().next().copied())
        .expect("segment wrapper corner child")
}

/// Issue #20 runtime follow-up: an outlined field spawned empty must gain
/// the absolute label and notch on focus/typing (56 dp in every state),
/// lose them back on clear+blur, and match the border colour/thickness
/// while focused and in error.
#[test]
fn outlined_label_tracks_float_state_at_runtime() {
    let (mut app, field) = ui_field(
        bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Outlined,
        "",
    );
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");

    // Empty and blurred: 56 dp, label centred inline at the value start,
    // gap closed, and no container top border underneath the gap.
    let segments = notch_segments(&app, field);
    assert_eq!(segments.len(), 3, "notch segments exist from spawn");
    assert_eq!(
        component::<Node>(&app, label).position_type,
        PositionType::Absolute,
        "outlined label never joins the row flow"
    );
    assert_eq!(
        component::<BorderColor>(&app, container).top,
        Color::NONE,
        "the container top border colour must not paint through the notch gap"
    );
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "empty outlined shell is 56 dp, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.center().y).abs() <= 2.0,
        "inline label is vertically centred in the shell: label {label_rect:?} shell {container_rect:?}"
    );
    assert!(
        (label_rect.min.x - container_rect.min.x - 13.0).abs() <= 3.0,
        "inline label starts at the value start: label {label_rect:?} shell {container_rect:?}"
    );
    assert!(
        segments[1].1.width() <= 1.5,
        "gap is closed while inline, got {:?}",
        segments[1].1
    );
    assert!(
        ((segments[0].1.width() + segments[2].1.width()) - container_rect.width()).abs() <= 1.5,
        "closed segments cover the whole top border without a seam: {segments:?} vs {container_rect:?}"
    );

    // Halfway through the 167 ms travel: height constant, label between
    // the inline centre and the top border.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(83));
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "shell stays 56 dp mid-transition, got {}",
        container_rect.height()
    );
    assert!(
        label_rect.center().y > container_rect.min.y + 3.0
            && label_rect.center().y < container_rect.center().y - 3.0,
        "label travels between inline and border positions, got {label_rect:?}"
    );

    // Settled focused: label on the border inside the open gap; segments
    // carry the focused 2 dp primary border.
    tick(&mut app, Duration::from_millis(84));
    tick(&mut app, Duration::ZERO);
    let segments = notch_segments(&app, field);
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "focused outlined shell is 56 dp, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.min.y).abs() <= 1.5,
        "focused label is centred on the top border: {label_rect:?} vs {container_rect:?}"
    );
    assert!(
        label_rect.min.x >= segments[0].1.max.x - 0.5
            && label_rect.max.x <= segments[1].1.max.x + 0.5,
        "focused label sits inside the open gap: label {label_rect:?} segments {segments:?}"
    );
    assert_eq!(
        component::<Node>(&app, segment_corner(&app, segments[0].0))
            .border
            .top,
        Val::Px(2.0),
        "focused corner thickness matches the 2 dp border"
    );
    let border_color = component::<BorderColor>(&app, container).left;
    assert!(
        color_close(
            component::<BorderColor>(&app, segment_corner(&app, segments[0].0)).top,
            border_color
        ) && color_close(border_color, scheme.primary),
        "focused corner colour matches the primary border"
    );

    // Typing then blurring keeps the floated label on the border.
    type_text(&mut app, "Ada");
    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    let segments = notch_segments(&app, field);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "filled outlined shell is 56 dp, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.min.y).abs() <= 1.5,
        "typed label stays on the top border after blur: {label_rect:?}"
    );
    assert!(
        label_rect.min.x >= segments[0].1.max.x - 0.5
            && label_rect.max.x <= segments[1].1.max.x + 0.5,
        "typed label stays inside the gap: label {label_rect:?} segments {segments:?}"
    );

    // A runtime label text change widens the gap around the new text.
    let gap_before = segments[1].1.width();
    with_field_state(&mut app, field, |state| {
        state.label = "A much longer outlined label".to_owned();
    });
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let segments = notch_segments(&app, field);
    let label_rect = rect_of(&app, label);
    assert!(
        segments[1].1.width() > gap_before + 20.0,
        "gap follows the longer label: {} -> {}",
        gap_before,
        segments[1].1.width()
    );
    assert!(
        label_rect.min.x >= segments[0].1.max.x - 0.5
            && label_rect.max.x <= segments[1].1.max.x + 0.5,
        "renamed label sits inside the widened gap: label {label_rect:?} segments {segments:?}"
    );
    with_field_state(&mut app, field, |state| {
        state.label = "Outlined label".to_owned();
    });
    tick(&mut app, Duration::from_millis(200));

    // Focused error: segment colour and thickness follow the border.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    with_field_state(&mut app, field, |state| {
        state.error_text = "Required".to_owned();
    });
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::ZERO);
    let segments = notch_segments(&app, field);
    let border_color = component::<BorderColor>(&app, container).left;
    assert!(
        color_close(
            component::<BorderColor>(&app, segment_corner(&app, segments[0].0)).top,
            border_color
        ) && color_close(border_color, scheme.error),
        "error corner colour matches the error border, corner {:?} border {:?}",
        component::<BorderColor>(&app, segment_corner(&app, segments[0].0)).top,
        border_color
    );
    assert_eq!(
        component::<Node>(&app, segment_corner(&app, segments[0].0))
            .border
            .top,
        Val::Px(2.0),
        "focused error corner is 2 dp thick"
    );

    // Clear + blur + clear error: back inline, gap closed, still 56 dp.
    with_field_state(&mut app, field, |state| {
        state.value = String::new();
        state.cursor = 0;
        state.error_text = String::new();
    });
    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let segments = notch_segments(&app, field);
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "cleared outlined shell is 56 dp, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.center().y).abs() <= 2.0,
        "cleared label returns inline: {label_rect:?} vs {container_rect:?}"
    );
    assert!(
        segments[1].1.width() <= 1.5,
        "gap closes again after clear+blur, got {:?}",
        segments[1].1
    );

    // Decoration toggle hides the label/notch and restores them inline.
    with_field_state(&mut app, field, |state| {
        state.decoration_enabled = false;
    });
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component::<Node>(&app, container).border,
        UiRect::ZERO,
        "decoration off drops the whole shell border"
    );
    assert_eq!(
        component::<Node>(&app, label).display,
        bevy::ui::Display::None,
        "decoration off hides the label"
    );
    with_field_state(&mut app, field, |state| {
        state.decoration_enabled = true;
    });
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "decoration restore keeps the 56 dp shell, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.center().y).abs() <= 2.0,
        "decoration restore brings the label back inline: {label_rect:?}"
    );

    // A runtime text-scale change keeps the inline geometry centred.
    app.world_mut().resource_mut::<Md3Theme>().text_scale = 1.5;
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let container_rect = rect_of(&app, container);
    let label_rect = rect_of(&app, label);
    assert!(
        (container_rect.height() - 56.0).abs() <= 1.5,
        "text scale keeps the 56 dp shell, got {}",
        container_rect.height()
    );
    assert!(
        (label_rect.center().y - container_rect.center().y).abs() <= 2.5,
        "text scale keeps the inline label centred: {label_rect:?} vs {container_rect:?}"
    );
    app.world_mut().resource_mut::<Md3Theme>().text_scale = 1.0;
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);

    // Idle frames write nothing on the label or segment nodes.
    let watched: Vec<Entity> = std::iter::once(label)
        .chain(segments.iter().map(|(entity, _)| *entity))
        .collect();
    let ticks_before: Vec<_> = watched
        .iter()
        .map(|entity| {
            app.world()
                .entity(*entity)
                .get_change_ticks::<Node>()
                .expect("node ticks")
                .changed
        })
        .collect();
    for _ in 0..3 {
        tick(&mut app, Duration::ZERO);
    }
    for (entity, before) in watched.iter().zip(ticks_before) {
        let after = app
            .world()
            .entity(*entity)
            .get_change_ticks::<Node>()
            .expect("node ticks")
            .changed;
        assert_eq!(before, after, "idle frame marked node {entity:?} changed");
    }
}

/// Flutter centres the value of an outlined field in the box, although
/// the top content padding is larger (`input_decorator.dart:1156-1175`).
#[test]
fn outlined_value_is_centred_in_the_box() {
    let (app, field) = ui_field(
        bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Outlined,
        "Value",
    );
    let container = rect_of(&app, text_field_container(&app, field));
    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value");
    let value = rect_of(&app, value);
    assert!(
        (value.center().y - container.center().y).abs() <= 0.5,
        "value {value:?} in {container:?}"
    );
}

/// The outlined border widens 1 dp -> 2 dp on focus, but Flutter lays
/// the content out inside the border at a focus-invariant inset
/// (`input_decorator.dart` decoration padding), so icons, text, hint
/// and affixes must not move when the border widens. Bevy lays out
/// inside the border box, so the shell padding gives back the extra
/// border width (also mid-tween) and the content box stays put.
#[test]
fn outlined_content_stays_put_when_the_border_widens_on_focus() {
    let (mut app, field) = ui_field(
        bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Outlined,
        "Value",
    );
    let container = text_field_container(&app, field);
    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value");
    let rest = rect_of(&app, value);
    let rest_padding = component::<Node>(&app, container).padding;
    let rest_border = component::<Node>(&app, container).border;

    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));

    let focused = rect_of(&app, value);
    assert!(
        (focused.min.x - rest.min.x).abs() <= 0.5,
        "focused border must not push the value right: rest {} -> focused {}",
        rest.min.x,
        focused.min.x,
    );
    let focused_node = component::<Node>(&app, container);
    assert_eq!(
        focused_node.border.left,
        Val::Px(2.0),
        "focused outlined border is 2 dp"
    );
    assert_eq!(
        focused_node.padding.left,
        match rest_padding.left {
            Val::Px(px) => Val::Px(px - 1.0),
            other => other,
        },
        "focused padding gives back the extra 1 dp of border"
    );
    assert_ne!(
        rest_border.left, focused_node.border.left,
        "the border really widened"
    );

    // Idle frames write nothing on the container node.
    let ticks_before = app
        .world()
        .entity(container)
        .get_change_ticks::<Node>()
        .expect("node ticks")
        .changed;
    for _ in 0..3 {
        tick(&mut app, Duration::ZERO);
    }
    assert_eq!(
        ticks_before,
        app.world()
            .entity(container)
            .get_change_ticks::<Node>()
            .expect("node ticks")
            .changed,
        "idle frame marked the container node changed"
    );

    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    let blurred = rect_of(&app, value);
    assert!(
        (blurred.min.x - rest.min.x).abs() <= 0.5,
        "blurred value returns to the rest inset: rest {} -> blurred {}",
        rest.min.x,
        blurred.min.x,
    );
    assert_eq!(
        component::<Node>(&app, container).padding,
        rest_padding,
        "blur restores the rest padding"
    );
}

/// Filled fields keep the in-flow label row: no notch segments, relative
/// label, and the spawn height across focus changes.
#[test]
fn filled_label_keeps_its_row_and_height() {
    let (mut app, field) = ui_field(
        bevy_ui_material::components::text_inputs::Md3TextFieldVariant::Filled,
        "Value",
    );
    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    assert!(
        notch_segments(&app, field).is_empty(),
        "filled has no notch"
    );
    assert_eq!(
        component::<Node>(&app, label).position_type,
        PositionType::Relative,
        "filled label stays in the row flow"
    );
    let height_before = rect_of(&app, container).height();
    let label_rect = rect_of(&app, label);
    let container_rect = rect_of(&app, container);
    assert!(
        label_rect.center().y > container_rect.min.y + 10.0,
        "filled label sits in its row below the top edge: {label_rect:?}"
    );
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    let height_after = rect_of(&app, container).height();
    assert!(
        (height_after - height_before).abs() <= 1.5,
        "filled height unchanged across focus: {height_before} -> {height_after}"
    );
    assert_eq!(
        component::<Node>(&app, label).position_type,
        PositionType::Relative,
        "filled label stays relative after focus/blur"
    );
}
