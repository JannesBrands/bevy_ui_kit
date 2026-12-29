//! Navigation bar tests, split from `navigation`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::asset::{Assets, Handle};
use bevy::color::{Alpha, Color};
use bevy::ecs::hierarchy::ChildOf;
use bevy::text::{Font, FontSize, FontSource, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, Display, FlexDirection, Node, PositionType, UiRect, Val};

use bevy_ui_cupertino::components::navigation::{
    CupertinoBackRequested, CupertinoNavBarBackButton, CupertinoNavBarBackLabel,
    CupertinoNavBarCancelButton, CupertinoNavBarHairline, CupertinoNavBarIconBox,
    CupertinoNavBarLargeTitle, CupertinoNavBarLeading, CupertinoNavBarLeadingKind,
    CupertinoNavBarMiddle, CupertinoNavBarRow, CupertinoNavBarScrollLink,
    CupertinoNavBarSearchCancel, CupertinoNavBarSearchSection, CupertinoNavBarSearchState,
    CupertinoNavBarSearchToggled, CupertinoNavBarTitle, CupertinoNavBarTrailing,
    CupertinoNavigationBar, CupertinoNavigationBarMarker, CupertinoPageScaffold,
    CupertinoSliverNavigationBar, CupertinoSliverNavigationBarMarker, HAIRLINE_DP,
    NAV_BAR_BACK_ICON_SIZE_DP, NAV_BAR_EDGE_PADDING_DP, NAV_BAR_HEIGHT_DP,
    NAV_BAR_LARGE_TITLE_HEIGHT_DP, nav_back_label,
};
use bevy_ui_cupertino::foundation::{
    IntoUiElement, ScrollAxis, ScrollView, ScrollViewState, UiOpacity,
};
use bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry;
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use bevy_ui_cupertino::foundations::theme::{
    CupertinoBgColor, CupertinoTextDirection, CupertinoThemeData,
};

use super::common::{
    children_of, marker_count, navigation_test_app, single, spawn_widget, text_content,
    texts_under, tick,
};

#[test]
fn navigation_bar_texts_bind_registry_font_when_spawned_after_startup() {
    // `navigation_test_app` already ran one update (consuming the
    // startup theme change), so only the Added gate in the title
    // font sync can bind the registered font to a bar spawned now.
    // The back-label projection rides the same pass.
    let mut app = navigation_test_app();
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
    // Settle any startup/registry echo through the theme sync so no
    // scale input is pending when the bar spawns.
    for _ in 0..6 {
        app.update();
    }
    let _bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Settings")
            .previous_page_title("Home")
            .spawn(commands, parent, theme)
    });
    app.update();
    app.update();
    let title = single::<CupertinoNavBarTitle>(&mut app);
    assert_eq!(
        app.world().get::<TextFont>(title).unwrap().font,
        FontSource::Handle(handle.clone())
    );
    let back_label = single::<CupertinoNavBarBackLabel>(&mut app);
    assert_eq!(
        app.world().get::<TextFont>(back_label).unwrap().font,
        FontSource::Handle(handle)
    );
}

#[test]
fn navigation_bar_is_44_dp_with_a_translucent_fill_and_hairline() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Settings").spawn(commands, parent, theme)
    });

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let node = app
        .world()
        .entity(bar)
        .get::<Node>()
        .expect("navigation bar node");
    // `min_height`, not `height`: the safe-area top padding grows the
    // total bar height past the inset-free 44 dp (WP-6).
    assert_eq!(node.min_height, Val::Px(NAV_BAR_HEIGHT_DP));
    assert_eq!(node.flex_direction, FlexDirection::Column);

    let background = app
        .world()
        .entity(bar)
        .get::<CupertinoBgColor>()
        .expect("bar background binding");
    // The default bar material is exact-solved against the scaffold
    // (see `solved_bar_background`), so the binding carries the solved
    // colour, whose blend over the scaffold lands on Flutter's blend.
    assert_eq!(
        background.0.color,
        bevy_ui_cupertino::foundation::srgb_exact_color(
            theme.resolved_color(&theme.bar_background_color),
            theme.resolved_scaffold_background_color(),
            theme.resolved_color(&theme.bar_background_color).alpha(),
        )
    );
    assert!(
        background.0.color.alpha() < 1.0,
        "the default bar fill is translucent"
    );

    let hairline = single::<CupertinoNavBarHairline>(&mut app);
    let hairline_node = app
        .world()
        .entity(hairline)
        .get::<Node>()
        .expect("hairline node");
    assert_eq!(hairline_node.height, Val::Px(HAIRLINE_DP));
    assert_eq!(hairline_node.position_type, PositionType::Absolute);
    assert_eq!(hairline_node.bottom, Val::Px(HAIRLINE_DP));
    assert!(
        app.world()
            .entity(hairline)
            .get::<CupertinoBgColor>()
            .is_some()
    );
}

#[test]
fn navigation_bar_spawns_back_chevron_center_title_and_trailing_action() {
    let mut app = navigation_test_app();
    let action = app.world_mut().spawn_empty().id();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Details")
            .trailing(action)
            .spawn(commands, parent, theme)
    });

    let leading = single::<CupertinoNavBarLeading>(&mut app);
    let middle = single::<CupertinoNavBarMiddle>(&mut app);
    let trailing = single::<CupertinoNavBarTrailing>(&mut app);

    // The implied leading back button carries the chevron glyph.
    let back = single::<CupertinoNavBarBackButton>(&mut app);
    assert_eq!(
        app.world()
            .entity(back)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(leading)
    );
    let chevron = children_of(&app, back).into_iter().find_map(|child| {
        app.world()
            .entity(child)
            .get::<CupertinoIconGlyph>()
            .map(|glyph| glyph.0)
    });
    // Flutter spawns `CupertinoIcons.back` (`nav_bar.dart:2336`); the
    // typed glyph is `Back` (same `U+F3CF` codepoint) and flips at
    // runtime in RTL via the icon sync (WP-4/C-05).
    assert_eq!(chevron, Some(CupertinoIcon::Back));

    assert_eq!(texts_under(&app, middle), vec!["Details".to_owned()]);

    // Trailing content sits in a 32 dp icon box inside the slot.
    let action_parent = app
        .world()
        .entity(action)
        .get::<ChildOf>()
        .map(ChildOf::parent)
        .expect("action parent box");
    assert!(
        app.world()
            .entity(action_parent)
            .get::<CupertinoNavBarIconBox>()
            .is_some(),
        "trailing action is wrapped in an icon box"
    );
    assert_eq!(
        app.world()
            .entity(action_parent)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(trailing)
    );
    assert!(children_of(&app, trailing).contains(&action_parent));
    assert!(
        app.world()
            .entity(bar)
            .get::<CupertinoNavigationBarMarker>()
            .is_some()
    );
}

#[test]
fn navigation_bar_can_hide_or_replace_the_back_button() {
    let mut app = navigation_test_app();
    let custom = app.world_mut().spawn_empty().id();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Without Back")
            .back_button(false)
            .leading(custom)
            .spawn(commands, parent, theme)
    });

    assert_eq!(marker_count::<CupertinoNavBarBackButton>(&mut app), 0);
    let leading = single::<CupertinoNavBarLeading>(&mut app);
    // The custom leading entity sits in a 32 dp icon box in the slot.
    let icon_boxes = children_of(&app, leading);
    assert_eq!(icon_boxes.len(), 1);
    assert!(
        app.world()
            .entity(icon_boxes[0])
            .get::<CupertinoNavBarIconBox>()
            .is_some()
    );
    assert_eq!(children_of(&app, icon_boxes[0]), vec![custom]);
    assert!(
        app.world()
            .entity(bar)
            .get::<CupertinoNavigationBarMarker>()
            .is_some()
    );
}

#[test]
fn large_title_variant_adds_the_52_dp_header_section() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::large("Library").spawn(commands, parent, theme)
    });

    let node = app
        .world()
        .entity(bar)
        .get::<Node>()
        .expect("large bar node");
    assert_eq!(
        node.min_height,
        Val::Px(NAV_BAR_HEIGHT_DP + NAV_BAR_LARGE_TITLE_HEIGHT_DP)
    );

    let large = single::<CupertinoNavBarLargeTitle>(&mut app);
    let large_node = app
        .world()
        .entity(large)
        .get::<Node>()
        .expect("large title node");
    assert_eq!(large_node.height, Val::Px(NAV_BAR_LARGE_TITLE_HEIGHT_DP));
    assert_eq!(texts_under(&app, large), vec!["Library".to_owned()]);

    // The standard row keeps its 44 dp and no middle title is implied.
    let row = single::<CupertinoNavBarRow>(&mut app);
    assert_eq!(
        app.world()
            .entity(row)
            .get::<Node>()
            .expect("row node")
            .height,
        Val::Px(NAV_BAR_HEIGHT_DP)
    );
    assert_eq!(marker_count::<CupertinoNavBarMiddle>(&mut app), 0);
}

#[test]
fn sliver_navigation_bar_is_a_static_large_header() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::new("Start")
            .middle("Start")
            .spawn(commands, parent, theme)
    });

    assert!(
        app.world()
            .entity(bar)
            .get::<CupertinoSliverNavigationBarMarker>()
            .is_some()
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Node>()
            .expect("sliver header")
            .min_height,
        Val::Px(NAV_BAR_HEIGHT_DP + NAV_BAR_LARGE_TITLE_HEIGHT_DP)
    );
    // Both the middle title and the large title exist as static sections.
    assert_eq!(marker_count::<CupertinoNavBarMiddle>(&mut app), 1);
    assert_eq!(marker_count::<CupertinoNavBarLargeTitle>(&mut app), 1);
}

#[test]
fn collapsed_sliver_shows_only_the_persistent_row_and_moves_the_title() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::new("Start")
            .collapsed()
            .spawn(commands, parent, theme)
    });

    assert_eq!(
        CupertinoSliverNavigationBar::new("Start")
            .collapsed()
            .height_dp(),
        NAV_BAR_HEIGHT_DP
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<CupertinoSliverNavigationBarMarker>()
            .is_some()
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Node>()
            .expect("collapsed header")
            .min_height,
        Val::Px(NAV_BAR_HEIGHT_DP)
    );
    assert_eq!(marker_count::<CupertinoNavBarLargeTitle>(&mut app), 0);
    let middle = single::<CupertinoNavBarMiddle>(&mut app);
    assert_eq!(texts_under(&app, middle), vec!["Start".to_owned()]);
}

#[test]
fn navigation_bar_matches_flutter_slot_insets_and_back_chevron() {
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title").spawn(commands, parent, theme)
    });

    // The toolbar itself spans the full bar; only the slots are inset.
    let row = single::<CupertinoNavBarRow>(&mut app);
    assert_eq!(
        app.world()
            .entity(row)
            .get::<Node>()
            .expect("row node")
            .padding,
        UiRect::default()
    );

    // This bar has no trailing widget, so the trailing slot carries
    // no edge padding: an empty slot's padding would measure as slot
    // width and push the centred title off centre.
    let trailing = single::<CupertinoNavBarTrailing>(&mut app);
    assert_eq!(
        app.world()
            .entity(trailing)
            .get::<Node>()
            .expect("trailing node")
            .padding,
        UiRect::default()
    );

    // The implied back button starts at the bar edge; Flutter insets its
    // contents by 8 dp inside the 50 dp tap target.
    let back = single::<CupertinoNavBarBackButton>(&mut app);
    assert_eq!(
        app.world()
            .entity(back)
            .get::<Node>()
            .expect("back button node")
            .padding,
        UiRect::left(Val::Px(8.0))
    );
    let chevron = children_of(&app, back)
        .into_iter()
        .find(|child| app.world().entity(*child).get::<Text>().is_some())
        .expect("chevron glyph");
    assert_eq!(
        app.world()
            .entity(chevron)
            .get::<TextFont>()
            .expect("chevron font")
            .font_size,
        FontSize::Px(NAV_BAR_BACK_ICON_SIZE_DP)
    );
    // `_BackChevron` is a tight text box with 6 dp start / 2 dp end
    // padding (`cupertino/nav_bar.dart:2363-2380`), not a centred
    // 30 dp box: the glyph advance sets the width so the back label
    // lands right after it. The kit margins are 0.5 dp narrower per
    // side to absorb Bevy shaping's ~1dp wider advance for this
    // glyph (measured ink/label positions in the parity pictures).
    let chevron_node = app
        .world()
        .entity(chevron)
        .get::<Node>()
        .expect("chevron node");
    assert_eq!(chevron_node.width, Val::Auto);
    assert_eq!(
        chevron_node.margin,
        UiRect::new(Val::Px(5.5), Val::Px(1.5), Val::ZERO, Val::ZERO)
    );
}

#[test]
fn navigation_bar_pads_a_user_leading_slot() {
    let mut app = navigation_test_app();
    let custom = app.world_mut().spawn_empty().id();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .leading(custom)
            .spawn(commands, parent, theme)
    });

    let leading = single::<CupertinoNavBarLeading>(&mut app);
    assert_eq!(
        app.world()
            .entity(leading)
            .get::<Node>()
            .expect("leading node")
            .padding,
        UiRect::left(Val::Px(NAV_BAR_EDGE_PADDING_DP))
    );
}

#[test]
fn navigation_bar_pads_a_trailing_slot_only_when_it_has_content() {
    let mut app = navigation_test_app();
    let action = app.world_mut().spawn_empty().id();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .trailing(action)
            .spawn(commands, parent, theme)
    });

    let trailing = single::<CupertinoNavBarTrailing>(&mut app);
    assert_eq!(
        app.world()
            .entity(trailing)
            .get::<Node>()
            .expect("trailing node")
            .padding,
        UiRect::right(Val::Px(NAV_BAR_EDGE_PADDING_DP)),
        "a populated trailing slot keeps its edge inset"
    );
}

#[test]
fn nav_title_text_scale_clamps_between_1_and_1_235() {
    for (scale, expected) in [(2.0, 17.0 * 1.235), (0.7, 17.0), (1.0, 17.0)] {
        let mut app = navigation_test_app();
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = scale;
        spawn_widget(&mut app, |commands, parent, theme| {
            CupertinoNavigationBar::new("Title").spawn(commands, parent, theme)
        });
        let title = single::<CupertinoNavBarTitle>(&mut app);
        assert_eq!(
            app.world().get::<TextFont>(title).unwrap().font_size,
            FontSize::Px(expected),
            "scale {scale}"
        );
    }
}

#[test]
fn previous_page_title_label_fallbacks_and_rtl_chevron() {
    // Flutter: >12 chars shows "Back" (`nav_bar.dart:2378-2382`).
    assert_eq!(nav_back_label("Settings"), "Settings");
    assert_eq!(nav_back_label("A very long previous title"), "Back");

    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .previous_page_title("Settings")
            .spawn(commands, parent, theme)
    });
    let label = single::<CupertinoNavBarBackLabel>(&mut app);
    assert_eq!(text_content(&app, label), Some("Settings".to_owned()));
    let back = single::<CupertinoNavBarBackButton>(&mut app);
    let glyphs: Vec<CupertinoIcon> = children_of(&app, back)
        .into_iter()
        .filter_map(|child| {
            app.world()
                .entity(child)
                .get::<CupertinoIconGlyph>()
                .map(|glyph| glyph.0)
        })
        .collect();
    assert_eq!(glyphs, vec![CupertinoIcon::Back]);

    // In RTL the spawned glyph component stays `Back`; its rendered
    // `Text` flips to `Forward` at runtime (asserted in
    // `haptics_rtl::rtl_nav_back_chevron_flips`).
    let mut app = navigation_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title").spawn(commands, parent, theme)
    });
    let back = single::<CupertinoNavBarBackButton>(&mut app);
    let glyphs: Vec<CupertinoIcon> = children_of(&app, back)
        .into_iter()
        .filter_map(|child| {
            app.world()
                .entity(child)
                .get::<CupertinoIconGlyph>()
                .map(|glyph| glyph.0)
        })
        .collect();
    assert_eq!(glyphs, vec![CupertinoIcon::Back]);

    // implies_leading(false) suppresses the implied back button.
    assert!(CupertinoNavigationBar::new("T").is_implies_leading());
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .implies_leading(false)
            .spawn(commands, parent, theme)
    });
    assert_eq!(marker_count::<CupertinoNavBarBackButton>(&mut app), 0);
}

#[test]
fn middle_spacing_bottom_padding_and_stretch_fields() {
    let mut app = navigation_test_app();
    let action = app.world_mut().spawn_empty().id();
    let bottom = app.world_mut().spawn_empty().id();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .trailing(action)
            .bottom(bottom)
            .padding(UiRect::all(Val::Px(4.0)))
            .stretch(true)
            .spawn(commands, parent, theme)
    });
    // Middle keeps 6 dp clear of the slots: back tap width 50 + 6 on
    // the leading side, trailing inset 16 + icon box 32 + 6 on the right.
    let middle = single::<CupertinoNavBarMiddle>(&mut app);
    let node = app.world().get::<Node>(middle).unwrap();
    assert_eq!(node.left, Val::Px(56.0));
    assert_eq!(node.right, Val::Px(54.0));
    // Bottom entity hangs under the bar root; row takes the padding.
    assert_eq!(
        app.world()
            .entity(bottom)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(bar)
    );
    let row = single::<CupertinoNavBarRow>(&mut app);
    assert_eq!(
        app.world().get::<Node>(row).unwrap().padding,
        UiRect::all(Val::Px(4.0))
    );
    assert!(CupertinoNavigationBar::new("T").stretch(true).is_stretch());
}

#[test]
fn scroll_link_collapses_large_title_at_flutters_threshold() {
    // Flutter's sliver delegate (`cupertino/nav_bar.dart:1468-1516`):
    // maxExtent 96 (44 + 52), minExtent 44, transfer threshold
    // max-min-10 = 42 dp; the header extent shrinks linearly while
    // the middle title fades in over the following 150 ms. A
    // standalone bar (no scaffold parent) keeps its own background
    // at every offset (`automaticBackgroundVisibility` lerps only
    // against a scaffold colour, `:1512-1516`).
    let mut app = navigation_test_app();
    let scroller = {
        let mut commands = app.world_mut().commands();
        ScrollView::new(ScrollAxis::Vertical).spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::new("Library")
            .scroll_entity(scroller)
            .spawn(commands, parent, theme)
    });
    app.update();
    let full_alpha = app
        .world()
        .get::<CupertinoNavBarScrollLink>(bar)
        .unwrap()
        .background_full
        .alpha();
    let bg = |app: &App| app.world().get::<BackgroundColor>(bar).unwrap().0.alpha();
    assert_eq!(bg(&app), full_alpha, "standalone bg is constant");
    let large = single::<CupertinoNavBarLargeTitle>(&mut app);
    let middle = single::<CupertinoNavBarMiddle>(&mut app);
    assert_eq!(
        app.world().get::<Node>(large).unwrap().height,
        Val::Px(52.0)
    );
    assert_eq!(app.world().get::<UiOpacity>(middle).unwrap().0, 0.0);

    // 5 dp of scroll: the header extent shrinks by 5, no transfer yet.
    app.world_mut()
        .get_mut::<ScrollViewState>(scroller)
        .unwrap()
        .offset
        .y = 5.0;
    app.update();
    assert_eq!(bg(&app), full_alpha);
    assert_eq!(
        app.world().get::<Node>(large).unwrap().height,
        Val::Px(47.0)
    );
    assert_eq!(app.world().get::<UiOpacity>(middle).unwrap().0, 0.0);

    // At the 42 dp threshold the large title area is 10 dp tall and
    // the middle fade (150 ms `AnimatedOpacity`) starts.
    app.world_mut()
        .get_mut::<ScrollViewState>(scroller)
        .unwrap()
        .offset
        .y = 42.0;
    app.update();
    assert_eq!(
        app.world().get::<Node>(large).unwrap().height,
        Val::Px(10.0)
    );
    tick(&mut app, std::time::Duration::from_millis(75));
    assert!(
        (app.world().get::<UiOpacity>(middle).unwrap().0 - 0.5).abs() < 1e-6,
        "middle title half faded at 75 ms"
    );
    tick(&mut app, std::time::Duration::from_millis(75));
    assert_eq!(app.world().get::<UiOpacity>(middle).unwrap().0, 1.0);

    // Fully collapsed at the 52 dp extent.
    app.world_mut()
        .get_mut::<ScrollViewState>(scroller)
        .unwrap()
        .offset
        .y = 52.0;
    app.update();
    let node = app.world().get::<Node>(large).unwrap();
    assert_eq!(node.height, Val::Px(0.0));
    assert_eq!(node.display, Display::None);
}

#[test]
fn scroll_link_lerps_scaffold_colour_to_bar_colour() {
    // In a page scaffold the bar lerps from the scaffold colour to
    // its own over the 10 dp after the 42 dp threshold
    // (`cupertino/nav_bar.dart:1485-1516`): full coverage at 62 dp.
    let mut app = navigation_test_app();
    let scroller = {
        let mut commands = app.world_mut().commands();
        ScrollView::new(ScrollAxis::Vertical).spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let scaffold_bg = theme.resolved_color(&theme.scaffold_background_color);
    let bar_bg_raw = theme.resolved_color(&theme.bar_background_color);
    let bar_bg = Color::Srgba(
        bevy_ui_cupertino::foundation::srgb_exact_color(
            bar_bg_raw,
            scaffold_bg,
            bar_bg_raw.alpha(),
        )
        .to_srgba(),
    );
    let _page = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoSliverNavigationBar::new("Library").scroll_entity(scroller))
            .spawn(commands, parent, theme)
    });
    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    app.update();
    let bg = |app: &App| app.world().get::<BackgroundColor>(bar).unwrap().0;
    assert_eq!(bg(&app), scaffold_bg, "scaffold colour at rest");

    // The lerp leg starts 10 dp after the transfer threshold
    // (42 + 10 = 52) and runs 10 dp: still scaffold colour at 52,
    // bar colour at 62 (`cupertino/nav_bar.dart:1485-1490`).
    app.world_mut()
        .get_mut::<ScrollViewState>(scroller)
        .unwrap()
        .offset
        .y = 52.0;
    app.update();
    assert_eq!(bg(&app), scaffold_bg, "lerp leg just starting");

    app.world_mut()
        .get_mut::<ScrollViewState>(scroller)
        .unwrap()
        .offset
        .y = 62.0;
    app.update();
    assert_eq!(bg(&app), bar_bg, "bar colour at full coverage");
}

/// Records `CupertinoBackRequested` events for assertions.
#[derive(bevy::ecs::resource::Resource, Default)]
struct BackLog(
    Vec<(
        bevy::ecs::entity::Entity,
        bevy::ecs::entity::Entity,
        CupertinoNavBarLeadingKind,
    )>,
);

#[test]
fn back_button_activation_emits_back_requested() {
    use bevy::ecs::observer::On;
    use bevy::ecs::system::ResMut;
    use bevy::ui_widgets::Activate;

    let mut app = navigation_test_app();
    app.init_resource::<BackLog>();
    app.add_observer(
        |event: On<CupertinoBackRequested>, mut log: ResMut<BackLog>| {
            log.0.push((event.entity, event.bar, event.kind));
        },
    );
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title").spawn(commands, parent, theme)
    });
    app.update();
    let back = single::<CupertinoNavBarBackButton>(&mut app);
    app.world_mut().trigger(Activate { entity: back });
    app.update();
    assert_eq!(
        app.world().resource::<BackLog>().0,
        vec![(back, bar, CupertinoNavBarLeadingKind::Back)],
        "the implied back button asks the host to pop (nav_bar.dart:2315)"
    );
}

#[test]
fn leading_kind_cancel_and_none_replace_the_back_chevron() {
    use bevy::ecs::observer::On;
    use bevy::ecs::system::ResMut;
    use bevy::ui_widgets::Activate;

    // Cancel kind: plain localized cancel text, no chevron.
    let mut app = navigation_test_app();
    app.init_resource::<BackLog>();
    app.add_observer(
        |event: On<CupertinoBackRequested>, mut log: ResMut<BackLog>| {
            log.0.push((event.entity, event.bar, event.kind));
        },
    );
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .leading_kind(CupertinoNavBarLeadingKind::Cancel)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(marker_count::<CupertinoNavBarBackButton>(&mut app), 0);
    let cancel = single::<CupertinoNavBarCancelButton>(&mut app);
    assert_eq!(texts_under(&app, cancel), vec!["Cancel".to_owned()]);
    app.world_mut().trigger(Activate { entity: cancel });
    app.update();
    assert_eq!(
        app.world().resource::<BackLog>().0,
        vec![(cancel, bar, CupertinoNavBarLeadingKind::Cancel)]
    );

    // None kind: no implied leading at all, even with back on.
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Title")
            .leading_kind(CupertinoNavBarLeadingKind::None)
            .spawn(commands, parent, theme)
    });
    assert_eq!(marker_count::<CupertinoNavBarBackButton>(&mut app), 0);
    assert_eq!(marker_count::<CupertinoNavBarCancelButton>(&mut app), 0);
}

#[test]
fn bottom_slot_sits_after_large_title_and_counts_into_height() {
    // Flutter's column order is row → large title → bottom
    // (`cupertino/nav_bar.dart:792-817`) and `preferredSize` includes
    // the bottom height (`:646`): 44 + 52 + 20 = 116 dp here.
    let mut app = navigation_test_app();
    let bottom = app.world_mut().spawn_empty().id();
    let bar_builder = CupertinoNavigationBar::large("Library")
        .bottom(bottom)
        .bottom_height(20.0);
    assert_eq!(bar_builder.height_dp(), 116.0);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        bar_builder.spawn(commands, parent, theme)
    });
    let large = single::<CupertinoNavBarLargeTitle>(&mut app);
    let children = children_of(&app, bar);
    let large_pos = children.iter().position(|entity| *entity == large);
    let wrapper = app
        .world()
        .entity(bottom)
        .get::<ChildOf>()
        .map(ChildOf::parent)
        .expect("bottom wrapper");
    let wrapper_pos = children.iter().position(|entity| *entity == wrapper);
    assert!(
        large_pos < wrapper_pos,
        "bottom spawns after the large title: {children:?}"
    );
    assert_eq!(
        app.world().get::<Node>(wrapper).unwrap().height,
        Val::Px(20.0)
    );
    // Large title padding is directional start-only (16) + bottom
    // (8), never the end edge (`cupertino/nav_bar.dart:797-800`).
    let padding = app.world().get::<Node>(large).unwrap().padding;
    assert_eq!(padding.left, Val::Px(NAV_BAR_EDGE_PADDING_DP));
    assert_eq!(padding.right, Val::ZERO);
    assert_eq!(padding.bottom, Val::Px(8.0));
}

#[test]
fn route_title_derives_the_middle_when_implication_is_on() {
    // Flutter derives the middle title from the route when none is
    // provided (`cupertino/nav_bar.dart:1972-1984`); Bevy hosts pass
    // the route title explicitly.
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::empty()
            .route_title("Route Title")
            .spawn(commands, parent, theme)
    });
    let middle = single::<CupertinoNavBarMiddle>(&mut app);
    assert_eq!(texts_under(&app, middle), vec!["Route Title".to_owned()]);

    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::empty()
            .route_title("Route Title")
            .automatically_imply_title(false)
            .spawn(commands, parent, theme)
    });
    assert_eq!(marker_count::<CupertinoNavBarMiddle>(&mut app), 0);
}

/// Records `CupertinoNavBarSearchToggled` events.
#[derive(bevy::ecs::resource::Resource, Default)]
struct SearchLog(Vec<(bevy::ecs::entity::Entity, bool)>);

#[test]
fn searchable_sliver_toggles_with_press_and_cancel() {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::observer::On;
    use bevy::ecs::system::ResMut;
    use bevy::math::Vec2;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerPress};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::ui_widgets::Activate;
    use bevy_ui_cupertino::CupertinoSearchTextField;

    let mut app = navigation_test_app();
    app.init_resource::<SearchLog>();
    app.add_observer(
        |event: On<CupertinoNavBarSearchToggled>, mut log: ResMut<SearchLog>| {
            log.0.push((event.entity, event.active));
        },
    );
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::search("Library", CupertinoSearchTextField::new())
            .spawn(commands, parent, theme)
    });
    app.update();
    let section = single::<CupertinoNavBarSearchSection>(&mut app);
    let cancel = single::<CupertinoNavBarSearchCancel>(&mut app);
    let row = single::<CupertinoNavBarRow>(&mut app);
    let state = |app: &App| {
        app.world()
            .get::<CupertinoNavBarSearchState>(bar)
            .unwrap()
            .clone()
    };
    assert!(!state(&app).active);
    assert_eq!(app.world().get::<Node>(cancel).unwrap().width, Val::Px(0.0));
    assert_eq!(
        app.world().get::<Node>(row).unwrap().height,
        Val::Px(NAV_BAR_HEIGHT_DP)
    );

    // Press on the section activates the morph (300 ms easeInOut).
    app.world_mut().trigger(PointerPress {
        entity: section,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::new(100.0, 100.0),
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(bevy::ecs::entity::Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    app.update();
    assert!(state(&app).active);
    assert_eq!(app.world().resource::<SearchLog>().0, vec![(bar, true)]);

    tick(&mut app, std::time::Duration::from_millis(150));
    let progress = state(&app).progress();
    assert!(
        (progress - 0.5).abs() < 0.05,
        "easeInOut midpoint ≈ 0.5, got {progress}"
    );
    let cancel_width = app.world().get::<Node>(cancel).unwrap().width;
    assert!(
        matches!(cancel_width, Val::Px(w) if (w - 33.5).abs() < 3.35),
        "cancel width tracks progress: {cancel_width:?}"
    );

    tick(&mut app, std::time::Duration::from_millis(150));
    assert_eq!(app.world().get::<Node>(row).unwrap().height, Val::Px(0.0));

    // Cancel reverses the morph.
    let cancel_button = children_of(&app, cancel)[0];
    app.world_mut().trigger(Activate {
        entity: cancel_button,
    });
    app.update();
    assert!(!state(&app).active);
    assert_eq!(
        app.world().resource::<SearchLog>().0,
        vec![(bar, true), (bar, false)]
    );
    tick(&mut app, std::time::Duration::from_millis(300));
    assert_eq!(
        app.world().get::<Node>(row).unwrap().height,
        Val::Px(NAV_BAR_HEIGHT_DP)
    );
}

/// False-positive audit (`CUP-NAV-05`): Flutter's sliver delegate computes
/// `shrinkAnimationValue = clamp((shrinkOffset - largeTitleThreshold -
/// _kNavBarScrollUnderAnimationExtent) / _kNavBarScrollUnderAnimationExtent,
/// 0, 1)` (`cupertino/nav_bar.dart:1485-1490`). The Rust implementation uses
/// the identical formula, so the background/border lerp deliberately starts
/// at `threshold + 10` and is halfway at `threshold + 15`; the finding's
/// expectation of `t = 0.5` at `threshold + 5` does not match Flutter.
#[test]
fn false_positive_cup_nav_05_scroll_under_lerp_matches_flutter_reference() {
    use bevy::color::Mix;
    use bevy_ui_cupertino::components::navigation::{
        NAV_BAR_LARGE_TITLE_HEIGHT_DP, NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP,
    };

    let mut app = navigation_test_app();
    let scroller = {
        let mut commands = app.world_mut().commands();
        ScrollView::new(ScrollAxis::Vertical).spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let scaffold_bg = theme.resolved_color(&theme.scaffold_background_color);
    let bar_bg_raw = theme.resolved_color(&theme.bar_background_color);
    let bar_bg = Color::Srgba(
        bevy_ui_cupertino::foundation::srgb_exact_color(
            bar_bg_raw,
            scaffold_bg,
            bar_bg_raw.alpha(),
        )
        .to_srgba(),
    );
    let _page = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoSliverNavigationBar::new("Library").scroll_entity(scroller))
            .spawn(commands, parent, theme)
    });
    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    app.update();
    let bg = |app: &App| app.world().get::<BackgroundColor>(bar).unwrap().0;
    assert_eq!(bg(&app), scaffold_bg, "scaffold colour at rest");

    // maxExtent = 44 + 52 = 96, minExtent = 44, transfer threshold = 96 - 44 - 10 = 42.
    let threshold = NAV_BAR_HEIGHT_DP + NAV_BAR_LARGE_TITLE_HEIGHT_DP
        - NAV_BAR_HEIGHT_DP
        - NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP;
    let set_offset = |app: &mut App, offset: f32| {
        app.world_mut()
            .get_mut::<ScrollViewState>(scroller)
            .unwrap()
            .offset
            .y = offset;
        app.update();
    };

    // threshold + 5: the 10 dp scroll-under window has not started yet.
    set_offset(&mut app, threshold + 5.0);
    assert_eq!(
        bg(&app),
        scaffold_bg,
        "Flutter starts the scroll-under lerp at threshold + 10, not at threshold"
    );

    // threshold + 15: exactly halfway through the 10 dp lerp window.
    set_offset(&mut app, threshold + 15.0);
    assert_eq!(
        bg(&app),
        scaffold_bg.mix(&bar_bg, 0.5),
        "halfway through Flutter's 10 dp scroll-under window"
    );

    // threshold + 20: full bar colour.
    set_offset(&mut app, threshold + 20.0);
    assert_eq!(bg(&app), bar_bg, "bar colour at full coverage");
}

/// False-positive audit (`CUP-NAV-04`): Flutter's `_computeScaledHeights`
/// damps the search field height with `_kMaxScaleFactor` (1.235), not the
/// large-title damping ratio (3.0) (`cupertino/nav_bar.dart:78-83,1254-1262`).
/// The Rust search section uses the same 1.235 constant and therefore matches
/// Flutter; the finding's "wrong constant / 48 dp instead of 65 dp" claim is
/// a false positive. (The separate `height_dp()` unscaled-return concern is
/// not disproved by this test.)
#[test]
fn false_positive_cup_nav_04_search_field_damping_matches_flutter_max_scale_factor() {
    use bevy_ui_cupertino::CupertinoSearchTextField;
    use bevy_ui_cupertino::components::navigation::{
        NAV_BAR_BOTTOM_PADDING_DP, NAV_BAR_MAX_SCALE_FACTOR, NAV_BAR_SEARCH_FIELD_HEIGHT_DP,
    };

    let mut app = navigation_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let _bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverNavigationBar::search("Library", CupertinoSearchTextField::new())
            .spawn(commands, parent, theme)
    });
    app.update();
    let section = single::<CupertinoNavBarSearchSection>(&mut app);
    let text_scale = 2.0;
    let expected_field_height = NAV_BAR_SEARCH_FIELD_HEIGHT_DP.mul_add(
        (text_scale - 1.0) / NAV_BAR_MAX_SCALE_FACTOR,
        NAV_BAR_SEARCH_FIELD_HEIGHT_DP,
    );
    let expected_section_height = expected_field_height + NAV_BAR_BOTTOM_PADDING_DP;
    // Flutter: 36 * (1 + 1/1.235) + 8 ≈ 73.15 dp (field ≈ 65.15 dp).
    // The finding's expected 48 dp field would come from damping by 3.0 and
    // is not what Flutter's searchable nav bar does.
    let node = app
        .world()
        .get::<Node>(section)
        .expect("search section node");
    let Val::Px(height) = node.height else {
        panic!("search section height must be pixels");
    };
    assert!(
        (height - expected_section_height).abs() < 1e-3,
        "expected Flutter search section height {expected_section_height}, got {height}"
    );
    let wrong_damping_section_height =
        NAV_BAR_SEARCH_FIELD_HEIGHT_DP.mul_add(1.0 + 1.0 / 3.0, NAV_BAR_BOTTOM_PADDING_DP);
    assert!(
        (height - wrong_damping_section_height).abs() > 1.0,
        "must not use the 3.0 large-title damping ratio for the search field"
    );
}
