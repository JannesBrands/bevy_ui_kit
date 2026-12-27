use super::common::{
    children_of, component, find_text, settle, spawn_ui, test_app, text_field_container,
};

use super::EPSILON;

use bevy::color::Alpha;

use bevy::ecs::entity::Entity;

use bevy::text::TextColor;

use bevy::ui::{BackgroundColor, BorderColor, BorderRadius, Node, Val};

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchStyle, Md3SearchViewPanel, Md3TextField, Md3TextFieldVariant,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;

use bevy_ui_material::{
    ElevationLevel, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeBorderColor,
    ThemeElevation, ThemeTextColor,
};

/// The visible search panel mounted as a direct child of the search root
/// (WP-29-1/F-47/F-48: the route barrier moves to the viewport/route root).
fn search_panel(app: &bevy::app::App, search: Entity) -> Entity {
    children_of(app, search)
        .into_iter()
        .find(|entity| app.world().entity(*entity).contains::<Md3SearchViewPanel>())
        .expect("search panel child")
}

/// The contained search bar is a 56 dp `surfaceContainerHigh` surface with
/// 28 dp radii, 6 dp elevation, and a `searchBox` role.
///
/// Ports `test/search_anchor_test.dart` / `_SearchBarDefaultsM3` and
/// `test/autocomplete_test.dart` ("can filter and select a list of string
/// options", bar portion).
#[test]
fn contained_search_bar_matches_flutter_defaults() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().placeholder("Search").spawn(parent, theme)
    });
    settle(&mut app);

    let bar = children_of(&app, search).first().copied().expect("bar");
    let bar_node = component::<Node>(&app, bar);
    assert_eq!(bar_node.min_height, Val::Px(56.0));
    assert_eq!(bar_node.border_radius, BorderRadius::all(Val::Px(28.0)));
    assert_eq!(
        component::<BackgroundColor>(&app, bar).0,
        scheme.surface_container_high
    );
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, bar).0,
        SemanticToken::SurfaceContainerHigh
    );
    // WP-9 (N-33): elevation sits on the bar container, not the root.
    assert_eq!(
        component::<ThemeElevation>(&app, bar).level,
        ElevationLevel::Level3
    );
    assert!((ElevationLevel::Level3.dp() - 6.0).abs() < EPSILON);

    let meta = component::<Md3A11yMeta>(&app, search);
    assert_eq!(meta.role, Md3A11yRole::SearchBox);
    assert_eq!(meta.label.as_deref(), Some("Search"));
    let hint = find_text(&app, search, "Search").expect("hint");
    assert_eq!(
        component::<ThemeTextColor>(&app, hint).0,
        SemanticToken::OnSurfaceVariant
    );
}

/// The divided style uses `surface` with 8 dp radii and expanding the view
/// renders the current suggestions below the bar.
///
/// Ports `test/search_anchor_test.dart` (docked view shape/background) and
/// `test/autocomplete_test.dart` ("can filter and select a list of string
/// options", options reveal).
#[test]
fn divided_search_bar_and_expanded_view_render_suggestions() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .query("do")
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let bar = children_of(&app, search).first().copied().expect("bar");
    assert_eq!(
        component::<Node>(&app, bar).border_radius,
        BorderRadius::all(Val::Px(8.0))
    );
    assert_eq!(component::<BackgroundColor>(&app, bar).0, scheme.surface);

    let panel = search_panel(&app, search);
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, panel).0,
        SemanticToken::SurfaceContainerLow
    );
    assert!(find_text(&app, search, "Documents").is_some());
    assert!(find_text(&app, search, "Downloads").is_some());
}

/// Typing filters the option labels case-insensitively; an empty query shows
/// every option.
///
/// Ports `test/autocomplete_test.dart` ("can filter and select a list of string
/// options").
#[test]
fn autocomplete_filters_options_case_insensitively() {
    let options = [
        "chameleon",
        "elephant",
        "goose",
        "lemur",
        "mouse",
        "northern white rhinoceros",
    ];
    let mut search = Md3Search::new()
        .suggestions(options.iter().map(|label| Md3SearchItem::new(*label)))
        .build();

    assert_eq!(search.filter_suggestions().len(), 6);
    assert!(search.set_query(Entity::PLACEHOLDER, "ele").is_some());
    let matches = search.filter_suggestions();
    let names: Vec<&str> = matches.iter().map(|item| item.label.as_str()).collect();
    // Fuzzy ranking (nucleo): the prefix match "elephant" outranks the
    // interior substring match inside "chameleon".
    assert_eq!(names, ["elephant", "chameleon"]);
}

/// Keyboard navigation highlights the filtered options and wraps at both ends.
///
/// Ports `test/autocomplete_test.dart` ("keyboard navigation of the options
/// properly highlights the option").
#[test]
fn autocomplete_keyboard_navigation_wraps_options() {
    let options = [
        Md3SearchItem::new("chameleon"),
        Md3SearchItem::new("elephant"),
    ];
    let mut search = Md3Search::new()
        .query("ele")
        .suggestions(options.to_vec())
        .build();
    assert_eq!(search.filter_suggestions().len(), 2);
    let refs: Vec<&Md3SearchItem> = options.iter().collect();

    assert_eq!(search.select_next(refs.len()), Some(0));
    assert_eq!(search.selected_value(&refs), Some("chameleon"));
    assert_eq!(search.select_next(refs.len()), Some(1));
    assert_eq!(search.selected_value(&refs), Some("elephant"));
    assert_eq!(search.select_next(refs.len()), Some(0));
    assert_eq!(search.select_previous(refs.len()), Some(1));
}

/// Disabled text fields and search bars paint the Flutter/M3 `onSurface`
/// tints: fill 4 %, indicator 38 %, outline 12 %, content 38 %.
///
/// Sources: `input_decorator.dart` › `_InputDecoratorDefaultsM3`
/// (`fillColor`, `activeIndicatorBorder`, `outlineBorder`, `labelStyle`,
/// `hintStyle`); Flutter's `SearchBar` has no disabled flag, so the disabled
/// search bar follows the M3 search specs (`onSurface` 12 % container/border,
/// 38 % content).
#[test]
fn disabled_field_and_search_use_m3_opacity_tokens() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .value("Ada")
            .disabled(true)
            .spawn(parent, theme)
    });
    let outlined = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Outlined")
            .variant(Md3TextFieldVariant::Outlined)
            .disabled(true)
            .spawn(parent, theme)
    });
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .disabled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    // Filled: `onSurface` 4 % fill, 38 % bottom indicator. The fill
    // paints on the decorated container child (B25-01).
    let fill = component::<BackgroundColor>(&app, text_field_container(&app, filled)).0;
    assert!(
        (fill.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.04)).abs()
            < EPSILON
    );
    assert_eq!(fill.to_srgba().red, scheme.on_surface.to_srgba().red);
    let filled_border = component::<BorderColor>(&app, filled).top;
    assert!(
        (filled_border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
            < EPSILON
    );
    assert_eq!(
        filled_border.to_srgba().red,
        scheme.on_surface.to_srgba().red
    );
    assert!(
        app.world().get::<ThemeBorderColor>(filled).is_none(),
        "disabled indicators must not carry the opaque theme mirror"
    );

    // Outlined: `onSurface` 12 % outline, transparent container.
    let outlined_border = component::<BorderColor>(&app, outlined).top;
    assert!(
        (outlined_border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12))
            .abs()
            < EPSILON
    );
    assert_eq!(
        outlined_border.to_srgba().red,
        scheme.on_surface.to_srgba().red
    );

    // Label and entered value are `onSurface` at 38 %.
    for (root, needle) in [(filled, "Locked"), (filled, "Ada"), (outlined, "Outlined")] {
        let text = find_text(&app, root, needle).expect("disabled label/value");
        let color = component::<TextColor>(&app, text).0;
        assert!(
            (color.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
                < EPSILON,
            "{needle}"
        );
        assert!(
            app.world().get::<ThemeTextColor>(text).is_none(),
            "disabled content must not carry the opaque theme mirror"
        );
    }

    // Search bar container/border are `onSurface` at 12 %, the query text 38 %.
    let bar = children_of(&app, search)
        .first()
        .copied()
        .expect("search bar");
    let bar_background = component::<BackgroundColor>(&app, bar).0;
    assert!(
        (bar_background.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12))
            .abs()
            < EPSILON
    );
    let bar_border = component::<BorderColor>(&app, bar).top;
    assert!(
        (bar_border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12)).abs()
            < EPSILON
    );
    let query = find_text(&app, search, "Search").expect("search placeholder");
    let query_color = component::<TextColor>(&app, query).0;
    assert!(
        (query_color.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
            < EPSILON
    );
}

/// The default Autocomplete option list is capped at 200 dp.
///
/// Ports `test/autocomplete_test.dart` ("the default Autocomplete options
/// widget has a maximum height of 200").
#[test]
fn autocomplete_options_are_capped_at_the_panel_max() {
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Documents"),
                Md3SearchItem::new("Downloads"),
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let panel = search_panel(&app, search);
    // WP-9 (N-34): panel cap is now the Flutter-derived 560 dp default
    // (240 dp minimum), replacing the former 200 dp gallery cap.
    assert_eq!(component::<Node>(&app, panel).min_height, Val::Px(240.0));
    assert_eq!(component::<Node>(&app, panel).max_height, Val::Px(560.0));
}
