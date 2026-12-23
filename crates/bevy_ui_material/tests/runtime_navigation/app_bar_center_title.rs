//! md-nav WP-5 acceptance tests: centre-aligned titles centre in the
//! full toolbar width under Flutter's clamp (NAV-03), the search
//! variant reports its stacked height (NAV-16), and the embedded
//! search field drops the standalone 360 dp minimum width. Flutter
//! references inline.

use super::common::{assert_close, current_theme, spawn_ui, test_app, test_app_with_ui};
use super::subtree;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::prelude::Node;
use bevy::ui::{ComputedNode, Overflow, UiGlobalTransform, Val};

use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarSlots, Md3AppBarState, Md3AppBarTitle, Md3AppBarVariant,
};
use bevy_ui_material::components::text_inputs::{Md3Search, Md3SearchBarContainer};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected a pixel length, got {other:?}"),
    }
}

/// Laid-out logical rect of `entity` under a real `UiPlugin` layout
/// (same conversion as the tooltip portal tests).
fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

/// Shaped text width in dp. The title node stretches to the body width
/// (issue #120), so clamp checks use the text layout instead of the node
/// box.
fn shaped_text_width_dp(app: &App, entity: Entity) -> f32 {
    use bevy::text::ComputedTextBlock;
    let inverse = app
        .world()
        .entity(entity)
        .get::<ComputedNode>()
        .map_or(1.0, |node| node.inverse_scale_factor);
    let Some(block) = app.world().entity(entity).get::<ComputedTextBlock>() else {
        return 0.0;
    };
    block.buffer().width() * inverse
}

/// Spawns an app bar under a fixed-width parent and runs enough frames
/// for layout (`PostUpdate`) and the centre sync (Update, reading the
/// previous frame) to settle.
fn spawn_fixed_app_bar(
    app: &mut App,
    width: f32,
    title: &str,
    variant: Md3AppBarVariant,
    trailing_count: usize,
) -> Entity {
    let mut action = || {
        app.world_mut()
            .spawn(Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                ..Default::default()
            })
            .id()
    };
    let leading = action();
    let trailing: Vec<Entity> = (0..trailing_count).map(|_| action()).collect();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(width),
            height: Val::Px(200.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(app);
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            let mut builder = Md3AppBar::new(title).variant(variant);
            if variant.is_centered() {
                builder = builder.leading(leading);
                for entity in &trailing {
                    builder = builder.trailing(*entity);
                }
            }
            bar = builder.spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    for _ in 0..4 {
        app.update();
    }
    bar
}

/// `(body, title, row)` entities of the only app bar. The title is found
/// by its marker, because a long title can already be shortened.
fn bar_parts(app: &mut App) -> (Entity, Entity, Entity) {
    let title_entity = app
        .world_mut()
        .query_filtered::<Entity, With<Md3AppBarTitle>>()
        .single(app.world())
        .expect("one app bar title");
    let body = app
        .world()
        .entity(title_entity)
        .get::<ChildOf>()
        .expect("title body")
        .parent();
    let row = app
        .world()
        .entity(body)
        .get::<ChildOf>()
        .expect("toolbar row")
        .parent();
    (body, title_entity, row)
}

fn search_container(app: &App, root: Entity) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchBarContainer>()
                .is_some()
        })
        .expect("search bar container")
}

#[test]
fn centered_title_centres_in_full_toolbar_width_with_asymmetric_slots() {
    // Flutter `NavigationToolbar` centres the middle in the full width
    // (`navigation_toolbar.dart:143-151`), not in the space remaining
    // between the 56 dp leading slot and the two 48 dp actions: the
    // title centre must sit at 200 (half of 400), shifted 20 dp from
    // the remaining-space centre 180 by the body margins.
    let mut app = test_app_with_ui();
    let bar = spawn_fixed_app_bar(&mut app, 400.0, "Title", Md3AppBarVariant::CenterAligned, 2);
    let (body, title, _row) = bar_parts(&mut app);

    let slots = app
        .world()
        .entity(bar)
        .get::<Md3AppBarSlots>()
        .expect("centre slots stamped on the root");
    assert!(slots.leading.is_some(), "leading slot recorded");
    assert!(slots.trailing.is_some(), "trailing slot recorded");
    assert_eq!(slots.body, body, "body slot recorded");
    assert_close(slots.title_spacing_dp, 16.0, 0.001, "baseline spacing");
    assert_close(slots.estimated_leading_dp, 56.0, 0.001, "leading estimate");
    assert_close(
        slots.estimated_trailing_dp,
        96.0,
        0.001,
        "trailing estimate (2 x 48)",
    );
    assert!(!slots.rtl);

    let rect = laid_out_rect(&app, title);
    assert_close(
        rect.center().x,
        200.0,
        2.0,
        "title centred on the full toolbar width",
    );
    // Clamp bounds: leading edge 16 + 56 + 16 spacing = 88, trailing
    // edge 400 - 16 - 96 - 16 = 272 for the title's far edge. The
    // title node stretches to the shifted body box (issue #120), so
    // the bounds apply to the centred glyph extent inside it.
    let glyph_half = shaped_text_width_dp(&app, title) * 0.5;
    assert!(
        rect.center().x - glyph_half >= 86.0,
        "title glyphs start after the leading clamp: {rect:?}"
    );
    assert!(
        rect.center().x + glyph_half <= 274.0,
        "title glyphs end before the trailing clamp: {rect:?}"
    );

    let body_node = app.world().entity(body).get::<Node>().expect("body node");
    assert_close(
        px(body_node.margin.left),
        36.0,
        1.5,
        "16 spacing + 20 shift",
    );
    assert_close(
        px(body_node.margin.right),
        -4.0,
        1.5,
        "16 spacing - 20 shift",
    );
}

#[test]
fn centered_title_fallback_shift_applies_without_a_layout_engine() {
    // Headless host (no `UiPlugin`, no measured widths): the sync must
    // fall back to the estimated slot widths — `(96 - 56) / 2 = 20` dp
    // of margin shift — instead of leaving the title in the
    // remaining-space centre.
    let mut app = test_app();
    let leading = app.world_mut().spawn(Node::default()).id();
    let trailing_a = app.world_mut().spawn(Node::default()).id();
    let trailing_b = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .variant(Md3AppBarVariant::CenterAligned)
            .leading(leading)
            .trailing(trailing_a)
            .trailing(trailing_b)
            .spawn(parent, theme)
    });
    app.update();
    app.update();

    assert!(
        app.world().entity(bar).get::<Md3AppBarSlots>().is_some(),
        "slots stamped at spawn"
    );
    let (body, _title, _row) = bar_parts(&mut app);
    let body_node = app.world().entity(body).get::<Node>().expect("body node");
    assert_close(
        px(body_node.margin.left),
        36.0,
        0.001,
        "fallback left margin",
    );
    assert_close(
        px(body_node.margin.right),
        -4.0,
        0.001,
        "fallback right margin",
    );
}

#[test]
fn centered_title_shift_mirrors_in_rtl() {
    // RTL (`navigation_toolbar.dart:152-155`): the full-width centre is
    // still 200, but reaching it from the mirrored remaining-space
    // centre (220) shifts the body the other way — the physical
    // margins swap.
    let mut app = test_app_with_ui();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let bar = spawn_fixed_app_bar(&mut app, 400.0, "Title", Md3AppBarVariant::CenterAligned, 2);
    let (body, title, _row) = bar_parts(&mut app);
    assert!(
        app.world()
            .entity(bar)
            .get::<Md3AppBarSlots>()
            .is_some_and(|slots| slots.rtl),
        "slots record the RTL direction"
    );
    let rect = laid_out_rect(&app, title);
    assert_close(
        rect.center().x,
        200.0,
        2.0,
        "RTL title centred in full width",
    );
    let body_node = app.world().entity(body).get::<Node>().expect("body node");
    assert_close(px(body_node.margin.left), -4.0, 1.5, "mirrored left margin");
    assert_close(
        px(body_node.margin.right),
        36.0,
        1.5,
        "mirrored right margin",
    );
}

#[test]
fn long_centered_title_clips_inside_the_body_instead_of_the_actions() {
    // A title wider than the remaining space is capped at the Flutter
    // middle width (`navigation_toolbar.dart:131-135`) and clips
    // inside the body box (`Overflow::clip`): the body must not shift
    // over the trailing slot at x = 288, and its own box stays between
    // the slots.
    let mut app = test_app_with_ui();
    spawn_fixed_app_bar(
        &mut app,
        400.0,
        "A very long centred title that must never paint over the actions",
        Md3AppBarVariant::CenterAligned,
        2,
    );
    let (body, title, _row) = bar_parts(&mut app);
    // The headless harness has no font metrics, so the text node
    // measures zero width; pin a 500 dp title width to simulate the
    // measured long label a real host reports (a real text node wraps
    // at the body width, hence the body's `min_width: 0` so the flex
    // body can shrink below the pinned content and clip it), then let
    // the sync settle against it.
    app.world_mut()
        .entity_mut(title)
        .get_mut::<Node>()
        .expect("title node")
        .width = Val::Px(500.0);
    app.world_mut()
        .entity_mut(body)
        .get_mut::<Node>()
        .expect("body node")
        .min_width = Val::Px(0.0);
    for _ in 0..4 {
        app.update();
    }
    assert!(
        laid_out_rect(&app, title).size().x > 184.0,
        "pinned long title is wider than the body"
    );
    let body_rect = laid_out_rect(&app, body);
    assert!(
        body_rect.max.x <= 290.0,
        "body box ends before the trailing slot (288): {body_rect:?}"
    );
    assert!(
        body_rect.min.x >= 70.0,
        "body box starts after the leading slot (72): {body_rect:?}"
    );
    let body_node = app.world().entity(body).get::<Node>().expect("body node");
    assert_eq!(
        body_node.overflow,
        Overflow::clip(),
        "the body clips the over-wide title instead of painting it out"
    );
    assert!(
        (px(body_node.margin.left) - 16.0).abs() <= 2.0,
        "capped title keeps the baseline left margin, got {:?}",
        body_node.margin.left
    );
}

#[test]
fn search_state_reports_stacked_height_and_embedded_field_drops_the_floor() {
    // NAV-16: `Md3AppBarState::height_dp()` is the stacked spawn
    // height (128 = title column + 56 dp field); the variant's field
    // height stays 56, and the embedded search opens its width range
    // at 0 in the app-bar context while the standalone `Md3Search`
    // keeps the Flutter 360..800 floor
    // (`search_anchor.dart:1911-1912`).
    assert_eq!(
        Md3AppBarState::new(Md3AppBarVariant::SearchAppBar).height_dp(),
        128.0
    );
    assert_eq!(Md3AppBarVariant::SearchAppBar.height_dp(), 56.0);
    assert_eq!(Md3AppBarVariant::SearchAppBar.stacked_height_dp(), 128.0);
    assert_eq!(
        Md3AppBarState::new(Md3AppBarVariant::Small).height_dp(),
        64.0
    );

    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .spawn(parent, theme)
    });
    app.update();
    let container = search_container(&app, bar);
    let node = app
        .world()
        .entity(container)
        .get::<Node>()
        .expect("bar node");
    assert_eq!(node.min_width, Val::Px(0.0), "no 360 dp floor in app bar");
    assert_eq!(node.max_width, Val::Px(800.0), "800 dp cap kept");

    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    app.update();
    let standalone = search_container(&app, search);
    let node = app
        .world()
        .entity(standalone)
        .get::<Node>()
        .expect("standalone bar node");
    assert_eq!(node.min_width, Val::Px(360.0), "standalone floor unchanged");
    assert_eq!(node.max_width, Val::Px(800.0));
}

#[test]
fn search_field_fits_a_narrow_bar_without_the_360dp_floor() {
    // A 320 dp bar cannot host a 360 dp minimum: the embedded field's
    // laid-out width stays inside the bar (full body width, 256 dp).
    let mut app = test_app_with_ui();
    let bar = spawn_fixed_app_bar(&mut app, 320.0, "Search", Md3AppBarVariant::SearchAppBar, 0);
    let container = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3SearchBarContainer>>();
        query.iter(world).next().expect("search bar container")
    };
    assert!(
        subtree(&app, bar).contains(&container),
        "container belongs to the spawned bar"
    );
    let rect = laid_out_rect(&app, container);
    assert!(
        rect.size().x <= 320.0,
        "search field does not overflow the 320 dp bar: {rect:?}"
    );
    assert!(rect.size().x > 0.0, "search field still lays out: {rect:?}");
}

/// Installs the bundled Inter font synchronously so text shapes and
/// measures with real advances in this harness (same pattern as the
/// issue #10 behavioural test in `app_bar.rs`).
fn install_test_font(app: &mut App) {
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
        .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()));
    let family = bevy_ui_material::core::assets::Md3FontFamily::new()
        .with_regular(inter.clone())
        .with_medium(inter.clone())
        .with_bold(inter);
    app.world_mut().insert_resource(
        bevy_ui_material::core::assets::Md3FontRegistry::new()
            .with_plain(family.clone())
            .with_brand(family),
    );
}

/// Horizontal centre of the painted glyphs in dp. The text nodes fill
/// the body, so only the glyph positions show where the text is.
fn painted_center_x(app: &App, entity: Entity) -> f32 {
    let layout = app
        .world()
        .get::<bevy::text::TextLayoutInfo>(entity)
        .expect("text layout");
    let inverse = app
        .world()
        .get::<ComputedNode>(entity)
        .expect("computed node")
        .inverse_scale_factor;
    let (min, max) = layout
        .glyphs
        .iter()
        .fold((f32::MAX, f32::MIN), |(min, max), glyph| {
            (min.min(glyph.position.x), max.max(glyph.position.x))
        });
    f32::midpoint(min, max).mul_add(inverse, laid_out_rect(app, entity).min.x)
}

/// Spawns a centre-aligned bar with real font metrics under a 400 dp
/// parent (one 48 dp leading action, `trailing_count` trailing
/// actions) and returns `(bar, body, title, subtitle, row)` after the
/// layout and centre-title syncs settle. Direction comes from the
/// app's theme resource, so RTL tests set it before calling.
fn spawn_measured_centered_bar(
    app: &mut App,
    title: &str,
    subtitle: Option<&str>,
    trailing_count: usize,
) -> (Entity, Entity, Entity, Option<Entity>, Entity) {
    use bevy::ecs::hierarchy::Children;

    install_test_font(app);
    app.update();
    let theme = current_theme(app);
    let action = |app: &mut App| {
        app.world_mut()
            .spawn(Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                ..Default::default()
            })
            .id()
    };
    let leading = action(app);
    let trailing: Vec<Entity> = (0..trailing_count).map(|_| action(app)).collect();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(200.0),
            ..Default::default()
        })
        .id();
    let mut bar = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(parent).with_children(|children| {
            let mut builder = Md3AppBar::new(title)
                .variant(Md3AppBarVariant::CenterAligned)
                .leading(leading);
            for entity in &trailing {
                builder = builder.trailing(*entity);
            }
            if let Some(subtitle) = subtitle {
                builder = builder.subtitle(subtitle);
            }
            bar = builder.spawn(children, &theme);
        });
    }
    app.world_mut().flush();
    for _ in 0..20 {
        app.update();
    }
    let title_entity = subtree(app, bar)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3AppBarTitle>()
                .is_some()
        })
        .expect("app bar title entity");
    let body = app
        .world()
        .entity(title_entity)
        .get::<ChildOf>()
        .expect("title body")
        .parent();
    let row = app
        .world()
        .entity(body)
        .get::<ChildOf>()
        .expect("toolbar row")
        .parent();
    let subtitle_entity = app
        .world()
        .entity(body)
        .get::<Children>()
        .expect("body children")
        .iter()
        .copied()
        .find(|entity| *entity != title_entity);
    (bar, body, title_entity, subtitle_entity, row)
}

/// Applied (post-truncation) string of a text entity.
fn text_of(app: &App, entity: Entity) -> String {
    use bevy::prelude::Text;
    app.world()
        .entity(entity)
        .get::<Text>()
        .expect("text entity")
        .0
        .clone()
}

/// Issue #120: a centre-aligned bar with title and subtitle shows
/// both lines, inside the bar, centred together vertically in the
/// toolbar row (as in the small variant), with the title centred on
/// the full toolbar width (NAV-03).
#[test]
fn centered_title_and_subtitle_lay_out_inside_the_bar_and_centre_vertically() {
    let mut app = test_app_with_ui();
    let (_bar, _body, title, subtitle, row) =
        spawn_measured_centered_bar(&mut app, "Workspace", Some("Material navigation"), 1);
    let subtitle = subtitle.expect("subtitle entity");
    let row_rect = laid_out_rect(&app, row);
    let title_rect = laid_out_rect(&app, title);
    let subtitle_rect = laid_out_rect(&app, subtitle);

    assert!(
        title_rect.size().x > 0.0 && title_rect.size().y > 0.0,
        "title lays out with a real size: {title_rect:?}"
    );
    assert!(
        subtitle_rect.size().x > 0.0 && subtitle_rect.size().y > 0.0,
        "subtitle lays out with a real size: {subtitle_rect:?}"
    );
    assert!(
        subtitle_rect.size().y < title_rect.size().y,
        "subtitle stays on one (smaller) line: {subtitle_rect:?} vs title {title_rect:?}"
    );
    assert!(
        subtitle_rect.min.y >= row_rect.min.y - 1.0 && subtitle_rect.max.y <= row_rect.max.y + 1.0,
        "subtitle lies inside the toolbar row: {subtitle_rect:?} in {row_rect:?}"
    );
    assert!(
        subtitle_rect.min.y >= title_rect.max.y - 0.5,
        "subtitle sits below the title: subtitle {subtitle_rect:?}, title {title_rect:?}"
    );
    let block_center_y = f32::midpoint(title_rect.min.y, subtitle_rect.max.y);
    assert_close(
        block_center_y,
        row_rect.center().y,
        2.0,
        "title and subtitle centred together on the toolbar row",
    );
    assert_close(
        title_rect.center().x,
        200.0,
        2.0,
        "title centred on the full toolbar width",
    );
    for text in [title, subtitle] {
        assert_close(
            painted_center_x(&app, text),
            200.0,
            8.0,
            "painted text centred on the full toolbar width",
        );
    }
}

/// Issue #120 guard: a centre-aligned bar without a subtitle centres
/// its single title line vertically in the toolbar row.
#[test]
fn centered_title_without_subtitle_centres_vertically() {
    let mut app = test_app_with_ui();
    let (_bar, _body, title, subtitle, row) =
        spawn_measured_centered_bar(&mut app, "Workspace", None, 1);
    assert!(subtitle.is_none(), "no subtitle spawned");
    let row_rect = laid_out_rect(&app, row);
    let title_rect = laid_out_rect(&app, title);
    assert!(
        title_rect.size().y > 0.0,
        "title lays out with a real height: {title_rect:?}"
    );
    assert_close(
        title_rect.center().y,
        row_rect.center().y,
        2.0,
        "lone title centred vertically in the toolbar row",
    );
}

/// Issues #10 + #120: a centre-aligned bar with a long title and a
/// long subtitle truncates both with an ellipsis and keeps them
/// inside the body box between the slots.
#[test]
fn centered_long_title_and_subtitle_ellipsise_between_the_slots() {
    let long_title = "A very long centred title that must never paint over the actions";
    let long_subtitle = "A very long supporting subtitle that must also ellipsise inside the bar";
    let mut app = test_app_with_ui();
    let (_bar, body, title, subtitle, _row) =
        spawn_measured_centered_bar(&mut app, long_title, Some(long_subtitle), 2);
    let subtitle = subtitle.expect("subtitle entity");

    let applied_title = text_of(&app, title);
    assert!(
        applied_title.ends_with('\u{2026}'),
        "long centred title ends in an ellipsis, got {applied_title:?}"
    );
    assert!(
        applied_title.len() < long_title.len(),
        "long centred title is truncated: {applied_title:?}"
    );
    let applied_subtitle = text_of(&app, subtitle);
    assert!(
        applied_subtitle.ends_with('\u{2026}'),
        "long centred subtitle ends in an ellipsis, got {applied_subtitle:?}"
    );
    assert!(
        applied_subtitle.len() > '\u{2026}'.len_utf8(),
        "long centred subtitle keeps a visible prefix before the ellipsis: {applied_subtitle:?}"
    );

    let body_rect = laid_out_rect(&app, body);
    let title_rect = laid_out_rect(&app, title);
    let subtitle_rect = laid_out_rect(&app, subtitle);
    assert!(
        subtitle_rect.size().x > 0.0 && subtitle_rect.size().y > 0.0,
        "truncated subtitle still lays out with a real size: {subtitle_rect:?}"
    );
    for (label, rect) in [("title", title_rect), ("subtitle", subtitle_rect)] {
        assert!(
            rect.min.x >= body_rect.min.x - 1.0 && rect.max.x <= body_rect.max.x + 1.0,
            "{label} stays inside the body box: {rect:?} vs body {body_rect:?}"
        );
    }
    assert!(
        body_rect.max.x <= 290.0,
        "body box ends before the trailing slots (288): {body_rect:?}"
    );
    assert!(
        body_rect.min.x >= 70.0,
        "body box starts after the leading slot (72): {body_rect:?}"
    );
}

/// Issue #120 in RTL: title and subtitle both lay out inside the
/// bar, centred together vertically, title on the full-width centre.
#[test]
fn centered_title_and_subtitle_centre_in_rtl() {
    let mut app = test_app_with_ui();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let (_bar, _body, title, subtitle, row) =
        spawn_measured_centered_bar(&mut app, "Workspace", Some("Material navigation"), 1);
    let subtitle = subtitle.expect("subtitle entity");
    let row_rect = laid_out_rect(&app, row);
    let title_rect = laid_out_rect(&app, title);
    let subtitle_rect = laid_out_rect(&app, subtitle);

    assert!(
        subtitle_rect.size().x > 0.0 && subtitle_rect.size().y > 0.0,
        "RTL subtitle lays out with a real size: {subtitle_rect:?}"
    );
    assert!(
        subtitle_rect.size().y < title_rect.size().y,
        "RTL subtitle stays on one line: {subtitle_rect:?} vs title {title_rect:?}"
    );
    assert!(
        subtitle_rect.min.y >= row_rect.min.y - 1.0 && subtitle_rect.max.y <= row_rect.max.y + 1.0,
        "RTL subtitle lies inside the toolbar row: {subtitle_rect:?} in {row_rect:?}"
    );
    let block_center_y = f32::midpoint(title_rect.min.y, subtitle_rect.max.y);
    assert_close(
        block_center_y,
        row_rect.center().y,
        2.0,
        "RTL title and subtitle centred together vertically",
    );
    assert_close(
        title_rect.center().x,
        200.0,
        2.0,
        "RTL title centred on the full toolbar width",
    );
    for text in [title, subtitle] {
        assert_close(
            painted_center_x(&app, text),
            200.0,
            8.0,
            "painted text centred on the full toolbar width",
        );
    }
}

/// Issues #10 + #120 in RTL: a long subtitle ends with an ellipsis and stays
/// inside the body box between the (mirrored) slots.
#[test]
fn centered_long_subtitle_is_shortened_in_rtl() {
    let long_subtitle = "A very long supporting subtitle that must also ellipsise inside the bar";
    let mut app = test_app_with_ui();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let (_bar, body, _title, subtitle, _row) =
        spawn_measured_centered_bar(&mut app, "Workspace", Some(long_subtitle), 2);
    let subtitle = subtitle.expect("subtitle entity");

    let applied = text_of(&app, subtitle);
    assert!(
        applied.ends_with('\u{2026}'),
        "long RTL subtitle ends in an ellipsis, got {applied:?}"
    );
    assert!(
        applied.len() > '\u{2026}'.len_utf8(),
        "long RTL subtitle keeps a visible prefix: {applied:?}"
    );
    let body_rect = laid_out_rect(&app, body);
    let subtitle_rect = laid_out_rect(&app, subtitle);
    assert!(
        subtitle_rect.size().x > 0.0,
        "truncated RTL subtitle lays out with a real width: {subtitle_rect:?}"
    );
    assert!(
        subtitle_rect.min.x >= body_rect.min.x - 1.0
            && subtitle_rect.max.x <= body_rect.max.x + 1.0,
        "RTL subtitle stays inside the body box: {subtitle_rect:?} vs body {body_rect:?}"
    );
}
