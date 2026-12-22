//! Laid-out geometry of the outlined-field label line box, notch gap,
//! and top corners (issue #20 second review): the text line box (from
//! `TextLayoutInfo`), not the label node box, must centre on the shell
//! inline and on the top border floated; the gap must pad the laid-out
//! text by 4 dp per side; the outer segments must reach the container
//! outer edges carrying its top radii and side borders.

use super::common::{component, text_field_container, tick};
use super::{blur, click_pointer, find_marked};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::app::PostUpdate;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};

use bevy::math::Rect;
use bevy::prelude::Node;

use bevy::text::{FontSize, LineHeight, TextFont, TextLayoutInfo};

use bevy::ui::{
    BorderColor, ComputedNode, CornerRadius, ResolvedBorderRadius, UiGlobalTransform, UiTransform,
    Val,
};

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldLabelText, Md3TextFieldNotchSegment, Md3TextFieldVariant,
};

use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::{LayoutDirection, Md3InputDecorationThemeData, Md3Theme};

/// Returns the laid-out rect of `entity` in logical pixels.
fn rect_of(app: &App, entity: Entity) -> Rect {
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

/// Installs the bundled font synchronously so text shapes during layout.
fn install_bundled_font(app: &mut App) {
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

/// Spawns one outlined "Validation" field under a 400 dp column.
fn ui_field(value: &str, rtl: bool) -> (App, Entity) {
    ui_field_inner("Validation", value, rtl, None)
}

/// Spawns one outlined field with the given label, an optional themed
/// outline shape radius, and direction, under a 400 dp column.
fn ui_field_inner(label: &str, value: &str, rtl: bool, shape_radius: Option<f32>) -> (App, Entity) {
    let mut app = super::common::test_app_with_ui();
    install_bundled_font(&mut app);
    if rtl {
        app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    }
    if let Some(radius) = shape_radius {
        app.world_mut()
            .resource_mut::<Md3Theme>()
            .input_decoration_theme = Some(Md3InputDecorationThemeData {
            shape: Some(ShapeSpec::symmetrical(radius)),
            ..Md3InputDecorationThemeData::default()
        });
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
        field = Md3TextField::new(label)
            .variant(Md3TextFieldVariant::Outlined)
            .value(value)
            .spawn(spawner, &theme);
    });
    for _ in 0..6 {
        tick(&mut app, Duration::ZERO);
    }
    (app, field)
}

/// Returns the laid-out text line box of the label (layout size anchored
/// at the label node's top-left, in logical pixels).
fn line_box(app: &App, label: Entity) -> Rect {
    let info = app
        .world()
        .entity(label)
        .get::<TextLayoutInfo>()
        .expect("text layout info");
    let scale = if info.scale_factor > 0.0 {
        info.scale_factor
    } else {
        1.0
    };
    let size = info.size / scale;
    assert!(size.x > 0.0 && size.y > 0.0, "label text shaped: {size:?}");
    let min = rect_of(app, label).min;
    Rect::new(min.x, min.y, min.x + size.x, min.y + size.y)
}

/// Returns the notch segment entities and rects sorted by laid-out x.
fn notch_segments(app: &App, field: Entity) -> Vec<(Entity, Rect)> {
    let mut segments: Vec<(Entity, Rect)> = super::descendants(app, field)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3TextFieldNotchSegment>()
                .is_some()
        })
        .map(|entity| (entity, rect_of(app, entity)))
        .collect();
    segments.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
    segments
}

/// Returns the pixel payload of the container's side border width.
fn border_px(app: &App, container: Entity) -> f32 {
    match component::<Node>(app, container).border.left {
        Val::Px(px) => px,
        other => panic!("expected a px border width, got {other:?}"),
    }
}

/// The outlined label's real line box centres in the shell inline and
/// on the top border floated (within 1 px), travelling between them.
#[test]
fn outlined_label_line_box_centres_on_shell_and_border() {
    let (mut app, field) = ui_field("", false);
    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");

    // Inline: the line box fills the node box and centres in the shell.
    let shell = rect_of(&app, container);
    let line = line_box(&app, label);
    let node = rect_of(&app, label);
    assert!(
        (line.height() - node.height()).abs() <= 1.0,
        "line box height {} fills the label node {}",
        line.height(),
        node.height()
    );
    assert!(
        (line.center().y - shell.center().y).abs() <= 1.0,
        "inline line box centred in the shell: line {line:?} shell {shell:?}"
    );

    // Mid-travel: between the shell centre and the border centre.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(83));
    let line = line_box(&app, label);
    let border_centre = shell.min.y + border_px(&app, container) / 2.0;
    assert!(
        line.center().y > border_centre + 2.0 && line.center().y < shell.center().y - 2.0,
        "mid-travel line box between border ({border_centre}) and shell centre: {line:?}"
    );

    // Settled floated: centred on the (2 dp focused) top border.
    tick(&mut app, Duration::from_millis(84));
    tick(&mut app, Duration::ZERO);
    let border_centre = shell.min.y + border_px(&app, container) / 2.0;
    let line = line_box(&app, label);
    assert!(
        (line.center().y - border_centre).abs() <= 1.0,
        "floated line box centred on the top border: line {line:?} border centre {border_centre}"
    );
    let font_px = match component::<TextFont>(&app, label).font_size {
        FontSize::Px(px) => px,
        other => panic!("expected a px font size, got {other:?}"),
    };
    assert!(
        (line.height() - font_px).abs() <= 1.0,
        "floated line box height {} tracks the {} px font",
        line.height(),
        font_px
    );

    // Blurring empty returns the line box to the shell centre.
    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let shell = rect_of(&app, container);
    let line = line_box(&app, label);
    assert!(
        (line.center().y - shell.center().y).abs() <= 1.0,
        "cleared line box centres in the shell again: line {line:?} shell {shell:?}"
    );
}

/// A field spawned with a value floats from the start, line box on the
/// border.
#[test]
fn outlined_filled_label_line_box_starts_on_the_border() {
    let (app, field) = ui_field("Ada", false);
    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let shell = rect_of(&app, container);
    let border_centre = shell.min.y + border_px(&app, container) / 2.0;
    let line = line_box(&app, label);
    assert!(
        (line.center().y - border_centre).abs() <= 1.0,
        "spawned floated line box centred on the top border: line {line:?} centre {border_centre}"
    );
}

/// The open notch gap pads the laid-out floated text by 4 dp per side.
#[test]
fn outlined_notch_gap_pads_floated_text_by_four_dp() {
    let (mut app, field) = ui_field("", false);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);

    let segments = notch_segments(&app, field);
    assert_eq!(segments.len(), 3, "notch segments: {segments:?}");
    let gap = segments[1].1;
    let text = line_box(&app, label);
    let left_pad = text.min.x - gap.min.x;
    let right_pad = gap.max.x - text.max.x;
    assert!(
        (left_pad - 4.0).abs() <= 1.0,
        "gap leaves 4 dp before the text: left pad {left_pad}, gap {gap:?} text {text:?}"
    );
    assert!(
        (right_pad - 4.0).abs() <= 1.0,
        "gap leaves 4 dp after the text: right pad {right_pad}, gap {gap:?} text {text:?}"
    );
    assert!(
        (gap.width() - (text.width() + 8.0)).abs() <= 1.5,
        "gap width {} is text width {} plus 8 dp",
        gap.width(),
        text.width()
    );
}

/// Outer segments reach the container's outer edges and carry its top
/// radii and side borders; the container's top colour stays transparent
/// so the side borders never paint twice.
#[test]
fn outlined_corner_segments_carry_outer_edges_radius_and_side_border() {
    let (mut app, field) = ui_field("", false);
    let container = text_field_container(&app, field);

    let check_corners = |app: &App, container: Entity, field: Entity| {
        let shell = rect_of(app, container);
        let container_node = component::<Node>(app, container);
        let bw = border_px(app, container);
        let segments = notch_segments(app, field);
        assert_eq!(segments.len(), 3, "notch segments: {segments:?}");
        let (start, _gap, end) = (&segments[0], &segments[1], &segments[2]);
        assert!(
            (start.1.min.x - shell.min.x).abs() <= 1.0,
            "start segment reaches the container outer left edge: segment {:?} shell {shell:?}",
            start.1
        );
        assert!(
            (end.1.max.x - shell.max.x).abs() <= 1.0,
            "end segment reaches the container outer right edge: segment {:?} shell {shell:?}",
            end.1
        );
        let start_node = component::<Node>(app, corner_of(app, start.0));
        assert_eq!(
            start_node.border.top,
            Val::Px(bw),
            "start corner top border"
        );
        assert_eq!(
            start_node.border.left,
            Val::Px(bw),
            "start corner side border"
        );
        assert_eq!(
            corner_px_pair(start_node.border_radius.top_left),
            corner_px_pair(container_node.border_radius.top_left),
            "start corner carries the container top-left radius"
        );
        let end_node = component::<Node>(app, corner_of(app, end.0));
        assert_eq!(end_node.border.top, Val::Px(bw), "end corner top border");
        assert_eq!(end_node.border.right, Val::Px(bw), "end corner side border");
        assert_eq!(
            corner_px_pair(end_node.border_radius.top_right),
            corner_px_pair(container_node.border_radius.top_right),
            "end corner carries the container top-right radius"
        );
        let container_color = component::<BorderColor>(app, container);
        assert_eq!(
            container_color.top,
            Color::NONE,
            "container top border colour stays transparent (no paint through the gap)"
        );
        let border_color = container_color.left;
        assert_eq!(
            component::<BorderColor>(app, corner_of(app, start.0)).top,
            border_color,
            "start corner paints the border colour on top"
        );
        assert_eq!(
            component::<BorderColor>(app, corner_of(app, start.0)).left,
            Color::NONE,
            "start corner does not repaint the container side border"
        );
        assert_eq!(
            component::<BorderColor>(app, corner_of(app, end.0)).top,
            border_color,
            "end corner paints the border colour on top"
        );
        assert_eq!(
            component::<BorderColor>(app, corner_of(app, end.0)).right,
            Color::NONE,
            "end corner does not repaint the container side border"
        );
    };

    check_corners(&app, container, field);

    // Focused: pieces follow the 2 dp border.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    check_corners(&app, container, field);

    // A themed outline shape re-radii the corners at runtime.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme = Some(Md3InputDecorationThemeData {
        shape: Some(ShapeSpec::symmetrical(12.0)),
        ..Md3InputDecorationThemeData::default()
    });
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    let container_node = component::<Node>(&app, container);
    assert_eq!(
        container_node.border_radius.top_left.x,
        Val::Px(12.0),
        "themed shape radii the container"
    );
    check_corners(&app, container, field);
    let segments = notch_segments(&app, field);
    let bw = border_px(&app, container);
    assert!(
        (segments[0].1.height() - (12.0 + bw)).abs() <= 1.0,
        "corner segment height covers the 12 dp arc plus border: {:?}",
        segments[0].1
    );
}

/// RTL mirrors the corner ownership: physical left/right pieces carry
/// their physical corner radii and side borders, reaching the outer
/// edges.
#[test]
fn outlined_corner_segments_mirror_in_rtl() {
    let (mut app, field) = ui_field("", true);
    let container = text_field_container(&app, field);
    let shell = rect_of(&app, container);
    let container_node = component::<Node>(&app, container);
    let bw = border_px(&app, container);
    let segments = notch_segments(&app, field);
    assert_eq!(segments.len(), 3, "notch segments: {segments:?}");
    // The closed gap ties with a corner at the same x; pick the outer
    // pieces by their extreme edges instead of sorted position.
    let physical_left = segments
        .iter()
        .min_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
        .expect("left corner");
    let physical_right = segments
        .iter()
        .max_by(|a, b| a.1.max.x.total_cmp(&b.1.max.x))
        .expect("right corner");
    assert!(
        (physical_left.1.min.x - shell.min.x).abs() <= 1.0,
        "left corner reaches the outer left edge: segment {:?} shell {shell:?}",
        physical_left.1
    );
    assert!(
        (physical_right.1.max.x - shell.max.x).abs() <= 1.0,
        "right corner reaches the outer right edge: segment {:?} shell {shell:?}",
        physical_right.1
    );
    let left_node = component::<Node>(&app, corner_of(&app, physical_left.0));
    assert_eq!(left_node.border.top, Val::Px(bw), "left corner top border");
    assert_eq!(
        left_node.border.left,
        Val::Px(bw),
        "left corner side border"
    );
    assert_eq!(
        corner_px_pair(left_node.border_radius.top_left),
        corner_px_pair(container_node.border_radius.top_left),
        "left corner carries the container top-left radius"
    );
    let right_node = component::<Node>(&app, corner_of(&app, physical_right.0));
    assert_eq!(
        right_node.border.top,
        Val::Px(bw),
        "right corner top border"
    );
    assert_eq!(
        right_node.border.right,
        Val::Px(bw),
        "right corner side border"
    );
    assert_eq!(
        corner_px_pair(right_node.border_radius.top_right),
        corner_px_pair(container_node.border_radius.top_right),
        "right corner carries the container top-right radius"
    );
    assert_eq!(
        component::<BorderColor>(&app, container).top,
        Color::NONE,
        "container top border colour stays transparent in RTL"
    );
    let _ = &mut app;
}

/// Returns the effective px radii `(x, y)` of a corner, folding the
/// circular `y: Auto` shorthand onto x. The inner corner nodes carry
/// the container's resolved `(Px, Px)` pair while the container
/// style may use the shorthand; both name the same radius.
fn corner_px_pair(corner: CornerRadius) -> (f32, f32) {
    let px = |value: Val| match value {
        Val::Px(px) => px,
        _ => 0.0,
    };
    let x = px(corner.x);
    let y = match corner.y {
        Val::Auto => x,
        other => px(other),
    };
    (x, y)
}

/// Returns the corner-carrying node of an outer notch segment: its
/// inner corner child when the segment is a clip wrapper, else the
/// segment itself.
fn corner_of(app: &App, segment: Entity) -> Entity {
    match app.world().entity(segment).get::<Children>() {
        Some(children) => children
            .iter()
            .copied()
            .next()
            .expect("corner child of the segment wrapper"),
        None => segment,
    }
}

/// Returns the physical-left and physical-right corner nodes.
fn outer_corners(app: &App, field: Entity) -> (Entity, Entity) {
    let segments = notch_segments(app, field);
    let left = segments
        .iter()
        .min_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x))
        .expect("left segment");
    let right = segments
        .iter()
        .max_by(|a, b| a.1.max.x.total_cmp(&b.1.max.x))
        .expect("right segment");
    (corner_of(app, left.0), corner_of(app, right.0))
}

/// Returns the laid-out (resolved) border radius of `entity`.
fn computed_radius(app: &App, entity: Entity) -> ResolvedBorderRadius {
    component::<ComputedNode>(app, entity).border_radius()
}

/// Asserts that one corner node resolves the container's radius at the
/// same physical corner and paints its segment without a hole.
fn assert_corner_radius_matches(
    app: &App,
    container: Entity,
    corner: Entity,
    physical_left: bool,
    context: &str,
) {
    let container_radius = computed_radius(app, container);
    let corner_radius = computed_radius(app, corner);
    let (expected, actual) = if physical_left {
        (container_radius.top_left, corner_radius.top_left)
    } else {
        (container_radius.top_right, corner_radius.top_right)
    };
    assert!(
        (actual.x - expected.x).abs() <= 0.01 && (actual.y - expected.y).abs() <= 0.01,
        "{context}: corner resolved radius {actual:?} != container {expected:?} \
         (container {container_radius:?}, corner {corner_radius:?})"
    );
    // The corner node also paints the straight line, so it has to span
    // its whole segment, up to the gap.
    let segment = component::<ChildOf>(app, corner).parent();
    let (segment, corner) = (rect_of(app, segment), rect_of(app, corner));
    assert!(
        corner.min.x <= segment.min.x + 0.01 && corner.max.x >= segment.max.x - 0.01,
        "{context}: corner {corner:?} leaves a hole in its segment {segment:?}"
    );
}

/// The corner pieces must resolve exactly the container's corner
/// radius after layout for every themed radius and border width, in
/// both directions and for short and long labels (Bevy clamps every
/// resolved radius to half of the node's shorter side, so a piece
/// sized to the arc alone resolves a smaller radius).
#[test]
fn outlined_corner_radius_resolves_like_container() {
    let long_label = "A very long validation label for this text field";
    for (label, rtl) in [
        ("Validation", false),
        ("Validation", true),
        (long_label, false),
        (long_label, true),
    ] {
        for radius in [4.0, 12.0, 28.0] {
            let (mut app, field) = ui_field_inner(label, "", rtl, Some(radius));
            let container = text_field_container(&app, field);
            assert_eq!(
                component::<Node>(&app, container).border_radius.top_left.x,
                Val::Px(radius),
                "themed shape radii the container (label {label:?}, rtl {rtl}, radius {radius})"
            );
            let (left, right) = outer_corners(&app, field);
            assert_corner_radius_matches(
                &app,
                container,
                left,
                true,
                &format!("unfocused 1 dp, label {label:?}, rtl {rtl}, radius {radius}"),
            );
            assert_corner_radius_matches(
                &app,
                container,
                right,
                false,
                &format!("unfocused 1 dp, label {label:?}, rtl {rtl}, radius {radius}"),
            );

            click_pointer(&mut app, field);
            tick(&mut app, Duration::from_millis(200));
            tick(&mut app, Duration::ZERO);
            let (left, right) = outer_corners(&app, field);
            assert_corner_radius_matches(
                &app,
                container,
                left,
                true,
                &format!("focused 2 dp, label {label:?}, rtl {rtl}, radius {radius}"),
            );
            assert_corner_radius_matches(
                &app,
                container,
                right,
                false,
                &format!("focused 2 dp, label {label:?}, rtl {rtl}, radius {radius}"),
            );
        }
    }
}

/// Per-entity `Changed` counts collected by [`count_idle_changes`].
#[derive(Resource, Default)]
struct ChangeCounts {
    watched: Vec<Entity>,
    border_color: std::collections::HashMap<Entity, u32>,
    node: std::collections::HashMap<Entity, u32>,
    line_height: std::collections::HashMap<Entity, u32>,
    transform: std::collections::HashMap<Entity, u32>,
}

impl ChangeCounts {
    /// Clears every recorded count.
    fn clear(&mut self) {
        self.border_color.clear();
        self.node.clear();
        self.line_height.clear();
        self.transform.clear();
    }

    /// Increments `map` once per watched entity in `entities`.
    fn record(
        map: &mut std::collections::HashMap<Entity, u32>,
        watched: &[Entity],
        entities: impl Iterator<Item = Entity>,
    ) {
        for entity in entities {
            if watched.contains(&entity) {
                *map.entry(entity).or_insert(0) += 1;
            }
        }
    }
}

/// Counts watched `Changed` marks; runs in `PostUpdate` so every
/// `Update` write of the frame is included.
fn count_idle_changes(
    mut counts: ResMut<ChangeCounts>,
    borders: Query<(Entity, &BorderColor), Changed<BorderColor>>,
    nodes: Query<(Entity, &Node), Changed<Node>>,
    lines: Query<(Entity, &LineHeight), Changed<LineHeight>>,
    transforms: Query<(Entity, &UiTransform), Changed<UiTransform>>,
) {
    let watched = counts.watched.clone();
    ChangeCounts::record(
        &mut counts.border_color,
        &watched,
        borders.iter().map(|(entity, _)| entity),
    );
    ChangeCounts::record(
        &mut counts.node,
        &watched,
        nodes.iter().map(|(entity, _)| entity),
    );
    ChangeCounts::record(
        &mut counts.line_height,
        &watched,
        lines.iter().map(|(entity, _)| entity),
    );
    ChangeCounts::record(
        &mut counts.transform,
        &watched,
        transforms.iter().map(|(entity, _)| entity),
    );
}

/// Asserts no watched entity recorded a change since the last clear.
fn assert_no_idle_changes(app: &App, when: &str) {
    let counts = app.world().resource::<ChangeCounts>();
    for (name, map) in [
        ("BorderColor", &counts.border_color),
        ("Node", &counts.node),
        ("LineHeight", &counts.line_height),
        ("UiTransform", &counts.transform),
    ] {
        let total: u32 = counts
            .watched
            .iter()
            .map(|entity| map.get(entity).copied().unwrap_or(0))
            .sum();
        assert_eq!(total, 0, "{when}: {name} changed on an idle frame: {map:?}");
    }
}

/// Clears the recorded counts, runs one frame, and asserts nothing
/// watched changed during it.
fn measure_idle_frame(app: &mut App, when: &str) {
    app.world_mut().resource_mut::<ChangeCounts>().clear();
    tick(app, Duration::ZERO);
    assert_no_idle_changes(app, when);
}

/// Settled outlined fields mark nothing changed on idle frames: the
/// container, label, and notch pieces must not be rewritten by
/// duelling syncs once focus, float, and paint have settled.
#[test]
fn outlined_idle_frames_mark_nothing_changed() {
    let (mut app, field) = ui_field("", false);
    let container = text_field_container(&app, field);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let mut watched = vec![container, label];
    for (segment, _) in notch_segments(&app, field) {
        for entity in [segment, corner_of(&app, segment)] {
            if !watched.contains(&entity) {
                watched.push(entity);
            }
        }
    }
    app.world_mut().insert_resource(ChangeCounts {
        watched,
        ..ChangeCounts::default()
    });
    // Sampling in `PostUpdate` sees every `Update` write of the frame.
    app.add_systems(PostUpdate, count_idle_changes);

    // Inline and blurred: settled since spawn.
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    measure_idle_frame(&mut app, "inline idle");

    // Focused and floated: settled after the 167 ms travel.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    measure_idle_frame(&mut app, "focused idle");

    // Blurred empty again: settled after the return travel.
    blur(&mut app);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    measure_idle_frame(&mut app, "blurred idle");
}

/// In the very frame of a theme colour change the container's top
/// colour stays transparent (no line through the label gap) while
/// the sides and the corner pieces take the new colour.
#[test]
fn outlined_top_colour_stays_transparent_in_theme_change_frame() {
    let (mut app, field) = ui_field("", false);
    let container = text_field_container(&app, field);
    click_pointer(&mut app, field);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::ZERO);
    let before = component::<BorderColor>(&app, container);
    assert_eq!(before.top, Color::NONE, "settled container top transparent");
    assert_ne!(before.left, Color::NONE, "settled container sides painted");

    app.world_mut().resource_mut::<Md3Theme>().seed_color = Color::srgb(0.2, 0.6, 0.3);
    tick(&mut app, Duration::ZERO);

    let after = component::<BorderColor>(&app, container);
    assert_eq!(
        after.top,
        Color::NONE,
        "container top stays transparent in the theme-change frame"
    );
    let (left, right) = outer_corners(&app, field);
    let check_corner = |corner: Entity| {
        assert_eq!(
            component::<BorderColor>(&app, corner).top,
            after.left,
            "corner piece takes the container side colour in the same frame"
        );
    };
    check_corner(left);
    check_corner(right);

    // Settled afterwards the sides reach the new scheme's primary.
    tick(&mut app, Duration::from_millis(500));
    tick(&mut app, Duration::ZERO);
    let settled = component::<BorderColor>(&app, container);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    assert_eq!(
        settled.top,
        Color::NONE,
        "container top stays transparent after the theme change settles"
    );
    assert!(
        (settled.left.to_srgba().red - scheme.primary.to_srgba().red).abs() <= 0.02
            && (settled.left.to_srgba().green - scheme.primary.to_srgba().green).abs() <= 0.02
            && (settled.left.to_srgba().blue - scheme.primary.to_srgba().blue).abs() <= 0.02,
        "settled container side reaches the new primary: {settled:?} vs {:?}",
        scheme.primary
    );
}
