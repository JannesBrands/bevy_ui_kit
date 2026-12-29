//! List sections tests, split from `containment`.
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

use bevy::app::App;
use bevy::asset::{Assets, Handle};
use bevy::color::Alpha as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::text::{Font, FontSize, FontSource, TextFont};
use bevy::ui::{BackgroundColor, Node, Overflow, Val};

use bevy_ui_cupertino::components::containment::{
    CupertinoContainmentPlugin, CupertinoExpansionTile, CupertinoExpansionTileState,
    CupertinoHairline, CupertinoListSection, CupertinoListSectionClipBehavior,
    CupertinoListSectionRoot, CupertinoListSectionRows, CupertinoListSectionText,
    CupertinoListSectionTextRole, CupertinoListSectionVariant, CupertinoListTile, CupertinoSheet,
    LIST_SECTION_BASE_ADDITIONAL_DIVIDER_MARGIN_DP, LIST_SECTION_BASE_DIVIDER_MARGIN_DP,
    LIST_SECTION_HEADER_FONT_SIZE, LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP,
    LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP,
    LIST_SECTION_INSET_DIVIDER_MARGIN_DP, LIST_SECTION_INSET_GROUPED_MARGIN_DP,
    LIST_SECTION_INSET_GROUPED_RADIUS_DP, LIST_SECTION_INSET_HEADER_FONT_SIZE,
    LIST_SECTION_TOP_MARGIN_DP,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{
    containment_test_app, descendants, descendants_with, find_descendant_with, theme,
};
use super::spawn_in_root;

// ---------------------------------------------------------------------------
// List sections
// ---------------------------------------------------------------------------

#[test]
fn list_section_labels_bind_registry_font_when_spawned_after_startup() {
    // Like the tile texts, section labels spawn in the ambient font
    // (no registry access at spawn) and the gated section font sync
    // binds the registered family on their first pass; the app
    // updates before the spawn consume the startup theme change, so
    // only the Added gate can project here.
    let mut app = containment_test_app();
    app.world_mut().init_resource::<Assets<Font>>();
    let handle: Handle<Font> =
        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
            ));
    app.insert_resource(
        CupertinoFontRegistry::new().with_system_fonts(handle.clone(), handle.clone()),
    );
    app.update();
    app.update();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::new()
            .header("Connectivity")
            .row(CupertinoListTile::new("First"))
            .spawn(commands, parent, theme)
    });
    app.update();
    let header = descendants_with::<CupertinoListSectionText>(&app, section)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListSectionText>(*entity)
                .unwrap()
                .role
                == CupertinoListSectionTextRole::Header
        })
        .expect("section header");
    assert_eq!(
        app.world().get::<TextFont>(header).unwrap().font,
        FontSource::Handle(handle)
    );

    // Idle frames stay write-free for the settled label and root.
    let ticks = |app: &App| {
        (
            app.world()
                .entity(header)
                .get_change_ticks::<TextFont>()
                .unwrap()
                .changed,
            app.world()
                .entity(header)
                .get_change_ticks::<bevy::text::LetterSpacing>()
                .unwrap()
                .changed,
            app.world()
                .entity(header)
                .get_change_ticks::<bevy::text::TextColor>()
                .unwrap()
                .changed,
            app.world()
                .entity(section)
                .get_change_ticks::<CupertinoListSectionRoot>()
                .unwrap()
                .changed,
        )
    };
    let settled = ticks(&app);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        settled,
        ticks(&app),
        "settled section labels stay write-free"
    );
}

#[test]
fn list_section_roots_size_to_content_when_stacked() {
    // Flutter's section `Column` (`cupertino/list_section.dart:503`)
    // gives its non-flex children unbounded height, so stacked
    // sections each size to their content even in a definite-height
    // parent — a percentage height on the root would make every
    // section ask for the full parent height instead.
    let mut app = containment_test_app();
    let first = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::new()
            .row(CupertinoListTile::new("First"))
            .spawn(commands, parent, theme)
    });
    let second = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::new()
            .row(CupertinoListTile::new("Second"))
            .spawn(commands, parent, theme)
    });
    for section in [first, second] {
        assert_eq!(
            app.world().get::<Node>(section).unwrap().height,
            Val::Auto,
            "stacked sections size to content, not the parent height"
        );
    }
}

#[test]
fn list_section_base_geometry_and_dividers() {
    let mut app = containment_test_app();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::new()
            .row(CupertinoListTile::new("First"))
            .row(CupertinoListTile::new("Second"))
            .spawn(commands, parent, theme)
    });

    assert_eq!(
        app.world()
            .get::<CupertinoListSectionRoot>(section)
            .unwrap()
            .variant,
        CupertinoListSectionVariant::Base
    );
    let group =
        find_descendant_with::<CupertinoListSectionRows>(&app, section).expect("rows group");
    assert_eq!(
        app.world()
            .get::<CupertinoListSectionRows>(group)
            .unwrap()
            .variant,
        CupertinoListSectionVariant::Base
    );
    assert_eq!(
        app.world()
            .get::<Node>(group)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(0.0)
    );

    let nodes: Vec<Node> = descendants(&app, section)
        .into_iter()
        .filter_map(|entity| app.world().get::<Node>(entity).cloned())
        .collect();
    assert!(
        nodes
            .iter()
            .any(|node| node.height == Val::Px(LIST_SECTION_TOP_MARGIN_DP))
    );
    assert!(nodes.iter().any(|node| node.padding.bottom == Val::Px(8.0)));

    let hairlines = descendants_with::<CupertinoHairline>(&app, section);
    assert_eq!(hairlines.len(), 3, "top border, row divider, bottom border");
    // The default separator is exact-solved against the grouped
    // surface so its blend lands on Flutter's sRGB blend there.
    let theme = theme(&app);
    let separator = theme.resolved_color(&CupertinoColors::SEPARATOR);
    let expected = bevy_ui_cupertino::foundation::srgb_exact_color(
        separator,
        theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
        separator.alpha(),
    );
    for hairline in &hairlines {
        assert_eq!(
            app.world().get::<BackgroundColor>(*hairline).unwrap().0,
            expected
        );
    }
    assert_eq!(
        hairlines
            .iter()
            .filter(|entity| app
                .world()
                .get::<CupertinoHairline>(**entity)
                .unwrap()
                .full_width)
            .count(),
        2
    );
}

#[test]
fn list_section_inset_grouped_geometry() {
    let mut app = containment_test_app();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped()
            .header("Header")
            .row(CupertinoListTile::notched("First"))
            .row(CupertinoListTile::notched("Second"))
            .spawn(commands, parent, theme)
    });

    let group = find_descendant_with::<CupertinoListSectionRows>(&app, section).unwrap();
    assert_eq!(
        app.world()
            .get::<Node>(group)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(LIST_SECTION_INSET_GROUPED_RADIUS_DP)
    );

    // The wrapper around the group carries the inset-grouped margin. With a
    // header the top margin collapses to zero.
    let wrapper = app.world().get::<ChildOf>(group).unwrap().parent();
    let node = app.world().get::<Node>(wrapper).unwrap();
    assert_eq!(
        node.padding.left,
        Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP)
    );
    assert_eq!(
        node.padding.right,
        Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP)
    );
    assert_eq!(node.padding.top, Val::Px(0.0));
    assert_eq!(node.padding.bottom, Val::Px(10.0));

    let hairlines = descendants_with::<CupertinoHairline>(&app, section);
    assert_eq!(hairlines.len(), 1, "only the divider between rows");
    assert_eq!(
        app.world()
            .get::<CupertinoHairline>(hairlines[0])
            .unwrap()
            .inset_start_dp,
        LIST_SECTION_INSET_DIVIDER_MARGIN_DP + LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP
    );
}

#[test]
fn list_section_content_hook_nests_extra_rows() {
    let mut app = containment_test_app();
    let section = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped().spawn_with_content(
            commands,
            parent,
            theme,
            |commands, group, theme| {
                let _ = CupertinoExpansionTile::new("Advanced").spawn(commands, group, theme);
            },
        )
    });

    let group =
        find_descendant_with::<CupertinoListSectionRows>(&app, section).expect("rows group");
    assert!(find_descendant_with::<CupertinoExpansionTileState>(&app, group).is_some());
    assert_eq!(
        descendants_with::<CupertinoHairline>(&app, section),
        Vec::<Entity>::new()
    );

    // A content-only section keeps the headerless inset-grouped margins.
    let wrapper = app.world().get::<ChildOf>(group).unwrap().parent();
    let node = app.world().get::<Node>(wrapper).unwrap();
    assert_eq!(node.padding.top, Val::Px(20.0));
    assert_eq!(node.padding.bottom, Val::Px(10.0));

    // A header-only section still spawns no rows group.
    let header_only = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped()
            .header("Header")
            .spawn(commands, parent, theme)
    });
    assert!(find_descendant_with::<CupertinoListSectionRows>(&app, header_only).is_none());
}

#[test]
fn list_section_header_and_footer_typography() {
    let mut app = containment_test_app();
    let _base = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::new()
            .header("Base header")
            .footer("Base footer")
            .spawn(commands, parent, theme)
    });
    let _inset = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped()
            .header("Inset header")
            .footer("Inset footer")
            .spawn(commands, parent, theme)
    });

    let mut sizes = Vec::new();
    let world = app.world_mut();
    let mut query = world.query::<(&CupertinoListSectionText, &TextFont)>();
    let world = &*world;
    for (role, font) in query.iter(world) {
        sizes.push((role.role, font.font_size));
    }
    assert!(sizes.contains(&(
        CupertinoListSectionTextRole::Header,
        FontSize::Px(LIST_SECTION_HEADER_FONT_SIZE)
    )));
    assert!(sizes.contains(&(
        CupertinoListSectionTextRole::Header,
        FontSize::Px(LIST_SECTION_INSET_HEADER_FONT_SIZE)
    )));
    assert!(sizes.contains(&(
        CupertinoListSectionTextRole::Footer,
        FontSize::Px(LIST_SECTION_HEADER_FONT_SIZE)
    )));
    assert_eq!(sizes.len(), 4);
}

#[test]
fn list_section_divider_inset_follows_leading() {
    assert_eq!(
        CupertinoListSection::new().resolved_divider_start(),
        LIST_SECTION_BASE_DIVIDER_MARGIN_DP + LIST_SECTION_BASE_ADDITIONAL_DIVIDER_MARGIN_DP
    );
    assert_eq!(
        CupertinoListSection::new()
            .has_leading(false)
            .resolved_divider_start(),
        LIST_SECTION_BASE_DIVIDER_MARGIN_DP
    );
    assert_eq!(
        CupertinoListSection::inset_grouped().resolved_divider_start(),
        LIST_SECTION_INSET_DIVIDER_MARGIN_DP + LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP
    );
    assert_eq!(
        CupertinoListSection::inset_grouped()
            .has_leading(false)
            .resolved_divider_start(),
        LIST_SECTION_INSET_DIVIDER_MARGIN_DP
            + LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP
    );
}

#[test]
fn containment_plugin_is_idempotent() {
    let mut app = containment_test_app();
    app.add_plugins(CupertinoContainmentPlugin);
    app.update();
    app.update();
    assert!(app.world().contains_resource::<CupertinoThemeData>());

    // The builder chain is pure and clamps the top gap to the documented range.
    let sheet = CupertinoSheet::new()
        .show_drag_handle(true)
        .enable_drag(false)
        .initially_presented(false)
        .row("Row")
        .title("Title")
        .rows(["A", "B"])
        .top_gap_ratio(2.0);
    assert_eq!(
        sheet,
        CupertinoSheet::new()
            .show_drag_handle(true)
            .enable_drag(false)
            .initially_presented(false)
            .row("Row")
            .title("Title")
            .rows(["A", "B"])
            .top_gap_ratio(0.9)
    );
}

#[test]
fn list_section_defaults_match_flutter_constructors() {
    // Base: 22 dp top margin, no clip; inset-grouped: no top margin,
    // hard-edge clip (`cupertino/list_section.dart:239-244,305-308`).
    let base = CupertinoListSection::new();
    assert_eq!(base.resolved_top_margin_dp(), LIST_SECTION_TOP_MARGIN_DP);
    assert_eq!(
        base.resolved_clip_behavior(),
        CupertinoListSectionClipBehavior::None
    );
    assert_eq!(base.resolved_clip_behavior().overflow(), Overflow::DEFAULT);
    let inset = CupertinoListSection::inset_grouped();
    assert_eq!(inset.resolved_top_margin_dp(), 0.0);
    assert_eq!(
        inset.resolved_clip_behavior(),
        CupertinoListSectionClipBehavior::HardEdge
    );
    assert_eq!(inset.resolved_clip_behavior().overflow(), Overflow::clip());
}

#[test]
fn list_section_custom_background_separator_top_margin_clip_and_footer_font() {
    let mut app = containment_test_app();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoListSection::inset_grouped()
            .background_color(CupertinoColors::SYSTEM_RED)
            .separator_color(CupertinoColors::SYSTEM_BLUE)
            .top_margin(7.0)
            .clip_behavior(CupertinoListSectionClipBehavior::None)
            .footer("Foot")
            .row(CupertinoListTile::new("First"))
            .row(CupertinoListTile::new("Second"))
            .spawn(commands, parent, theme)
    });
    let world = app.world();
    assert_eq!(
        world.get::<BackgroundColor>(root).unwrap().0,
        theme.resolved_color(&CupertinoColors::SYSTEM_RED)
    );
    // Explicit 7 dp top spacer is the root's first child.
    let first_child = world
        .get::<Children>(root)
        .unwrap()
        .iter()
        .copied()
        .next()
        .expect("spacer");
    assert_eq!(world.get::<Node>(first_child).unwrap().height, Val::Px(7.0));
    // Rows group no longer clips (explicit Clip.none override).
    let rows = descendants(&app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListSectionRows>(*entity)
                .is_some()
        })
        .expect("rows group");
    assert_eq!(
        app.world().get::<Node>(rows).unwrap().overflow,
        Overflow::DEFAULT
    );
    // Dividers paint the separator colour.
    let hairline = descendants_with::<CupertinoHairline>(&app, root)
        .into_iter()
        .next()
        .expect("divider");
    assert_eq!(
        app.world().get::<BackgroundColor>(hairline).unwrap().0,
        theme.resolved_color(&CupertinoColors::SYSTEM_BLUE)
    );
    // Inset-grouped footer inherits the theme text size wholesale.
    let footer = descendants_with::<CupertinoListSectionText>(&app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoListSectionText>(*entity)
                .is_some_and(|text| text.role == CupertinoListSectionTextRole::Footer)
        })
        .expect("footer text");
    assert_eq!(
        app.world().get::<TextFont>(footer).unwrap().font_size,
        FontSize::Px(theme.text_theme.text.font_size * theme.effective_text_scale())
    );
}
