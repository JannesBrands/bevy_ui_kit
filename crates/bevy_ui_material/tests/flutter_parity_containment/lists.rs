use super::common::{children_of, close_enough, spawn_tree, test_app, test_app_with_ui};

use super::text_entries;
use bevy::app::App;

use bevy::ecs::entity::Entity;
use bevy::text::TextColor;

use bevy::ui::{AlignSelf, BackgroundColor, InteractionDisabled, Node, UiRect, Val};

use bevy_ui_material::components::containment::{
    Md3Divider, Md3DividerInset, Md3List, Md3ListItem, Md3ListItemIndex, Md3ListItemKind,
    Md3ListItemLines, Md3VisualDensity, ONE_LINE_HEIGHT_DP, THREE_LINE_HEIGHT_DP,
    TWO_LINE_HEIGHT_DP,
};
use bevy_ui_material::core::layout::{Md3Direction, Md3LayoutSpec, Md3SizeMode};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

use bevy_ui_foundation::ScrollOverscrollGlowEdge;
use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::{
    LayoutDirection, Md3IconId, Md3RippleState, Md3ScrollViewport, Md3Theme, Md3VirtualListState,
    SemanticToken, ThemeBackgroundColor, ThemeTextColor, material_symbol_glyph,
};

/// Collects the logical indices of all materialized list items.
fn item_indices(app: &mut App, list: Entity) -> Vec<usize> {
    let children = children_of(app, list);
    let world = app.world_mut();
    let mut query = world.query::<&Md3ListItemIndex>();
    let world = &*world;
    children
        .iter()
        .filter_map(|child| query.get(world, *child).ok().map(|index| index.0))
        .collect()
}

/// Ports `ListTile geometry (LTR)` from `test/list_tile_test.dart`.
#[test]
fn list_item_line_heights_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut items = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for lines in Md3ListItemLines::ALL {
            items.push(
                Md3ListItem::<()>::new()
                    .lines(lines)
                    .headline("Headline")
                    .spawn(parent, &theme),
            );
        }
    });

    let heights = [ONE_LINE_HEIGHT_DP, TWO_LINE_HEIGHT_DP, THREE_LINE_HEIGHT_DP];
    let tiers = Md3ListItemLines::ALL.into_iter().zip(heights);
    for (item, (lines, height)) in items.iter().copied().zip(tiers) {
        assert!(close_enough(lines.height_dp(), height, 1e-3));
        let node = app.world().get::<Node>(item).expect("item node");
        // Flutter height is `max(targetHeight, contentHeight + padding)`
        // (`list_tile.dart:1620`): the tier is the minimum, never tight.
        assert_eq!(node.height, Val::Auto);
        assert_eq!(node.min_height, Val::Px(height));
        assert!(close_enough(node.flex_shrink, 0.0, 1e-3));
    }
}

/// Ports `ListTile with disabled feedback` from `test/list_tile_test.dart`.
#[test]
fn list_item_disabled_state_matches_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        item = Md3ListItem::<()>::new()
            .headline("Disabled")
            .disabled(true)
            .spawn(parent, &theme);
    });

    assert!(app.world().get::<Md3Disabled>(item).is_some());
    assert!(app.world().get::<InteractionDisabled>(item).is_some());
    let interaction = app
        .world()
        .get::<bevy_ui_material::Md3InteractionState>(item)
        .expect("interaction state");
    assert!(interaction.disabled);
    let a11y = app.world().get::<Md3A11yMeta>(item).expect("item a11y");
    assert_eq!(a11y.role, Md3A11yRole::ListItem);
    assert!(a11y.disabled);
}

/// Ports `CarouselView.builder creates items lazily` from
/// `test/carousel_test.dart` for the list windowing equivalent.
#[test]
fn list_virtualizes_long_lists() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut list = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        list = Md3List::new()
            .virtualized(10_000, ONE_LINE_HEIGHT_DP, 2)
            .viewport_height(600.0)
            .spawn(parent, &theme);
    });

    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .expect("virtual state");
    assert_eq!(state.total_items, 10_000);
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(list)
        .expect("scroll viewport");
    assert!(close_enough(viewport.content_size.y, 560_000.0, 1e-3));

    let indices = item_indices(&mut app, list);
    assert_ne!(indices, [] as [usize; 0]);
    assert!(
        indices.len() < 100,
        "only the visible window is materialized"
    );
    assert_eq!(indices.first(), Some(&0));
    assert!(
        indices.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "materialized indices stay contiguous"
    );
}

/// Ports `ListTile font size` from `test/list_tile_test.dart`, where the
/// subtitle uses `bodyMedium` at 14 sp.
#[test]
fn list_item_subtitle_uses_body_medium() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        item = Md3ListItem::<()>::new()
            .headline("Title")
            .supporting_text("Subtitle")
            .spawn(parent, &theme);
    });

    let entries = text_entries(&app, item);
    let subtitle = entries
        .iter()
        .find(|entry| entry.1 == "Subtitle")
        .expect("subtitle text");
    assert!(
        close_enough(subtitle.2, 14.0, 1e-3),
        "Flutter subtitle is 14 sp, got {}",
        subtitle.2
    );
}

/// Ports `selected, enabled ListTile default icon color` from
/// `test/list_tile_test.dart`, where selection tints foreground with
/// `ColorScheme.primary` and leaves the tile transparent.
#[test]
fn list_item_selected_uses_primary_like_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        item = Md3ListItem::<()>::new()
            .selected(true)
            .headline("Selected")
            .spawn(parent, &theme);
    });

    assert!(app.world().get::<Md3Selected>(item).is_some());
    let entries = text_entries(&app, item);
    let title = entries
        .iter()
        .find(|entry| entry.1 == "Selected")
        .expect("title text");
    assert_eq!(
        app.world().get::<ThemeTextColor>(title.0),
        Some(&ThemeTextColor::new(SemanticToken::Primary))
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(item),
        Some(&BackgroundColor(scheme.color(SemanticToken::Surface)))
    );
}

/// Ports the gallery demo's selection treatment for `_ContainmentList`
/// (`containment.dart:1392-1406,1417-1431`): selecting a one-, two-, or
/// three-line (or segmented) item changes only the headline and supporting
/// text colours (`onSurface`/`onSurfaceVariant` → `primary`); the tile
/// background stays `surface` and the leading/trailing slots stay
/// `onSurfaceVariant` in both states. Sources: Flutter's M3 defaults
/// resolve both `tileColor` and `selectedTileColor` to transparent
/// (`list_tile.dart:826-829` falls back to `defaults.tileColor`, `:1831`),
/// so the demo's backing `Material` colour (`surface`) shows through
/// selected and unselected alike, and the demo's explicit slot style
/// (`slotColor`) never turns `primary`.
#[test]
fn list_item_selection_tints_text_only_never_background_or_slots() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut selected_items = Vec::new();
    let mut unselected_items = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for lines in Md3ListItemLines::ALL {
            for selected in [true, false] {
                let item = Md3ListItem::<()>::new()
                    .lines(lines)
                    .selected(selected)
                    .headline("Headline")
                    .supporting_text("Supporting")
                    .leading("L")
                    .trailing("T")
                    .spawn(parent, &theme);
                if selected {
                    selected_items.push(item);
                } else {
                    unselected_items.push(item);
                }
            }
        }
        // The segmented sibling in the same demo block shares the pattern.
        for selected in [true, false] {
            let item = Md3ListItem::<()>::new()
                .kind(Md3ListItemKind::Segmented)
                .lines(Md3ListItemLines::TwoLine)
                .selected(selected)
                .headline("Headline")
                .supporting_text("Supporting")
                .leading("L")
                .trailing("T")
                .spawn(parent, &theme);
            if selected {
                selected_items.push(item);
            } else {
                unselected_items.push(item);
            }
        }
    });

    let text_token = |app: &App, item: Entity, text: &str| {
        let entity = text_entries(app, item)
            .iter()
            .find(|entry| entry.1 == text)
            .map_or_else(|| panic!("{text} text"), |entry| entry.0);
        (
            *app.world()
                .get::<ThemeTextColor>(entity)
                .expect("theme text colour"),
            app.world().get::<TextColor>(entity).expect("text colour").0,
        )
    };

    for (selected, items) in [(true, &selected_items), (false, &unselected_items)] {
        let headline_token = if selected {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurface
        };
        let supporting_token = if selected {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurfaceVariant
        };
        for item in items {
            // The container never changes with selection.
            assert_eq!(
                app.world().get::<BackgroundColor>(*item),
                Some(&BackgroundColor(scheme.color(SemanticToken::Surface))),
                "selected={selected}: tile background stays surface"
            );
            assert_eq!(
                app.world().get::<ThemeBackgroundColor>(*item),
                Some(&ThemeBackgroundColor::new(SemanticToken::Surface)),
                "selected={selected}: tile background token stays surface"
            );
            assert_eq!(
                app.world()
                    .get::<Md3RippleState>(*item)
                    .expect("ripple state")
                    .base_token,
                SemanticToken::Surface,
                "selected={selected}: ripple base stays surface"
            );
            // Only the headline and supporting text change colour.
            assert_eq!(
                text_token(&app, *item, "Headline"),
                (
                    ThemeTextColor::new(headline_token),
                    scheme.color(headline_token)
                ),
                "selected={selected}: headline"
            );
            assert_eq!(
                text_token(&app, *item, "Supporting"),
                (
                    ThemeTextColor::new(supporting_token),
                    scheme.color(supporting_token)
                ),
                "selected={selected}: supporting"
            );
            // The slots keep `onSurfaceVariant` in both states.
            for slot in ["L", "T"] {
                assert_eq!(
                    text_token(&app, *item, slot),
                    (
                        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                        scheme.color(SemanticToken::OnSurfaceVariant)
                    ),
                    "selected={selected}: slot {slot}"
                );
            }
        }
    }
    assert_eq!(selected_items.len(), unselected_items.len());
    for (selected_item, unselected_item) in selected_items.iter().zip(&unselected_items) {
        assert_eq!(
            app.world().get::<BackgroundColor>(*selected_item),
            app.world().get::<BackgroundColor>(*unselected_item),
            "selected and unselected tiles share one background"
        );
    }
}

/// Ports the M3 `ListTile` geometry defaults from `list_tile.dart`:
/// directional `contentPadding` start 16 / end 24 (`:1819`),
/// `horizontalTitleGap` 16 (`:1029`), `minLeadingWidth` 24 (`:1820`), the
/// 32 dp trailing reserve (`:1601-1603`), and slot text in `labelSmall`
/// (`:1840`).
#[test]
fn list_item_directional_padding_gap_and_slot_reserves_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        item = Md3ListItem::<()>::new()
            .headline("Title")
            .leading("L")
            .trailing("T")
            .spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(item).expect("item node");
    assert_eq!(node.padding.left, Val::Px(16.0), "start padding 16");
    assert_eq!(node.padding.right, Val::Px(24.0), "end padding 24");
    assert_eq!(node.column_gap, Val::Px(16.0), "horizontalTitleGap 16");
    assert_eq!(node.flex_direction, bevy::ui::FlexDirection::Row);

    let spec = app.world().get::<Md3LayoutSpec>(item).expect("layout spec");
    assert_eq!(spec.direction, Md3Direction::Row);
    assert_eq!(spec.height, Md3SizeMode::Fit);
    assert_eq!(spec.min_height, Some(ONE_LINE_HEIGHT_DP));
    assert_eq!(spec.gap_dp, 16.0);
    assert_eq!(spec.padding.left, 16.0);
    assert_eq!(spec.padding.right, 24.0);

    let children = children_of(&app, item);
    assert_eq!(children.len(), 3, "leading slot, content, trailing slot");
    let leading_node = app.world().get::<Node>(children[0]).expect("leading slot");
    assert_eq!(
        leading_node.min_width,
        Val::Px(24.0),
        "minLeadingWidth 24 reserves the title start"
    );
    let trailing_node = app.world().get::<Node>(children[2]).expect("trailing slot");
    assert_eq!(
        trailing_node.min_width,
        Val::Px(16.0),
        "trailing reserve 32 minus the 16 dp gap"
    );

    let entries = text_entries(&app, item);
    for slot_text in ["L", "T"] {
        let entry = entries
            .iter()
            .find(|entry| entry.1 == slot_text)
            .expect("slot text");
        assert!(
            close_enough(entry.2, 11.0, 1e-3),
            "slot {slot_text} paints in labelSmall (11 sp), got {}",
            entry.2
        );
    }
}

/// Ports `VisualDensity` and `minTileHeight` from `list_tile.dart`:
/// compact density shortens the tier by 8 dp and the gap to 12 dp
/// (`:1407,1493-1500`, `theme_data.dart:3307`), while an explicit
/// `minTileHeight` replaces the tier (`:1503`).
#[test]
fn list_item_visual_density_and_min_tile_height_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut compact = Entity::PLACEHOLDER;
    let mut explicit = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        compact = Md3ListItem::<()>::new()
            .visual_density(Md3VisualDensity::COMPACT)
            .headline("Compact")
            .spawn(parent, &theme);
        explicit = Md3ListItem::<()>::new()
            .visual_density(Md3VisualDensity::COMPACT)
            .min_tile_height(64.0)
            .headline("Explicit")
            .spawn(parent, &theme);
    });

    let compact_node = app.world().get::<Node>(compact).expect("compact item");
    assert_eq!(compact_node.height, Val::Auto);
    assert_eq!(compact_node.min_height, Val::Px(48.0), "56 - 2*4 density");
    assert_eq!(compact_node.column_gap, Val::Px(12.0), "16 - 2*2 gap");

    let explicit_node = app.world().get::<Node>(explicit).expect("explicit item");
    assert_eq!(
        explicit_node.min_height,
        Val::Px(64.0),
        "minTileHeight replaces the density-adjusted tier"
    );
}

/// Ports Flutter's arbitrary `leading`/`trailing` widgets
/// (`list_tile.dart:390-460`): a pre-spawned entity reparents into its
/// slot, an icon name renders its Material Symbols glyph, and the entity
/// wins over icon and text sources for the same slot.
#[test]
fn list_item_icon_and_entity_slots_reparent_into_the_tile() {
    use bevy::ecs::hierarchy::ChildOf;

    let mut app = test_app();
    let theme = Md3Theme::default();
    let host_slot = app.world_mut().spawn(Node::default()).id();
    let mut item = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        item = Md3ListItem::<()>::new()
            .headline("Title")
            .leading("ignored text")
            .leading_icon(Md3IconId::Home)
            .leading_entity(host_slot)
            .trailing_icon("settings")
            .spawn(parent, &theme);
    });

    let children = children_of(&app, item);
    assert_eq!(
        app.world().get::<ChildOf>(host_slot).map(ChildOf::parent),
        Some(children[0]),
        "the leading entity is reparented under the leading slot container"
    );
    assert!(
        text_entries(&app, item)
            .iter()
            .all(|entry| entry.1 != "ignored text"),
        "the entity source wins over the icon and text sources"
    );
    let settings_glyph = material_symbol_glyph(&Md3IconId::Settings);
    assert!(
        text_entries(&app, item)
            .iter()
            .any(|entry| entry.1 == settings_glyph),
        "the trailing icon name renders its glyph"
    );
    let trailing_slot = app
        .world()
        .get::<Node>(children[2])
        .expect("trailing slot node");
    assert_eq!(trailing_slot.min_width, Val::Px(16.0));
}

/// Ports `tileColor`/`selectedTileColor` resolution from
/// `list_tile.dart:824-830`: unselected tiles read `tileColor`, selected
/// tiles read `selectedTileColor`, and an explicit colour carries no
/// theme mirror.
#[test]
fn list_item_tile_color_overrides_match_flutter_resolution() {
    use bevy::color::Color;

    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let red = Color::srgb(0.8, 0.1, 0.1);
    let blue = Color::srgb(0.1, 0.1, 0.8);
    let mut plain = Entity::PLACEHOLDER;
    let mut chosen = Entity::PLACEHOLDER;
    let mut selected_plain = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        plain = Md3ListItem::<()>::new()
            .tile_color(red)
            .headline("Plain")
            .spawn(parent, &theme);
        chosen = Md3ListItem::<()>::new()
            .tile_color(red)
            .selected_tile_color(blue)
            .selected(true)
            .headline("Chosen")
            .spawn(parent, &theme);
        selected_plain = Md3ListItem::<()>::new()
            .tile_color(red)
            .selected(true)
            .headline("Selected")
            .spawn(parent, &theme);
    });

    assert_eq!(
        app.world().get::<BackgroundColor>(plain),
        Some(&BackgroundColor(red))
    );
    assert!(
        app.world().get::<ThemeBackgroundColor>(plain).is_none(),
        "an explicit colour is not repainted by theme syncs"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(chosen),
        Some(&BackgroundColor(blue)),
        "selected tiles read selectedTileColor"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(selected_plain),
        Some(&BackgroundColor(scheme.color(SemanticToken::Surface))),
        "a selected tile without selectedTileColor keeps the crate surface default"
    );
}

/// Ports the tile-height rule `max(targetHeight, content + padding)`
/// (`list_tile.dart:1510-1520,1620`): under a real layout, content taller
/// than the one-line tier grows the tile beyond 56 dp instead of
/// overflowing a tight height. The tall content here is an 80 dp leading
/// subtree (a wrapping headline takes the same content-height path; the
/// headless harness loads no font to wrap it with).
#[test]
fn list_item_grows_past_its_tier_when_content_is_taller() {
    use bevy::ui::{ComputedNode, FlexDirection, Node, Val};

    let mut app = test_app_with_ui();
    let theme = Md3Theme::default();
    let tall_slot = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(24.0),
            height: Val::Px(80.0),
            ..Node::default()
        })
        .id();
    let mut item = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(600.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            })
            .id();
        commands.entity(root).with_children(|parent| {
            item = Md3ListItem::<()>::new()
                .headline("Title")
                .leading_entity(tall_slot)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }

    let computed = app
        .world()
        .get::<ComputedNode>(item)
        .expect("computed item");
    let laid_out_height = computed.size().y * computed.inverse_scale_factor;
    assert!(
        laid_out_height > ONE_LINE_HEIGHT_DP,
        "tall content grows the tile past the 56 dp tier, got {laid_out_height}"
    );
    assert!(
        close_enough(laid_out_height, 80.0, 1.0),
        "the tile height follows the 80 dp content, got {laid_out_height}"
    );
}

/// Ports Flutter's baseline placement for tiles with a subtitle
/// (`list_tile.dart:1622-1656`): the content column hangs from the ideal
/// title top instead of centring, while a subtitle-free tile keeps the
/// centred title (`:1619-1621`). Dense three-line tiles enter the compact
/// fallback and also reserve the bottom minimum padding.
#[test]
fn list_item_with_subtitle_uses_flutter_baseline_offsets() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut two_line = Entity::PLACEHOLDER;
    let mut title_only = Entity::PLACEHOLDER;
    let mut dense_three = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        two_line = Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::TwoLine)
            .headline("Title")
            .supporting_text("Subtitle")
            .spawn(parent, &theme);
        title_only = Md3ListItem::<()>::new()
            .headline("Title only")
            .spawn(parent, &theme);
        dense_three = Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::ThreeLine)
            .dense(true)
            .headline("Title")
            .supporting_text("Subtitle")
            .spawn(parent, &theme);
    });

    let content_node = |app: &App, item: Entity| {
        let content = children_of(app, item)[0];
        app.world()
            .get::<Node>(content)
            .expect("content node")
            .clone()
    };

    // Two-line standard: baselines 32/52 (`list_tile.dart:1630-1632`) with
    // token baselines 18/15 give ideal tops 13.5/37.5, i.e. a 0 dp gap.
    let node = content_node(&app, two_line);
    assert_eq!(node.align_self, AlignSelf::FlexStart);
    assert_eq!(node.margin.top, Val::Px(13.5));
    assert_eq!(node.margin.bottom, Val::ZERO);
    assert_eq!(node.row_gap, Val::Px(0.0));

    // Without supporting text the title block stays centred by the row.
    let node = content_node(&app, title_only);
    assert_eq!(node.align_self, AlignSelf::Auto);
    assert_eq!(node.margin, UiRect::ZERO);
    assert_eq!(node.row_gap, Val::Px(2.0));

    // Dense three-line targets 22/42 compact to the 8 dp minimum padding
    // on both edges (`list_tile.dart:1641-1656`).
    let node = content_node(&app, dense_three);
    assert_eq!(node.align_self, AlignSelf::FlexStart);
    assert_eq!(node.margin.top, Val::Px(8.0));
    assert_eq!(node.margin.bottom, Val::Px(8.0));
    assert_eq!(node.row_gap, Val::Px(0.0));
}

/// Ports `ListTile.divideTiles` (`list_tile.dart:782-805`): a divider
/// between every pair of tiles, never before the first or after the last,
/// and none for a single-item list. The default (no opt-in) spawns none.
#[test]
fn list_divide_tiles_inserts_dividers_between_items_only() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut divided = Entity::PLACEHOLDER;
    let mut plain = Entity::PLACEHOLDER;
    let mut single = Entity::PLACEHOLDER;
    let mut gapped = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        divided = Md3List::new()
            .items(3)
            .divide_tiles(true)
            .spawn(parent, &theme);
        plain = Md3List::new().items(3).spawn(parent, &theme);
        single = Md3List::new()
            .items(1)
            .divide_tiles(true)
            .spawn(parent, &theme);
        gapped = Md3List::new()
            .items(3)
            .gap(4.0)
            .divide_tiles(true)
            .spawn(parent, &theme);
    });

    let is_divider = |app: &App, entity: Entity| app.world().get::<Md3Divider>(entity).is_some();
    // WP-24-9: the root also carries the overscroll glow edge
    // overlays; row/divider enumeration skips them.
    let row_children = |app: &App, list: Entity| -> Vec<Entity> {
        children_of(app, list)
            .into_iter()
            .filter(|child| {
                app.world()
                    .get::<ScrollOverscrollGlowEdge>(*child)
                    .is_none()
            })
            .collect()
    };
    let children = row_children(&app, divided);
    assert_eq!(children.len(), 5, "item, divider, item, divider, item");
    assert!(!is_divider(&app, children[0]));
    assert!(is_divider(&app, children[1]));
    assert!(!is_divider(&app, children[2]));
    assert!(is_divider(&app, children[3]));
    assert!(!is_divider(&app, children[4]));
    assert_eq!(
        app.world().get::<Md3ListItemIndex>(children[4]),
        Some(&Md3ListItemIndex(2))
    );

    // The scroll extent counts each divider's 16 dp box:
    // 3 * 56 + 2 * 16 = 200 (gap defaults to 0).
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(divided)
        .expect("scroll viewport");
    assert!(close_enough(viewport.content_size.y, 200.0, 1e-3));

    // Default off: no divider rows, extent is the plain tiers.
    let children = row_children(&app, plain);
    assert_eq!(children.len(), 3);
    assert!(children.iter().all(|child| !is_divider(&app, *child)));
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(plain)
        .expect("plain scroll viewport");
    assert!(close_enough(viewport.content_size.y, 168.0, 1e-3));

    // One item: the helper returns its input unchanged.
    assert_eq!(row_children(&app, single).len(), 1);

    // With a 4 dp gap each divider adds its extent plus one extra
    // adjacency: 168 + 2 * 4 + 2 * (16 + 4) = 216.
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(gapped)
        .expect("gapped scroll viewport");
    assert!(close_enough(viewport.content_size.y, 216.0, 1e-3));
}

/// `divideTiles` divider insets are directional: an inset divider keeps
/// its start inset on the physical right in RTL (the divider spawn's own
/// `effective_insets` resolution, `divider.dart` indent/endIndent).
#[test]
fn list_divide_tiles_divider_insets_follow_rtl() {
    let mut app = test_app();
    let ltr_theme = Md3Theme::default();
    let mut rtl_theme = Md3Theme::default();
    rtl_theme.set_direction(LayoutDirection::Rtl);
    let inset_divider = || Md3Divider::new().inset(Md3DividerInset::Inset);
    let mut ltr_list = Entity::PLACEHOLDER;
    let mut rtl_list = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        ltr_list = Md3List::new()
            .items(2)
            .divide_tiles(true)
            .divider(inset_divider())
            .spawn(parent, &ltr_theme);
        rtl_list = Md3List::new()
            .items(2)
            .divide_tiles(true)
            .divider(inset_divider())
            .spawn(parent, &rtl_theme);
    });

    let divider_margin = |app: &App, list: Entity| {
        // The first divider row (overscroll glow overlays are not rows).
        let divider = children_of(app, list)
            .into_iter()
            .find(|child| app.world().get::<Md3Divider>(*child).is_some())
            .expect("divider row");
        app.world()
            .get::<Node>(divider)
            .expect("divider node")
            .margin
    };
    assert_eq!(divider_margin(&app, ltr_list).left, Val::Px(16.0));
    assert_eq!(divider_margin(&app, ltr_list).right, Val::ZERO);
    assert_eq!(divider_margin(&app, rtl_list).right, Val::Px(16.0));
    assert_eq!(divider_margin(&app, rtl_list).left, Val::ZERO);
}
