//! List tiles tests, split from `containment`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerCancel, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, JustifyContent, Node, Val};
use bevy::ui_widgets::{Activate, Button};

use bevy_ui_cupertino::components::containment::{
    CupertinoListTile, CupertinoListTileActivated, CupertinoListTileChevron,
    CupertinoListTileLeading, CupertinoListTileRoot, CupertinoListTileTapCompleted,
    CupertinoListTileText, CupertinoListTileTextRole, CupertinoListTileTrailing,
    CupertinoListTileVariant, LIST_TILE_LEADING_SIZE_DP, LIST_TILE_LEADING_TO_TITLE_DP,
    LIST_TILE_MIN_HEIGHT_WITH_SUBTITLE_DP, LIST_TILE_NOTCHED_LEADING_SIZE_DP,
    LIST_TILE_NOTCHED_LEADING_TO_TITLE_DP, LIST_TILE_NOTCHED_MIN_HEIGHT_DP,
    LIST_TILE_NOTCHED_MIN_HEIGHT_WITHOUT_LEADING_DP, LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE,
    LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE, LIST_TILE_SUBTITLE_FONT_SIZE,
    LIST_TILE_TITLE_TO_SUBTITLE_DP,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};

use super::common::{
    children_of, containment_test_app, descendants, descendants_with, find_descendant_with, theme,
};
use super::{activate, pointer, spawn_in_root};

/// Collects every event of type `$event` triggered on `$target`.
macro_rules! collect_events {
    ($app:ident, $target:expr, $event:ty) => {{
        let sink: Arc<Mutex<Vec<$event>>> = Arc::new(Mutex::new(Vec::new()));
        let handle = Arc::clone(&sink);
        $app.world_mut()
            .entity_mut($target)
            .observe(move |event: On<$event>| {
                handle.lock().unwrap().push((*event).clone());
            });
        sink
    }};
}

/// Builds a minimal hit description for direct pointer events.
fn hit_data() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

/// Triggers a pointer press on `entity` and runs one frame.
fn press_pointer(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

/// Triggers a pointer release on `entity` and runs one frame.
fn release_pointer(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

// ---------------------------------------------------------------------------
// List tiles
// ---------------------------------------------------------------------------

#[test]
fn list_tile_base_parts_and_geometry() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .leading("L")
            .subtitle("Subtitle")
            .additional_info("Info")
            .trailing_chevron(true)
            .spawn(commands, parent, theme)
    });

    let root = app.world().get::<CupertinoListTileRoot>(tile).unwrap();
    assert_eq!(root.variant, CupertinoListTileVariant::Base);
    assert!(root.enabled);

    let node = app.world().get::<Node>(tile).unwrap();
    assert_eq!(
        node.min_height,
        Val::Px(LIST_TILE_MIN_HEIGHT_WITH_SUBTITLE_DP)
    );
    assert_eq!(node.padding.left, Val::Px(20.0));
    assert_eq!(node.padding.right, Val::Px(14.0));

    let leading = find_descendant_with::<CupertinoListTileLeading>(&app, tile).unwrap();
    let leading_node = app.world().get::<Node>(leading).unwrap();
    assert_eq!(leading_node.width, Val::Px(LIST_TILE_LEADING_SIZE_DP));
    assert_eq!(leading_node.height, Val::Px(LIST_TILE_LEADING_SIZE_DP));

    assert!(descendants(&app, tile).into_iter().any(|entity| {
        app.world()
            .get::<Node>(entity)
            .is_some_and(|node| node.width == Val::Px(LIST_TILE_LEADING_TO_TITLE_DP))
    }));

    let roles: Vec<_> = descendants_with::<CupertinoListTileText>(&app, tile)
        .into_iter()
        .map(|entity| {
            app.world()
                .get::<CupertinoListTileText>(entity)
                .unwrap()
                .role
        })
        .collect();
    assert!(roles.contains(&CupertinoListTileTextRole::Title));
    assert!(roles.contains(&CupertinoListTileTextRole::Subtitle));
    assert!(roles.contains(&CupertinoListTileTextRole::AdditionalInfo));
    assert!(find_descendant_with::<CupertinoListTileChevron>(&app, tile).is_some());
    // The disclosure glyph is Flutter's thin `right_chevron`
    // (`list_tile.dart:407-411`), which flips at runtime in RTL
    // (WP-4/C-05, CUP-06) — not the thick `ChevronForward`.
    let chevron = find_descendant_with::<CupertinoListTileChevron>(&app, tile).unwrap();
    assert_eq!(
        app.world().get::<CupertinoIconGlyph>(chevron).unwrap().0,
        CupertinoIcon::RightChevron
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn list_tile_notched_geometry() {
    let mut app = containment_test_app();
    let with_leading = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::notched("Title")
            .leading("L")
            .spawn(commands, parent, theme)
    });
    let without_leading = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::notched("Title")
            .subtitle("Subtitle")
            .spawn(commands, parent, theme)
    });

    let node = app.world().get::<Node>(with_leading).unwrap();
    assert_eq!(node.min_height, Val::Px(LIST_TILE_NOTCHED_MIN_HEIGHT_DP));
    assert_eq!(node.padding.left, Val::Px(14.0));
    assert_eq!(node.padding.top, Val::ZERO);
    let leading = find_descendant_with::<CupertinoListTileLeading>(&app, with_leading).unwrap();
    assert_eq!(
        app.world().get::<Node>(leading).unwrap().width,
        Val::Px(LIST_TILE_NOTCHED_LEADING_SIZE_DP)
    );
    assert!(descendants(&app, with_leading).into_iter().any(|entity| {
        app.world()
            .get::<Node>(entity)
            .is_some_and(|node| node.width == Val::Px(LIST_TILE_NOTCHED_LEADING_TO_TITLE_DP))
    }));

    let node = app.world().get::<Node>(without_leading).unwrap();
    assert_eq!(
        node.min_height,
        Val::Px(LIST_TILE_NOTCHED_MIN_HEIGHT_WITHOUT_LEADING_DP)
    );
    assert_eq!(node.padding.left, Val::Px(28.0));
    assert_eq!(node.padding.top, Val::Px(10.0));

    let title = descendants_with::<CupertinoListTileText>(&app, without_leading)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListTileText>(*entity)
                .unwrap()
                .role
                == CupertinoListTileTextRole::Title
        })
        .unwrap();
    assert_eq!(
        app.world().get::<TextFont>(title).unwrap().font_size,
        FontSize::Px(LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE)
    );
    assert_eq!(
        app.world().get::<TextFont>(title).unwrap().weight,
        FontWeight::SEMIBOLD
    );
    let subtitle = descendants_with::<CupertinoListTileText>(&app, without_leading)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListTileText>(*entity)
                .unwrap()
                .role
                == CupertinoListTileTextRole::Subtitle
        })
        .unwrap();
    assert_eq!(
        app.world().get::<TextFont>(subtitle).unwrap().font_size,
        FontSize::Px(LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE)
    );

    // A base tile keeps the 12 pt subtitle and stacks it 3 dp under the title.
    let base = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .subtitle("Subtitle")
            .spawn(commands, parent, theme)
    });
    let texts = descendants_with::<CupertinoListTileText>(&app, base);
    let subtitle = texts
        .iter()
        .copied()
        .find(|entity| {
            app.world()
                .get::<CupertinoListTileText>(*entity)
                .unwrap()
                .role
                == CupertinoListTileTextRole::Subtitle
        })
        .unwrap();
    assert_eq!(
        app.world().get::<TextFont>(subtitle).unwrap().font_size,
        FontSize::Px(LIST_TILE_SUBTITLE_FONT_SIZE)
    );
    let title = texts
        .iter()
        .copied()
        .find(|entity| {
            app.world()
                .get::<CupertinoListTileText>(*entity)
                .unwrap()
                .role
                == CupertinoListTileTextRole::Title
        })
        .unwrap();
    let title_column = app.world().get::<ChildOf>(title).unwrap().parent();
    assert!(children_of(&app, title_column).iter().any(|entity| {
        app.world()
            .get::<Node>(*entity)
            .is_some_and(|node| node.height == Val::Px(LIST_TILE_TITLE_TO_SUBTITLE_DP))
    }));
}

#[test]
fn list_tile_trailing_icon_replaces_chevron() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Focus")
            .trailing_chevron(true)
            .trailing_icon(CupertinoIcon::Settings)
            .spawn(commands, parent, theme)
    });

    assert!(find_descendant_with::<CupertinoListTileChevron>(&app, tile).is_none());
    assert!(descendants(&app, tile).into_iter().any(|entity| {
        app.world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == CupertinoIcon::Settings.glyph())
    }));
}

#[test]
fn list_tile_activation_emits_event() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Tap me")
            .on_tap(true)
            .spawn(commands, parent, theme)
    });
    let events = collect_events!(app, tile, CupertinoListTileActivated);

    activate(&mut app, tile);

    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entity, tile);
}

#[test]
fn disabled_list_tile_emits_nothing() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Disabled")
            .enabled(false)
            .spawn(commands, parent, theme)
    });
    let events = collect_events!(app, tile, CupertinoListTileActivated);

    assert!(app.world().get::<Button>(tile).is_none());
    assert!(
        app.world()
            .get::<bevy::ui::InteractionDisabled>(tile)
            .is_some()
    );

    activate(&mut app, tile);
    press_pointer(&mut app, tile);

    assert!(events.lock().unwrap().is_empty());
    assert_eq!(
        app.world().get::<BackgroundColor>(tile).unwrap().0,
        Color::NONE
    );
}

#[test]
fn list_tile_press_state_layer() {
    // Flutter (`cupertino/list_tile.dart:375-388`): tap-down paints
    // the activated colour immediately, and it *stays* across the
    // release while the awaited `onTap` runs; only completion
    // (here: `CupertinoListTileTapCompleted`) restores idle.
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Press")
            .on_tap(true)
            .spawn(commands, parent, theme)
    });
    let theme = theme(&app);
    let activated = theme.resolved_color(&CupertinoColors::SYSTEM_GREY4);

    press_pointer(&mut app, tile);
    assert_eq!(
        app.world().get::<BackgroundColor>(tile).unwrap().0,
        activated
    );
    assert!(
        app.world()
            .get::<CupertinoListTileRoot>(tile)
            .unwrap()
            .tap_pending
    );

    release_pointer(&mut app, tile);
    assert_eq!(
        app.world().get::<BackgroundColor>(tile).unwrap().0,
        activated,
        "release alone does not clear the pressed state (awaited onTap)"
    );

    app.world_mut()
        .trigger(CupertinoListTileTapCompleted { entity: tile });
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(tile).unwrap().0,
        Color::NONE
    );
    assert!(
        !app.world()
            .get::<CupertinoListTileRoot>(tile)
            .unwrap()
            .tap_pending
    );
}

#[test]
fn list_tile_without_on_tap_is_plain_and_pointer_cancel_resets() {
    // WP-11/C47: without `on_tap` the tile is a plain child — no
    // `Button`, no `TabIndex` (Flutter `list_tile.dart:370-373`) —
    // and a press never paints. With `on_tap`, a `PointerCancel`
    // resets the pending press (Flutter `onTapCancel`).
    let mut app = containment_test_app();
    let plain = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Plain").spawn(commands, parent, theme)
    });
    assert!(!CupertinoListTile::new("x").has_on_tap());
    assert!(app.world().get::<Button>(plain).is_none());
    assert!(app.world().get::<TabIndex>(plain).is_none());
    press_pointer(&mut app, plain);
    assert_eq!(
        app.world().get::<BackgroundColor>(plain).unwrap().0,
        Color::NONE
    );

    let tappable = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Tap")
            .on_tap(true)
            .spawn(commands, parent, theme)
    });
    assert!(app.world().get::<Button>(tappable).is_some());
    assert_eq!(app.world().get::<TabIndex>(tappable), Some(&TabIndex(0)));
    press_pointer(&mut app, tappable);
    assert!(
        app.world()
            .get::<CupertinoListTileRoot>(tappable)
            .unwrap()
            .tap_pending
    );
    app.world_mut().trigger(PointerCancel {
        entity: tappable,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    assert!(
        !app.world()
            .get::<CupertinoListTileRoot>(tappable)
            .unwrap()
            .tap_pending,
        "PointerCancel resetted the pending press"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(tappable).unwrap().0,
        Color::NONE
    );
}

#[test]
fn list_tile_texts_carry_truncation_limits() {
    // WP-11/C48: title/subtitle/additional-info spawn with
    // foundation `UiTextLimits { max_lines: 1, Ellipsis }` and
    // `flex_shrink: 1` (Flutter `list_tile.dart:292-293,351-353`);
    // an explicit unlimited slot carries no limits component.
    use bevy_ui_cupertino::foundation::{UiTextLimits, UiTextOverflow};

    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .subtitle("Sub")
            .additional_info("Info")
            .spawn(commands, parent, theme)
    });
    let limited = descendants_with::<UiTextLimits>(&app, tile);
    assert_eq!(limited.len(), 3, "title, subtitle, additional info");
    for entity in &limited {
        let limits = app.world().get::<UiTextLimits>(*entity).unwrap();
        assert_eq!(limits.max_lines, Some(1));
        assert_eq!(limits.overflow, UiTextOverflow::Ellipsis);
        assert_eq!(app.world().get::<Node>(*entity).unwrap().flex_shrink, 1.0);
    }

    let unlimited = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .title_max_lines(0)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        descendants_with::<UiTextLimits>(&app, unlimited),
        Vec::<Entity>::new()
    );
}

#[test]
fn list_tile_entity_slots_space_between_and_stored_max_lines() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        let leading = commands.spawn(Node::default()).id();
        let trailing = commands.spawn(Node::default()).id();
        CupertinoListTile::notched("Title")
            .subtitle("Sub")
            .leading_entity(leading)
            .trailing_entity(trailing)
            .trailing_chevron(true)
            .title_max_lines(2)
            .subtitle_max_lines(0)
            .spawn(commands, parent, theme)
    });

    // Title column spreads title/subtitle (Flutter `spaceBetween`).
    let title_text = descendants_with::<CupertinoListTileText>(&app, tile)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListTileText>(*entity)
                .is_some_and(|text| text.role == CupertinoListTileTextRole::Title)
        })
        .expect("title text");
    let column = app.world().get::<ChildOf>(title_text).unwrap().parent();
    assert_eq!(
        app.world().get::<Node>(column).unwrap().justify_content,
        JustifyContent::SpaceBetween
    );

    // Stored line limits: title overridden to 2, subtitle 0 = unlimited,
    // additional-info keeps the Flutter default 1.
    let root_state = app.world().get::<CupertinoListTileRoot>(tile).unwrap();
    assert_eq!(root_state.title_max_lines, Some(2));
    assert_eq!(root_state.subtitle_max_lines, None);
    assert_eq!(root_state.additional_info_max_lines, Some(1));

    // Leading entity sits in the leading box; trailing entity carries
    // the trailing marker and wins over the chevron flag.
    let leading_box = descendants_with::<CupertinoListTileLeading>(&app, tile)
        .into_iter()
        .next()
        .expect("leading box");
    assert_ne!(children_of(&app, leading_box).len(), 0);
    let trailing = descendants_with::<CupertinoListTileTrailing>(&app, tile)
        .into_iter()
        .next()
        .expect("trailing entity");
    assert_eq!(app.world().get::<ChildOf>(trailing).unwrap().parent(), tile);
    assert!(
        descendants_with::<CupertinoListTileChevron>(&app, tile).is_empty(),
        "entity slot wins over the chevron"
    );
}

#[test]
fn tappable_tile_activates_immediately_on_short_tap() {
    // WP-11/C47 replaces the former 500 ms tap-hold gate: a short
    // tap activates right away (down-activation + pending state),
    // and `Activate` delivery is never duration-gated.
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Tap")
            .on_tap(true)
            .spawn(commands, parent, theme)
    });
    let events = collect_events!(app, tile, CupertinoListTileActivated);

    press_pointer(&mut app, tile);
    assert!(
        app.world()
            .get::<CupertinoListTileRoot>(tile)
            .unwrap()
            .tap_pending,
        "tap-down enters the pending pressed state immediately"
    );
    app.world_mut().trigger(Activate { entity: tile });
    app.update();
    assert_eq!(events.lock().unwrap().len(), 1, "short tap activates");
}

#[test]
#[allow(
    deprecated,
    reason = "exercises the deprecated tap_hold alias spelling"
)]
fn deprecated_tap_hold_alias_marks_tile_tappable() {
    // The deprecated alias no longer gates by duration; `true`
    // simply installs the tap presence bit.
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        #[allow(deprecated, reason = "alias compatibility check")]
        let builder = CupertinoListTile::new("Hold").tap_hold(true);
        builder.spawn(commands, parent, theme)
    });
    assert!(app.world().get::<Button>(tile).is_some());
    assert!(
        app.world()
            .get::<CupertinoListTileRoot>(tile)
            .unwrap()
            .on_tap
    );
}
