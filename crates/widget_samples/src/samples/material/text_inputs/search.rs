//! Md3Search sample (MD3-T03).

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchItem, Md3SearchState, Md3SearchStyle,
};
use bevy_ui_material::core::events::{Activate, Md3SearchViewClosed, Md3SearchViewOpened};
use bevy_ui_material::{
    Md3ButtonIcon, Md3IconId, Md3Theme, SemanticToken, ThemeTextColor, material_symbol_glyph,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Builds the sample suggestion list: component and token names, each tagged
/// with its group.
fn component_suggestions() -> Vec<Md3SearchItem> {
    vec![
        Md3SearchItem::new("Card").with_group("Components"),
        Md3SearchItem::new("Carousel").with_group("Components"),
        Md3SearchItem::new("Chip").with_group("Components"),
        Md3SearchItem::new("Button").with_group("Components"),
        Md3SearchItem::new("Primary").with_group("Tokens"),
        Md3SearchItem::new("Surface").with_group("Tokens"),
    ]
}

/// Spawns the typical leading search affordance for a sample search bar
/// (B25-10); the widget only renders the leading slot the host supplies.
fn leading_search_icon(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    let scheme = theme.color_scheme();
    let mut icon = parent.spawn((
        Node {
            width: Val::Px(24.0),
            height: Val::Px(24.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ));
    icon.with_children(|child| {
        child.spawn((
            Md3ButtonIcon {
                icon: Md3IconId::Search,
            },
            Text::new(material_symbol_glyph(&Md3IconId::Search)),
            TextFont {
                font_size: FontSize::Px(24.0),
                ..default()
            },
            TextColor(scheme.on_surface_variant),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            Pickable::IGNORE,
        ));
    });
    icon.id()
}

/// Reports text edits, submissions, and view open/close events from a search
/// bar in the status pill, prefixed with `label`.
fn observe_search(
    cx: &mut SampleContext<'_, '_, '_>,
    search: Entity,
    status: Entity,
    label: &'static str,
) {
    helpers::observe_text_events(cx, search, status, label);
    cx.commands.entity(search).observe(
        move |_: On<Md3SearchViewOpened>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("{label} view opened"));
        },
    );
    cx.commands.entity(search).observe(
        move |_: On<Md3SearchViewClosed>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("{label} view closed"));
        },
    );
}

/// MD3-T03: contained and divided search bars, disabled state, filtered and
/// grouped search views, and controls that open, close, and rewrite the live
/// query.
pub(super) fn spawn_search(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Search",
        "Contained and divided search bars plus expandable views with grouped and filtered suggestions.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a search bar to open its view, type to filter, and pick a suggestion.",
    );

    let bars = helpers::section(cx, page, "Search bars and controls");
    let row = helpers::row(cx, bars);

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Contained · interactive search bar");
    let bar = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading_search_icon(parent, theme)))
            .style(Md3SearchStyle::Contained)
            .placeholder("Search components")
            .clear_button(true)
            .full_screen(false)
            .view_constraints(280.0, 120.0)
            .panel_max_height_dp(190.0)
            .suggestions(component_suggestions())
            .spawn(parent, theme)
    });
    observe_search(cx, bar, status, "Contained search");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Divided · prefilled query");
    let divided = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading_search_icon(parent, theme)))
            .style(Md3SearchStyle::Divided)
            .placeholder("Search components")
            .query("card")
            .clear_button(true)
            .full_screen(false)
            .view_constraints(280.0, 120.0)
            .panel_max_height_dp(190.0)
            .suggestions(component_suggestions())
            .spawn(parent, theme)
    });
    observe_search(cx, divided, status, "Divided search");

    let cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, cell, "Disabled");
    let _ = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading_search_icon(parent, theme)))
            .placeholder("Search unavailable")
            .disabled(true)
            .full_screen(false)
            .spawn(parent, theme)
    });

    let controls_row = helpers::row(cx, bars);
    let open = helpers::action_button(cx, controls_row, "Open view");
    cx.commands.entity(open).observe(
        move |_: On<Activate>,
              mut searches: Query<&mut Md3SearchState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = searches.get_mut(bar) {
                let _ = state.open_view();
                helpers::update_status(&mut texts, status, "Contained search view opened");
            }
        },
    );

    let close = helpers::action_button(cx, controls_row, "Close view");
    cx.commands.entity(close).observe(
        move |_: On<Activate>,
              mut searches: Query<&mut Md3SearchState>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = searches.get_mut(bar) {
                let _ = state.close_view();
                helpers::update_status(&mut texts, status, "Contained search view closed");
            }
        },
    );

    let set_query = helpers::action_button(cx, controls_row, "Query \"button\"");
    cx.commands.entity(set_query).observe(
        move |_: On<Activate>,
              mut searches: Query<&mut Md3SearchState>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            if let Ok(mut state) = searches.get_mut(bar) {
                if let Some(changed) = state.set_query(bar, "button") {
                    commands.trigger(changed);
                }
                helpers::update_status(&mut texts, status, "Query set to \"button\"");
            }
        },
    );

    let views = helpers::section(cx, page, "Pinned search views");
    // The stage must contain caption + bar (56 dp) + the 190 dp panel:
    // 24 dp padding/border + caption + gaps + 56 + 190 ≈ 294 dp (B25-09).
    let stage = helpers::stage(cx, views, 310.0);
    let row = helpers::row(cx, stage);

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Grouped suggestions");
    let grouped = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading_search_icon(parent, theme)))
            .placeholder("Search components")
            .expanded(true)
            .full_screen(false)
            .view_constraints(280.0, 120.0)
            .panel_max_height_dp(190.0)
            .suggestions(component_suggestions())
            .spawn(parent, theme)
    });
    observe_search(cx, grouped, status, "Grouped view");

    let cell = helpers::cell(cx, row, 47.0);
    helpers::caption(cx, cell, "Filtered suggestions for \"car\"");
    let filtered = helpers::spawn_widget(cx, cell, |parent, theme| {
        Md3Search::new()
            .leading(Some(leading_search_icon(parent, theme)))
            .placeholder("Search components")
            .query("car")
            .expanded(true)
            .clear_button(true)
            .full_screen(false)
            .view_constraints(280.0, 120.0)
            .panel_max_height_dp(190.0)
            .suggestions(component_suggestions())
            .spawn(parent, theme)
    });
    observe_search(cx, filtered, status, "Filtered view");
}
