//! Context-menu live-text-scale and arbitrary-content tests
//! (CUP-22/CUP-23), split from `context_menu` for the LOC limit.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{Children, Val};
use bevy::text::{FontSize, TextFont};
use bevy::ui::Node;

use bevy_ui_cupertino::components::actions::{CupertinoContextMenu, CupertinoContextMenuAction};
use bevy_ui_cupertino::foundation::TextScaler;
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{actions_test_app, menu_state, node, root};
use super::spawn_menu;

/// Finds the spawned action row with `label` (mirrored from the
/// `context_menu` module's helper for the split).
fn find_action(app: &mut App, label: &str) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoContextMenuAction)>();
    let world = app.world();
    query
        .iter(world)
        .find(|(_, action)| action.label == label)
        .map(|(entity, _)| entity)
        .expect("action row")
}
/// Exact px font size of `entity` (CUP-22 assertions).
fn font_px(app: &App, entity: Entity) -> f32 {
    match app
        .world()
        .get::<TextFont>(entity)
        .expect("text font")
        .font_size
    {
        FontSize::Px(size) => size,
        other => panic!("expected px font size, got {other:?}"),
    }
}

/// Every `Text` string under `root` (depth-first stack order).
fn texts_under(app: &App, root: Entity) -> Vec<String> {
    use bevy::ui::widget::Text;
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = app.world().get::<Text>(entity) {
            out.push(text.0.clone());
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    out
}

/// The first entity under `root` carrying `Text` equal to `needle`.
fn text_entity_under(app: &App, root: Entity, needle: &str) -> Entity {
    use bevy::ui::widget::Text;
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = app.world().get::<Text>(entity)
            && text.0 == needle
        {
            return entity;
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
    panic!("text {needle:?} under {root:?}");
}

/// The three live-scaled text entities of a context menu (CUP-22):
/// `(preview label, first action row label, trailing icon)`. The
/// preview label is the text child of the preview surface (the
/// surface itself carries no `TextFont`); the row label/icon are the
/// row's children, classified by `CupertinoIconGlyph`.
fn menu_text_entities(app: &App, menu: Entity) -> (Entity, Entity, Entity) {
    let state = menu_state(app, menu);
    let surface = state.preview.expect("preview surface");
    let preview_label = app
        .world()
        .get::<Children>(surface)
        .expect("surface children")
        .iter()
        .next()
        .copied()
        .expect("preview label child");
    // The row belonging to *this* menu's sheet (both menus in the
    // CUP-22 test carry a "Copy" action): walk the sheet subtree.
    let mut stack = vec![state.sheet];
    let mut row = None;
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<CupertinoContextMenuAction>(entity)
            .is_some_and(|action| action.label == "Copy")
        {
            row = Some(entity);
            break;
        }
        if let Some(kids) = app.world().get::<Children>(entity) {
            stack.extend(kids.iter().copied());
        }
    }
    let row = row.expect("action row under the sheet");
    let kids: Vec<Entity> = app
        .world()
        .get::<Children>(row)
        .expect("row children")
        .iter()
        .copied()
        .collect();
    let icon = kids
        .iter()
        .copied()
        .find(|kid| app.world().get::<CupertinoIconGlyph>(*kid).is_some())
        .expect("trailing icon child");
    let label = kids
        .iter()
        .copied()
        .find(|kid| *kid != icon)
        .expect("row label child");
    (preview_label, label, icon)
}

#[test]
fn context_menu_text_live_scales_at_the_anchor() {
    // CUP-22 (Flutter `context_menu_action.dart:57-64` 16 pt action
    // style under the ambient `MediaQuery.textScaler`,
    // `widgets/media_query.dart`): preview/row/icon fonts re-derive
    // from their bound bases at `factor(anchor)` — including an
    // anchor held at authored size by a `TextScaler.no_scaling()`
    // ancestor (`painting/text_scaler.dart:32`) — instead of the
    // former hierarchy walk that wrote the preview *surface* (no
    // `TextFont`) and stopped at the sheet scroll wrapper.
    let mut app = actions_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let preview_base = app
        .world()
        .resource::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size;
    let parent = root(&mut app);
    let held_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((TextScaler::no_scaling(), Node::default()))
            .id()
    };
    let menu_spec = || {
        CupertinoContextMenu::new([
            CupertinoContextMenuAction::new("Copy").trailing_icon(CupertinoIcon::Plus)
        ])
        .preview("File")
    };
    let normal = spawn_menu(&mut app, parent, menu_spec());
    let held = spawn_menu(&mut app, held_parent, menu_spec());
    app.update();

    let (preview, label, icon) = menu_text_entities(&app, normal);
    assert_eq!(font_px(&app, preview), preview_base * 2.0, "preview at 2.0");
    assert_eq!(font_px(&app, label), 32.0, "row label 16 * 2.0");
    assert_eq!(font_px(&app, icon), 42.0, "trailing icon 21 * 2.0");
    let (preview, label, icon) = menu_text_entities(&app, held);
    assert_eq!(
        font_px(&app, preview),
        preview_base,
        "noScaling holds the preview at theme scale 2.0"
    );
    assert_eq!(font_px(&app, label), 16.0, "noScaling holds the row label");
    assert_eq!(font_px(&app, icon), 21.0, "noScaling holds the icon");

    // A live theme-scale edit re-derives every marked font from its
    // base (never back-computing a scaled size), and removing the
    // held scaler releases its menu onto the same factor.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 1.5;
    app.update();
    let (preview, label, icon) = menu_text_entities(&app, normal);
    assert_eq!(font_px(&app, preview), preview_base * 1.5);
    assert_eq!(font_px(&app, label), 24.0, "row label 16 * 1.5");
    assert_eq!(font_px(&app, icon), 31.5, "trailing icon 21 * 1.5");
    let (preview, _, _) = menu_text_entities(&app, held);
    assert_eq!(font_px(&app, preview), preview_base, "still held");

    app.world_mut()
        .entity_mut(held_parent)
        .remove::<TextScaler>();
    app.update();
    let (preview, label, icon) = menu_text_entities(&app, held);
    assert_eq!(
        font_px(&app, preview),
        preview_base * 1.5,
        "released preview"
    );
    assert_eq!(font_px(&app, label), 24.0, "released row label");
    assert_eq!(font_px(&app, icon), 31.5, "released icon");

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 1.0;
    app.update();
    let (preview, label, icon) = menu_text_entities(&app, normal);
    assert_eq!(font_px(&app, preview), preview_base, "round-trip preview");
    assert_eq!(font_px(&app, label), 16.0, "round-trip row label");
    assert_eq!(font_px(&app, icon), 21.0, "round-trip icon");
}

#[test]
fn context_menu_preview_and_action_accept_arbitrary_content() {
    // CUP-23: Flutter's preview `child: Widget`
    // (`cupertino/context_menu.dart:125,338-348`) and action
    // `child: Widget` (`cupertino/context_menu_action.dart:27-28`)
    // accept arbitrary subtrees at natural size — no imposed 44 dp
    // anchor minimum. The legacy string preview keeps its 44 dp
    // tap target (button minimum, `foundations/constants.rs:97`).
    use bevy::ui::widget::Text;
    use bevy_ui_cupertino::components::content::CupertinoWidgetContent;

    let mut app = actions_test_app();
    let parent = root(&mut app);
    let subtree = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(32.0),
            height: Val::Px(18.0),
            ..Node::default()
        })
        .id();
    let entity_menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Fallback")
            .content(CupertinoWidgetContent::text("Custom"))])
        .preview_content(CupertinoWidgetContent::entity(subtree)),
    );
    let text_menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .preview_content(CupertinoWidgetContent::text("Doc")),
    );
    let legacy_menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    app.update();

    // The entity subtree is re-parented under the preview surface.
    let surface = menu_state(&app, entity_menu)
        .preview
        .expect("preview surface");
    assert_eq!(
        app.world().get::<ChildOf>(subtree).map(ChildOf::parent),
        Some(surface),
        "entity preview content lives under the preview surface"
    );

    // Explicit-content anchors impose no 44 dp minimum; the legacy
    // string anchor keeps it.
    for menu in [entity_menu, text_menu] {
        let anchor_node = node(&app, menu);
        assert_ne!(anchor_node.min_width, Val::Px(44.0), "no imposed min width");
        assert_ne!(
            anchor_node.min_height,
            Val::Px(44.0),
            "no imposed min height"
        );
    }
    let legacy_node = node(&app, legacy_menu);
    assert_eq!(legacy_node.min_width, Val::Px(44.0));
    assert_eq!(legacy_node.min_height, Val::Px(44.0));

    let texts_of = |app: &App, root: Entity| -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Some(text) = app.world().get::<Text>(entity) {
                out.push(text.0.clone());
            }
            if let Some(children) = app.world().get::<Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        out
    };
    assert_eq!(
        texts_of(&app, text_menu),
        vec!["Doc".to_owned()],
        "text preview content replaces the preview label"
    );
    assert!(
        texts_of(&app, entity_menu).is_empty(),
        "entity preview content carries no text"
    );
    assert_eq!(
        texts_of(&app, legacy_menu),
        vec!["File".to_owned()],
        "legacy preview text unchanged"
    );

    // The action row renders the explicit content instead of the label.
    let row = find_action(&mut app, "Fallback");
    assert_eq!(
        texts_of(&app, row),
        vec!["Custom".to_owned()],
        "action content replaces the row label"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoContextMenuAction>(row)
            .expect("action component")
            .content,
        Some(CupertinoWidgetContent::text("Custom"))
    );
}

#[test]
fn context_menu_builder_replaces_preview_without_default_decoration() {
    // CUP-23: Flutter's `CupertinoContextMenu.builder`
    // (`cupertino/context_menu.dart:136-142,233-248`) is shown at all
    // times and overwrites the default preview animation — the
    // builder subtree owns its decoration, so the step system
    // scales the surface but never tweens the radius-12 clip / end
    // shadow onto it (the `_buildBuilder` path, `:730-735`, has no
    // default `Container`). The legacy string preview in the same
    // app still receives the full `12 * popup progress` radius
    // (`CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP`, `:461`).
    use std::sync::{Arc, Mutex};

    use bevy::ui::BorderRadius;
    use bevy::ui::widget::Text;

    use bevy_ui_cupertino::components::actions::CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP;
    use bevy_ui_cupertino::components::content::CupertinoWidgetContent;

    use super::open_menu_fully;

    let mut app = actions_test_app();
    let parent = root(&mut app);
    let progress_log = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&progress_log);
    let legacy = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    let built = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .preview("LegacyPreview")
            .preview_content(CupertinoWidgetContent::text("ContentPreview"))
            .preview_builder(move |commands, parent, progress| {
                log.lock().expect("progress log").push(progress);
                commands
                    .spawn((Text::new("Built"), Node::default(), ChildOf(parent)))
                    .id()
            }),
    );
    app.update();

    // One-shot spawn at the closed state: overall progress 0.0.
    assert_eq!(
        *progress_log.lock().expect("progress log"),
        vec![0.0f32],
        "builder called once with closed-state progress"
    );
    // Builder precedence: neither the legacy label nor the explicit
    // content renders; no imposed 44 dp anchor minimum.
    assert_eq!(
        texts_under(&app, built),
        vec!["Built".to_owned()],
        "builder subtree replaces preview/content"
    );
    let built_state = menu_state(&app, built);
    assert!(built_state.has_custom_preview_builder);
    let built_surface = built_state.preview.expect("builder preview surface");
    let built_root = text_entity_under(&app, built_surface, "Built");
    assert_eq!(
        app.world().get::<ChildOf>(built_root).map(ChildOf::parent),
        Some(built_surface),
        "builder root lives under the preview surface"
    );
    assert_ne!(
        node(&app, built).min_width,
        Val::Px(44.0),
        "builder anchor imposes no 44 dp minimum"
    );

    open_menu_fully(&mut app, legacy);
    open_menu_fully(&mut app, built);
    let legacy_surface = menu_state(&app, legacy)
        .preview
        .expect("legacy preview surface");
    match node(&app, legacy_surface).border_radius.top_left.x {
        Val::Px(radius) => assert!(
            (radius - CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP).abs() < 1e-3,
            "legacy preview reaches the radius-12 clip when open: {radius}"
        ),
        other => panic!("expected px radius, got {other:?}"),
    }
    assert_eq!(
        node(&app, built_surface).border_radius,
        BorderRadius::all(Val::Px(0.0)),
        "builder preview keeps its own (square) corners"
    );
}

#[test]
fn context_menu_explicit_text_content_live_scales() {
    // CUP-23 x CUP-22: adapter-spawned `Text` content binds the
    // preview / 16 pt action styles (`cupertino/context_menu_action.dart:57-64`),
    // so it takes the same live Dynamic-Type markers as the legacy
    // spawns — including the anchor-`TextScaler` factor, not just
    // the theme scale at spawn. Host-owned entity subtrees stay
    // unmarked at their authored size. The action `Text` root also
    // sits in Flutter's `Flexible(child:)` slot
    // (`context_menu_action.dart:128`), i.e. `flex_shrink: 1.0` like
    // the legacy label, while the host entity keeps its own node.
    use bevy::ui::widget::Text;

    use bevy_ui_cupertino::components::content::CupertinoWidgetContent;

    let mut app = actions_test_app();
    let parent = root(&mut app);
    let preview_base = app
        .world()
        .resource::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size;
    let host_text = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                Text::new("Host"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..TextFont::default()
                },
                // Authored shrink 0 (Bevy's `Node::default` shrink is
                // 1.0): the row spawn must leave host nodes untouched.
                Node {
                    flex_shrink: 0.0,
                    ..Node::default()
                },
            ))
            .id()
    };
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([
            CupertinoContextMenuAction::new("Copy").content(CupertinoWidgetContent::text("Custom")),
            CupertinoContextMenuAction::new("HostRow")
                .content(CupertinoWidgetContent::entity(host_text)),
        ])
        .preview_content(CupertinoWidgetContent::text("Doc")),
    );
    app.update();

    let doc = text_entity_under(&app, menu, "Doc");
    let row = find_action(&mut app, "Copy");
    let custom = text_entity_under(&app, row, "Custom");
    assert_eq!(font_px(&app, doc), preview_base, "preview content at 1.0");
    assert_eq!(font_px(&app, custom), 16.0, "action content 16 * 1.0");
    assert_eq!(font_px(&app, host_text), 13.0, "host entity authored size");
    assert_eq!(
        node(&app, custom).flex_shrink,
        1.0,
        "action Text content shrinks like the legacy label (Flexible)"
    );
    assert_ne!(
        node(&app, host_text).flex_shrink,
        1.0,
        "host entity node untouched"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    app.update();
    assert_eq!(font_px(&app, doc), preview_base * 2.0, "preview live 2.0");
    assert_eq!(font_px(&app, custom), 32.0, "action content 16 * 2.0");
    assert_eq!(font_px(&app, host_text), 13.0, "host entity not rescaled");
}

#[test]
fn context_menu_child_aliases_and_anchor_min_size_override() {
    // CUP-23: Flutter's parameter names (`child` on the menu and on
    // the action) alias the content builders, and the 44 dp anchor
    // minimum is an explicit opt-in/out around the legacy default
    // (44 dp on the string anchor, natural size for children).
    use bevy_ui_cupertino::components::content::CupertinoWidgetContent;

    let mut app = actions_test_app();
    let parent = root(&mut app);
    let child_menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("ChildCopy")
            .child(CupertinoWidgetContent::text("Custom"))])
        .child(CupertinoWidgetContent::text("Doc")),
    );
    let forced = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .preview_content(CupertinoWidgetContent::text("Doc"))
            .anchor_min_size_44(true),
    );
    let relaxed = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .preview("File")
            .anchor_min_size_44(false),
    );
    app.update();

    assert_eq!(
        texts_under(&app, child_menu),
        vec!["Doc".to_owned()],
        "menu child() renders as the preview"
    );
    let child_row = find_action(&mut app, "ChildCopy");
    assert_eq!(
        texts_under(&app, child_row),
        vec!["Custom".to_owned()],
        "action child() renders instead of its label"
    );
    assert_ne!(
        node(&app, child_menu).min_width,
        Val::Px(44.0),
        "child anchor has no imposed minimum"
    );
    assert_eq!(
        node(&app, forced).min_width,
        Val::Px(44.0),
        "opt-in min width"
    );
    assert_eq!(
        node(&app, forced).min_height,
        Val::Px(44.0),
        "opt-in min height"
    );
    assert_ne!(
        node(&app, relaxed).min_width,
        Val::Px(44.0),
        "opt-out drops the legacy minimum"
    );
    assert_ne!(
        node(&app, relaxed).min_height,
        Val::Px(44.0),
        "opt-out drops the legacy minimum height"
    );
    // The builder flag itself round-trips through the component.
    let forced_spec = app
        .world()
        .get::<CupertinoContextMenu>(forced)
        .expect("menu component");
    assert_eq!(forced_spec.anchor_min_size_44, Some(true));
    assert!(forced_spec.preview_builder.is_none());
}
