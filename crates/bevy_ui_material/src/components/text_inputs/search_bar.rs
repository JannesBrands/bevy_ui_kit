//! Builder, visual shell, and view panel of a Material Design 3 search surface.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query};
use bevy::ecs::world::{DeferredWorld, World};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::events::PointerClick;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{
    FontSize, LetterSpacing, LineBreak, TextColor, TextFont, TextLayout, TextReadWriteMode,
};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, GlobalZIndex, Node,
    PositionType, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy::ui_widgets::TextInput;
use bevy_ui_foundation::KeyboardScrollExempt;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::interaction::{
    Md3InteractionState, Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::Md3Disabled;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color,
};
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeColorAlpha, ThemeTextColor,
};

use super::interaction::{
    on_clear_action_activate, on_clear_action_click, on_text_field_pointer_drag,
    on_text_field_pointer_release, on_text_input_click,
};
use super::labels::{Md3BuiltInLabel, md3_builtin_label};
use super::markers::{
    Md3NativeTextInput, Md3SearchBarContainer, Md3SearchBarOverlayColor, Md3SearchClearButton,
    Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchSuggestionButton, Md3SearchViewHeading,
    Md3SearchViewIcon, Md3TextClickLatch, clear_button_icon, clear_button_node,
    clear_button_visibility,
};
use super::motion::{Md3SearchAnchorMotion, Md3SearchViewMotion, body_large_letter_spacing};
// The panel spawn lives in `search_panel` (line-limit split); the
// re-export keeps the animation sync's `search_bar::` import path.
use super::search_bar_constraints::Md3SearchBarWidthConstraints;
use super::search_bar_style::queue_search_slot_foreground;
pub(super) use super::search_bar_style::search_view_token;
pub(super) use super::search_panel::{
    search_view_panel_node, spawn_search_view_divider, spawn_search_view_panel,
};
use super::search_state::{
    Md3SearchItem, Md3SearchState, Md3SearchStyle, SEARCH_VIEW_BAR_HEIGHT_DP,
    SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP,
};
use super::text_field_pointer::{
    on_text_field_pointer_click_place, on_text_field_pointer_drag_select,
    on_text_field_pointer_press,
};
use super::text_state::{native_editable_text, seed_editor_letter_tracking};
use super::visual_sync_a11y::init_a11y_text_geometry;

/// Builder for a Material Design 3 search surface.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Md3Search {
    state: Md3SearchState,
    disabled: bool,
    clear_button: bool,
    pub(super) leading: Option<Entity>,
    pub(super) trailing: Vec<Entity>,
    pub(super) width_range: (f32, f32),
    pub(super) bar_border_width: Option<f32>,
    pub(super) elevation: Option<ThemeElevation>,
    pub(super) shadow_color: Option<Color>,
    pub(super) surface_tint_color: Option<Color>,
    pub(super) overlay_color: Option<Color>,
    pub(super) side_color: Option<Color>,
    pub(super) padding_x_dp: Option<f32>,
    theme_data: Option<crate::foundations::component_themes_more::Md3SearchBarThemeData>,
    view_theme_data: Option<crate::foundations::component_themes_more::Md3SearchViewThemeData>,
}

impl Md3Search {
    /// Creates an empty, collapsed search builder.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: Md3SearchState::new(),
            disabled: false,
            clear_button: false,
            leading: None,
            trailing: Vec::new(),
            width_range: (360.0, 800.0),
            bar_border_width: None,
            elevation: None,
            shadow_color: None,
            surface_tint_color: None,
            overlay_color: None,
            side_color: None,
            padding_x_dp: None,
            theme_data: None,
            view_theme_data: None,
        }
    }

    /// Sets the search-bar component-theme overrides
    /// (`SearchBarThemeData`, WP-24-5) resolved over
    /// `Md3Theme::search_bar_theme`.
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3SearchBarThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the search-view component-theme overrides
    /// (`SearchViewThemeData`, WP-24-5) resolved over
    /// `Md3Theme::search_view_theme`; stamped onto the spawned
    /// state so the runtime open path resolves the same theme.
    #[must_use]
    pub const fn view_theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3SearchViewThemeData,
    ) -> Self {
        self.view_theme_data = Some(theme_data);
        self
    }

    /// Selects the contained or divided style.
    #[must_use]
    pub const fn style(mut self, style: Md3SearchStyle) -> Self {
        self.state.style = style;
        self
    }

    /// Sets the placeholder shown while the query is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
    }

    /// Sets the initial query.
    #[must_use]
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.state.query = query.into();
        self.state.cursor = self.state.query.len();
        self
    }

    /// Opens or closes the search view.
    ///
    /// An explicit `true` pins the view open, so the gallery's `AutoFocus` on
    /// the bar cannot close it when input focus moves to the native editor.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.state.expanded = expanded;
        self.state.expand_pinned = expanded;
        self
    }

    /// Replaces the suggestion list.
    #[must_use]
    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = Md3SearchItem>) -> Self {
        self.state.suggestions = suggestions.into_iter().collect();
        self
    }

    /// Sets the host suggestion builder (WP-26-9/MAT-20; Flutter's
    /// `SearchAnchor.suggestionsBuilder`): receives the raw query
    /// and the full suggestion list, returns the indices to show
    /// in host order. While set, it replaces the internal nucleo
    /// ranking in [`Md3SearchState::filter_suggestions`].
    #[must_use]
    pub const fn suggestions_callback(
        mut self,
        callback: fn(&str, &[Md3SearchItem]) -> Vec<usize>,
    ) -> Self {
        self.state.suggestions_callback = Some(callback);
        self
    }

    /// Replaces the result list.
    #[must_use]
    pub fn results(mut self, results: impl IntoIterator<Item = Md3SearchItem>) -> Self {
        self.state.results = results.into_iter().collect();
        self
    }

    /// Caps the number of returned results.
    #[must_use]
    pub const fn max_results(mut self, max_results: usize) -> Self {
        self.state.max_results = Some(max_results);
        self
    }

    /// Sets the grapheme limit enforced on the query.
    ///
    /// Mirrors `Md3TextField::max_chars`: insertions are truncated to the
    /// remaining budget and the native mirror inherits the same limit.
    #[must_use]
    pub fn max_chars(mut self, max_chars: usize) -> Self {
        self.state.set_max_chars(Some(max_chars));
        self
    }

    /// Disables the search surface.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps the search surface focusable but blocks query edits.
    ///
    /// The search view still expands on focus, suggestions stay navigable with
    /// the arrow keys, and `Enter` still submits the current query.
    #[must_use]
    pub const fn read_only(mut self, read_only: bool) -> Self {
        self.state.read_only = read_only;
        self
    }

    /// Swaps Left/Right under RTL (visual arrows, WP-27-1/TXT-06).
    /// Default `false`: Flutter's arrow intents are logical even
    /// in RTL.
    #[must_use]
    pub const fn visual_arrow_swap(mut self, swap: bool) -> Self {
        self.state.visual_arrow_swap = swap;
        self
    }

    /// Shows a clear trailing action while the bar holds a query.
    ///
    /// Mirrors the `SearchBar.trailing` clear affordance: the action is visible
    /// while the bar is focused, enabled, writable, and non-empty, and clears the
    /// query without closing the suggestion list, like
    /// `SearchController.clear()` (`search_anchor.dart`).
    #[must_use]
    pub const fn clear_button(mut self, clear_button: bool) -> Self {
        self.clear_button = clear_button;
        self
    }

    /// Sets the suggestion panel maximum height in dp (WP-9, N-34;
    /// default 560, with Flutter's 240 dp panel minimum at spawn).
    #[must_use]
    pub const fn panel_max_height_dp(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.state.panel_max_height_dp = height_dp;
        }
        self
    }

    /// Sets whether the view opens full-screen (Flutter
    /// `SearchAnchor.isFullScreen`, `search_anchor.dart:228`).
    ///
    /// Without this call the platform default applies: mobile hosts
    /// (touch profile `Some(true)`, or a non-desktop build target)
    /// open full-screen with a `72 dp` header bar, square corners, and
    /// no panel padding; desktop hosts open as a floating `28 dp`
    /// panel (`search_anchor.dart:558-564, 1156-1160, 1951-1953`).
    #[must_use]
    pub const fn full_screen(mut self, full_screen: bool) -> Self {
        self.state.is_full_screen = Some(full_screen);
        self
    }

    /// Sets the view's minimum constraints in dp (Flutter
    /// `viewConstraints`, M3 default `360 x 240`,
    /// `search_anchor.dart:1962`). Non-finite or negative values are
    /// ignored per component.
    #[must_use]
    pub const fn view_constraints(mut self, min_width_dp: f32, min_height_dp: f32) -> Self {
        if min_width_dp.is_finite() && min_width_dp >= 0.0 {
            self.state.view_min_width_dp = min_width_dp;
        }
        if min_height_dp.is_finite() && min_height_dp >= 0.0 {
            self.state.view_min_height_dp = min_height_dp;
        }
        self
    }

    /// Caps the view width at `min(view_max_width_dp, screen_width_dp)`
    /// (Flutter `maxWidth = min(widget.viewMaxWidth, _screenSize.width)`,
    /// `search_anchor.dart:1138`). Unusable inputs resolve through
    /// [`super::search_state::search_view_resolved_max_width_dp`] and an
    /// empty result leaves the panel uncapped.
    #[must_use]
    pub fn view_max_width_dp(mut self, view_max_width_dp: f32, screen_width_dp: f32) -> Self {
        let resolved = super::search_state::search_view_resolved_max_width_dp(
            view_max_width_dp,
            screen_width_dp,
        );
        self.state.view_max_width_dp = (resolved > 0.0).then_some(resolved);
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> &Md3SearchState {
        &self.state
    }

    /// Returns `true` when the builder marks the surface as disabled.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Consumes the builder and returns the search state.
    #[must_use]
    pub fn build(self) -> Md3SearchState {
        self.state
    }

    /// Spawns the default `bevy_ui` visual shell below `parent`.
    ///
    /// The returned entity owns the [`Md3SearchState`] plus an
    /// [`Md3InteractionState`]. When the state is expanded, grouped suggestions
    /// are rendered below the bar. The query child mirrors the query into a
    /// native [`TextInput`] buffer (see [`Md3NativeTextInput`]).
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        let (background_token, border_token) = if self.state.style.is_divided() {
            (SemanticToken::Surface, SemanticToken::OutlineVariant)
        } else {
            (
                SemanticToken::SurfaceContainerHigh,
                SemanticToken::OutlineVariant,
            )
        };

        // WP-24-5: effective bar/view themes = builder clones filled
        // from the `Md3Theme` fields; the view theme is stamped onto
        // the spawned state so the runtime panel spawn (animation
        // path, which only sees the component state) resolves it too.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.search_bar_theme.as_ref());
        let view_theme_data = self
            .view_theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.search_view_theme.as_ref())
            .filled_from_opt(self.state.view_theme_data.as_ref());
        let background_token = theme_data.background_color.unwrap_or(background_token);
        // WP-26-6/NAV-13: elevation/shadow/tint/overlay/side/padding
        // resolve `widget > theme > M3 default` (`search_anchor.dart:
        // 1689-1724`) onto the bar container below. The continuous
        // theme `*_dp` wins over the discrete level field (WP-26-1
        // precedent); invalid theme padding is ignored.
        let resolved_elevation = if self.disabled {
            ThemeElevation::new(ElevationLevel::Level0)
        } else {
            self.elevation
                .or_else(|| {
                    theme_data
                        .elevation_dp
                        .filter(|dp| dp.is_finite() && *dp >= 0.0)
                        .map(ThemeElevation::at_dp)
                })
                .or_else(|| theme_data.elevation.map(ThemeElevation::new))
                .unwrap_or_else(|| ThemeElevation::new(ElevationLevel::Level3))
        };
        let resolved_shadow_color = self.shadow_color.or(theme_data.shadow_color);
        let resolved_surface_tint = self.surface_tint_color.or(theme_data.surface_tint_color);
        let resolved_overlay_color = self.overlay_color.or(theme_data.overlay_color);
        let resolved_side_color = self.side_color.or(theme_data.side_color);
        let resolved_padding_x_dp = self.padding_x_dp.or_else(|| {
            theme_data
                .padding_x_dp
                .filter(|padding| padding.is_finite() && *padding >= 0.0)
        });
        let mut stamped_state = self.state.clone();
        if view_theme_data.background_color.is_some()
            || view_theme_data.elevation.is_some()
            || view_theme_data.shape.is_some()
        {
            stamped_state.view_theme_data = Some(view_theme_data);
        }

        let a11y_label = if self.state.placeholder.is_empty() {
            md3_builtin_label(&theme.locale, Md3BuiltInLabel::Search).to_owned()
        } else {
            self.state.placeholder.clone()
        };
        let mut a11y = Md3A11yMeta::new(Md3A11yRole::SearchBox).with_label(a11y_label);
        if self.disabled {
            a11y = a11y.with_disabled();
        }
        if !self.state.query.is_empty() {
            a11y = a11y.with_value_text(self.state.query.clone());
        }
        // WP-9/T28: spawn-time grapheme geometry (see `Md3TextField`).
        let (anchor, caret) = self.state.a11y_text_selection_graphemes();
        init_a11y_text_geometry(
            &mut a11y,
            &self.state.query,
            anchor,
            caret,
            self.state.read_only,
        );
        a11y.expanded = Some(self.state.expanded);

        let mut entity = parent.spawn((
            stamped_state.clone(),
            Md3SearchAnchorMotion::spawned(&self.state),
            Md3TouchGestureState::default(),
            // WP-6/T18: press/click latch for headless click placement.
            Md3TextClickLatch::default(),
            Md3InteractionState {
                disabled: self.disabled,
                ..Md3InteractionState::default()
            },
            a11y,
            PickingInteraction::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            // WP-7 follow-up: query arrow keys stay with the search
            // surface while focus is inside it (foundation keyboard
            // scrolling skips exempt subtrees).
            KeyboardScrollExempt,
            // WP-9 (N-33): elevation lives on the bar container below,
            // not on this column root.
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..Node::default()
            },
            ThemeBackgroundColor::new(SemanticToken::Surface),
        ));
        if self.disabled {
            entity.insert(Md3Disabled);
        }

        let query = self.state.query.clone();
        let native_query = self.state.query.clone();
        let owner = entity.id();
        let disabled = self.disabled;
        let placeholder = self.state.placeholder.clone();
        let expanded = self.state.expanded;
        let query_present = !query.is_empty();
        let font_size = 16.0 * theme.effective_text_scale();
        // M3 disabled search bar: `onSurface` container and border at 12 %,
        // query/placeholder content at 38 % (search bars use the same disabled
        // token family as M3 buttons; Flutter's `SearchBar` has no disabled
        // flag, so the crate follows the M3 component specs › Disabled).
        let disabled_content = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
        let disabled_container = disabled_color(&scheme, DISABLED_CONTAINER_OPACITY);
        let bar_background = if disabled {
            disabled_container
        } else if let Some(tint) = resolved_surface_tint {
            apply_surface_tint(
                scheme.color(background_token),
                Some(tint),
                resolved_elevation.dp(),
            )
        } else {
            scheme.color(background_token)
        };
        let bar_border = if disabled {
            disabled_container
        } else {
            resolved_side_color.unwrap_or_else(|| scheme.color(border_token))
        };
        let bar_content = if disabled {
            disabled_content
        } else {
            scheme.color(SemanticToken::OnSurface)
        };
        let placeholder_content = if disabled {
            disabled_content
        } else {
            scheme.color(SemanticToken::OnSurfaceVariant)
        };
        let bar_radius = theme_data
            .shape
            .and_then(|shape| {
                let radius = shape.top_left;
                (radius.is_finite() && radius >= 0.0).then_some(radius)
            })
            .unwrap_or_else(|| {
                if self.state.style.is_divided() {
                    8.0
                } else {
                    28.0
                }
            });

        // WP-9 (N-33): width constraints on the bar container, border
        // only when divided (or explicitly configured), narrower
        // horizontal padding once a leading slot is present.
        let bar_border_width = self.bar_border_width.unwrap_or_else(|| {
            if self.state.style.is_divided() {
                1.0
            } else {
                0.0
            }
        });
        let bar_padding_x = resolved_padding_x_dp
            .unwrap_or_else(|| if self.leading.is_some() { 8.0 } else { 20.0 });
        let bar_elevation = resolved_elevation;
        // Slot foreground role (WP-9 step 5): leading/trailing trees get
        // the search content role like app-bar/drawer slots.
        {
            let slot_color = scheme.color(SemanticToken::OnSurfaceVariant);
            let mut slots: Vec<Entity> = Vec::new();
            if let Some(leading) = self.leading {
                slots.push(leading);
            }
            slots.extend(self.trailing.iter().copied());
            queue_search_slot_foreground(
                &mut entity.commands(),
                &slots,
                SemanticToken::OnSurfaceVariant,
                slot_color,
            );
        }
        // Full-screen views open under a taller header bar
        // (`fullScreenBarHeight = 72`, `search_anchor.dart:1937`); the
        // floating view keeps the bar's own `56 dp` minimum
        // (`search_anchor.dart:1911-1912`).
        let bar_min_height_dp = if self
            .state
            .resolved_full_screen(theme.preferred_touch_profile)
        {
            SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP
        } else {
            SEARCH_VIEW_BAR_HEIGHT_DP
        };
        entity.with_children(|child| {
            let mut bar = child.spawn((
                Md3SearchBarContainer,
                ThemeColorAlpha::new(1.0),
                bar_elevation,
                // WP-28-1/F-19-Rest: the open search route's transparent
                // barrier (GlobalZIndex 1) covers the viewport, so the bar
                // stays interactive above it while the panel (GlobalZIndex
                // 2) renders over the content below.
                GlobalZIndex(2),
                Md3SearchBarWidthConstraints::new(self.width_range.0, self.width_range.1),
                Node {
                    width: Val::Percent(100.0),
                    min_width: Val::Px(self.width_range.0),
                    max_width: Val::Px(self.width_range.1),
                    min_height: Val::Px(bar_min_height_dp),
                    padding: UiRect::axes(Val::Px(bar_padding_x), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(bar_border_width)),
                    border_radius: BorderRadius::all(Val::Px(bar_radius)),
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                BackgroundColor(bar_background),
                BorderColor::all(bar_border),
            ));
            // WP-26-6/NAV-13: shadow/overlay ride on the container;
            // a resolved tint/side paints as a snapshot, so its
            // token binding stays off (the sync would repaint the
            // untinted fill / token border over the snapshot).
            if let Some(shadow) = resolved_shadow_color {
                bar.insert(ThemeShadowColor::new(shadow));
            }
            if let Some(overlay) = resolved_overlay_color {
                bar.insert(Md3SearchBarOverlayColor(overlay));
            }
            if !disabled {
                if resolved_surface_tint.is_none() {
                    bar.insert(ThemeBackgroundColor::new(background_token));
                }
                if bar_border_width > 0.0 && resolved_side_color.is_none() {
                    bar.insert(ThemeBorderColor::new(border_token));
                }
            }
            let bar_id = bar.id();
            let (display, token, color) = if query.is_empty() {
                (
                    String::new(),
                    SemanticToken::OnSurfaceVariant,
                    placeholder_content,
                )
            } else {
                (query.clone(), SemanticToken::OnSurface, bar_content)
            };
            let placeholder_text = if display.is_empty() {
                placeholder.clone()
            } else {
                String::new()
            };
            bar.with_children(|bar_child| {
                if let Some(leading) = self.leading {
                    bar_child.commands().entity(leading).insert(ChildOf(bar_id));
                }
                // Spawned before the query, so it is painted behind the text.
                super::markers::spawn_selection_pool(
                    bar_child,
                    owner,
                    font_size,
                    theme.text_selection_theme.and_then(|t| t.selection_color),
                    &scheme,
                );
                // WP-28-1/TXT-04 rest: the search query lives in the
                // same internal single-line scroll viewport as text
                // fields (`NoWrap` + horizontal scroll), so macOS
                // Home/End/Page scroll the query viewport
                // (`editable_text.dart:5651-5687`).
                let scroll_view = {
                    let mut bar_commands = bar_child.commands();
                    super::markers::spawn_value_scroll_view(
                        &mut bar_commands,
                        bar_id,
                        owner,
                        false,
                        None,
                    )
                };
                {
                    // Query and hint styles default to `bodyLarge`
                    // (`search_anchor.dart:1903-1908`), tracking 0.5 sp
                    // (`typography.dart:2109`): the span carries it as a
                    // component and the native editor buffer gets the
                    // same value seeded (Bevy's editor style sync never
                    // reads the component; see
                    // `seed_editor_letter_tracking`).
                    let tracking = body_large_letter_spacing(font_size);
                    let mut editable =
                        native_editable_text(&native_query, self.state.max_chars, false);
                    seed_editor_letter_tracking(&mut editable, tracking);
                    let mut query_commands = bar_child.commands();
                    let mut query_text = query_commands.spawn((
                        Md3SearchQueryText,
                        Md3NativeTextInput::new(owner, native_query.clone()),
                        Text::new(display),
                        TextFont {
                            font_size: FontSize::Px(font_size),
                            ..TextFont::default()
                        },
                        LetterSpacing::Px(tracking),
                        TextColor(color),
                        Node {
                            width: Val::Percent(100.0),
                            flex_shrink: 0.0,
                            ..Node::default()
                        },
                        TextLayout::linebreak(LineBreak::NoWrap),
                        ChildOf(scroll_view),
                        TextInput,
                        editable,
                        super::native_sync::soft_keyboard_hints_for_search(),
                    ));
                    if !disabled {
                        query_text.insert(ThemeTextColor::new(token));
                    }
                    if disabled || self.state.read_only {
                        query_text.insert(TextReadWriteMode::ReadOnly);
                    }
                }
                // Separate hint node: the editor mirror above is rewritten by
                // Bevy's `TextInputPlugin`, which would erase a placeholder
                // painted on the same entity as soon as the query is empty.
                // It lives inside the scroll viewport, absolutely pinned
                // to its origin (B25-08/B-22-01), so it starts at the
                // query x instead of trailing the `flex_grow` viewport.
                let mut placeholder_commands = bar_child.commands();
                let mut placeholder_entity = placeholder_commands.spawn((
                    Md3SearchPlaceholderText,
                    ChildOf(scroll_view),
                    Text::new(placeholder_text),
                    TextFont {
                        font_size: FontSize::Px(font_size),
                        ..TextFont::default()
                    },
                    // Hint style defaults to `bodyLarge` too
                    // (`search_anchor.dart:1907-1908`).
                    LetterSpacing::Px(body_large_letter_spacing(font_size)),
                    TextColor(placeholder_content),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        ..Node::default()
                    },
                ));
                if !disabled {
                    placeholder_entity.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
                }
                super::markers::spawn_text_field_caret(
                    bar_child,
                    owner,
                    2.0,
                    font_size,
                    1.0,
                    scheme.color(SemanticToken::Primary),
                    Some(SemanticToken::Primary),
                );
                for trailing in &self.trailing {
                    bar_child
                        .commands()
                        .entity(*trailing)
                        .insert(ChildOf(bar_id));
                }
                if self.clear_button {
                    let clear_visible =
                        !disabled && !self.state.read_only && self.state.focused && query_present;
                    let clear_color = if disabled {
                        disabled_content
                    } else {
                        scheme.color(SemanticToken::OnSurfaceVariant)
                    };
                    let mut clear = bar_child.spawn((
                        Md3SearchClearButton { owner },
                        UiWidgetButton,
                        PickingInteraction::default(),
                        TabIndex(0),
                        Md3FocusRing::new(),
                        Md3A11yMeta::new(Md3A11yRole::Button)
                            .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Clear)),
                        clear_button_node(clear_visible),
                        BackgroundColor(Color::NONE),
                        clear_button_visibility(clear_visible),
                    ));
                    clear.observe(on_clear_action_click);
                    clear.observe(on_clear_action_activate);
                    clear.with_children(|glyph| {
                        glyph.spawn((
                            Md3SearchViewIcon,
                            clear_button_icon(24.0, clear_color),
                            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                        ));
                    });
                }
            });

            if !expanded {
                return;
            }
            // An initially expanded view is part of the static builder state
            // (the gallery renders it without a route push); only a runtime
            // open plays the 600 ms transition.
            spawn_search_view_panel(
                child,
                theme,
                &stamped_state,
                owner,
                Md3SearchViewMotion::settled(),
            );
        });
        entity.observe(on_text_input_click);
        // Long-press tracking mirrors the ripple surfaces: the press seeds
        // the touch-gesture origin, moves/drags feed the tap slop, and a
        // release resets the latch so a short tap never matures into a
        // long press after the pointer is up.
        entity.observe(track_md3_pointer_press);
        entity.observe(track_md3_pointer_move);
        entity.observe(on_text_field_pointer_drag);
        entity.observe(on_text_field_pointer_release);
        // Found-text WP-6/T14: headless pointer caret/selection
        // placement (steps aside when the native plugin is active).
        entity.observe(on_text_field_pointer_press);
        entity.observe(on_text_field_pointer_drag_select);
        entity.observe(on_text_field_pointer_click_place);
        entity.id()
    }
}

/// One rendered panel child, in spawn order: a group heading or a row.
///
/// The slot list is the single plan both the panel spawn and the
/// runtime recycling in `animation.rs` walk, so a recycled panel is
/// rebuilt to exactly the tree a fresh spawn would produce. Row
/// `position` is the render-order index across the suggestion and
/// result groups — the identity focus restoration keys on (see
/// `capture_search_row_focus`).
pub(super) enum Md3SearchViewSlot<'a> {
    /// Header/list divider (`Divider(height: 1)`,
    /// `search_anchor.dart:1110-1113`); always the first slot.
    Divider,
    /// Group heading text (non-empty groups only).
    Heading(&'a str),
    /// Suggestion/result row for one entry.
    Row {
        /// Entry rendered by the row.
        item: &'a Md3SearchItem,
        /// Whether this row is the highlighted entry.
        selected: bool,
        /// Render-order index of the row across all groups.
        position: usize,
    },
}

/// Plans the panel children for `state` in render order.
///
/// One filter pass for the suggestions: the ranked list drives both
/// the grouping and the highlight, instead of filtering again per
/// group. The render-path suggestion cap mirrors the results cap
/// (the public `grouped_suggestions()` API stays uncapped).
pub(super) fn search_view_slots(state: &Md3SearchState) -> Vec<Md3SearchViewSlot<'_>> {
    /// Pushes a heading (when the group name is non-empty) and its rows onto `slots`.
    fn push_group<'a>(
        slots: &mut Vec<Md3SearchViewSlot<'a>>,
        position: &mut usize,
        group: &'a str,
        items: &[&'a Md3SearchItem],
        selected_item: Option<&'a Md3SearchItem>,
    ) {
        if !group.is_empty() {
            slots.push(Md3SearchViewSlot::Heading(group));
        }
        for item in items {
            // Identity compare against the one highlighted entry: O(1)
            // per row instead of a `position` scan per row.
            let selected = selected_item.is_some_and(|selected| std::ptr::eq(selected, *item));
            slots.push(Md3SearchViewSlot::Row {
                item,
                selected,
                position: *position,
            });
            *position += 1;
        }
    }

    let filtered = state.filter_suggestions();
    let selected_item = state
        .selected_index
        .and_then(|index| filtered.get(index).copied());
    let suggestion_groups = Md3SearchState::group_items(filtered);
    // The divider between header and list is always rendered (the M3
    // default `shrinkWrap` is false, `search_anchor.dart:1188-1192`).
    let mut slots = vec![Md3SearchViewSlot::Divider];
    let mut position = 0usize;
    let mut suggestion_budget = state.max_results;
    for (group, items) in suggestion_groups {
        if suggestion_budget == Some(0) {
            break;
        }
        let take = suggestion_budget.map_or(items.len(), |budget| budget.min(items.len()));
        push_group(
            &mut slots,
            &mut position,
            group,
            &items[..take],
            selected_item,
        );
        if let Some(budget) = suggestion_budget.as_mut() {
            *budget -= take;
        }
    }
    // Results are rendered after the suggestions, which is where
    // `SearchAnchor` places its results view once the query is submitted.
    if !state.results.is_empty() {
        for (group, items) in state.grouped_results() {
            push_group(&mut slots, &mut position, group, &items, selected_item);
        }
    }
    slots
}

/// Spawns one group heading inside the panel.
pub(super) fn spawn_search_view_heading(
    parent: &mut ChildSpawnerCommands<'_>,
    group: &str,
    small_font_size: f32,
    heading_color: Color,
    heading_alpha: f32,
) -> Entity {
    parent
        .spawn((
            Md3SearchViewHeading,
            Text::new(group.to_owned()),
            TextFont {
                font_size: FontSize::Px(small_font_size),
                ..TextFont::default()
            },
            TextColor(heading_color),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            ThemeColorAlpha::new(heading_alpha),
        ))
        .id()
}

/// Spawns one suggestion/result row inside the panel.
///
/// The row entity carries the commit value, its focus identity, and
/// the a11y label; its single text child carries the visible label.
/// Recycled rows update exactly these components in place (see
/// `animation.rs`), so this spawn recipe is the parity reference for
/// both paths.
#[allow(
    clippy::too_many_arguments,
    reason = "row spawn mirrors the panel recipe (owner/entry/selection/position plus resolved colours)"
)]
pub(super) fn spawn_search_view_row(
    parent: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    item: &Md3SearchItem,
    selected: bool,
    position: usize,
    font_size: f32,
    scheme: &Md3ColorScheme,
    list_alpha: f32,
) -> Entity {
    let (token, color) = if selected {
        (SemanticToken::Primary, scheme.color(SemanticToken::Primary))
    } else {
        (
            SemanticToken::OnSurface,
            scheme.color(SemanticToken::OnSurface),
        )
    };
    let mut row_commands = parent.spawn((
        Md3SearchSuggestionButton {
            owner,
            value: item.value.clone(),
        },
        Md3SearchViewRowFocus {
            owner,
            value: item.value.clone(),
            position,
        },
        UiWidgetButton,
        PickingInteraction::default(),
        TabIndex(0),
        Md3FocusRing::new(),
        Md3A11yMeta::new(Md3A11yRole::Button).with_label(item.label.clone()),
        // One line box tall, like the text-only preview on the
        // Flutter side: the row stays clickable, but its 20 dp
        // height must not inflate the panel. A 32 dp minimum was
        // dragging every suggestion row 12 dp apart and pushed the
        // whole `Search – Search View` section 86 px past Flutter.
        Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(20.0),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..Node::default()
        },
        BackgroundColor(if selected {
            scheme.color(SemanticToken::SecondaryContainer)
        } else {
            Color::NONE
        }),
    ));
    if selected {
        row_commands.insert((
            ThemeBackgroundColor::new(SemanticToken::SecondaryContainer),
            ThemeColorAlpha::new(list_alpha),
        ));
    }
    row_commands.observe(on_search_suggestion_click);
    row_commands.observe(on_search_suggestion_activate);
    row_commands.with_children(|row_child| {
        row_child.spawn((
            Text::new(item.label.clone()),
            TextFont {
                font_size: FontSize::Px(font_size),
                ..TextFont::default()
            },
            TextColor(color),
            ThemeTextColor::new(token),
            ThemeColorAlpha::new(list_alpha),
        ));
    });
    row_commands.id()
}

/// Commits the suggestion row that received a pointer click.
fn on_search_suggestion_click(
    click: On<PointerClick>,
    buttons: Query<&Md3SearchSuggestionButton>,
    parents: Query<&ChildOf>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    commit_search_suggestion(
        click.original_event_target(),
        &buttons,
        &parents,
        &mut searches,
        &mut commands,
    );
}

/// Commits the suggestion row that received a keyboard `Activate`.
fn on_search_suggestion_activate(
    activate: On<Activate>,
    buttons: Query<&Md3SearchSuggestionButton>,
    parents: Query<&ChildOf>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    mut commands: Commands,
) {
    commit_search_suggestion(
        activate.entity,
        &buttons,
        &parents,
        &mut searches,
        &mut commands,
    );
}

/// Writes the activated suggestion value into the owning search state.
fn commit_search_suggestion(
    target: Entity,
    buttons: &Query<&Md3SearchSuggestionButton>,
    parents: &Query<&ChildOf>,
    searches: &mut Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    commands: &mut Commands,
) {
    let mut current = Some(target);
    let mut row = None;
    while let Some(entity) = current {
        if buttons.contains(entity) {
            row = Some(entity);
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some(row) = row else {
        return;
    };
    let Ok(button) = buttons.get(row) else {
        return;
    };
    let Ok((mut state, disabled)) = searches.get_mut(button.owner) else {
        return;
    };
    if disabled.is_some() {
        return;
    }
    if !state.expanded && state.query == button.value {
        return;
    }
    if let Some(changed) = state.set_query(button.owner, button.value.clone()) {
        commands.trigger(changed);
    }
    let _ = state.set_expanded(false);
    state.selected_index = None;
    commands.trigger(state.submit(button.owner));
}

/// Fingerprint of everything the rendered search view panel was built from.
///
/// Replaces the former deep-cloned snapshot (query + both item lists
/// cloned on every compare). [`Self::of`] computes a 64-bit `FNV-1a` hash
/// over:
///
/// - the length-prefixed string contents: the query, then every
///   suggestion/result label, group and value in order;
/// - the entry counts, the result cap, the selected index and the style.
///
/// It allocates nothing and makes one pass over the characters already in
/// `Md3SearchState`. Equality is hash equality: a change whose hash
/// collides is treated as unchanged and the panel keeps the previous rows.
///
/// With a 64-bit hash a collision is unlikely in normal use (birthday bound
/// around 2^32 distinct states), and the hashed state is local host data (not
/// adversarial input), so a missed repaint is the worst outcome. Hosts that
/// need exactness can force it by toggling any field.
///
/// Length prefixes keep field boundaries unambiguous (`"ab"+"c"` hashes
/// differently from `"a"+"bc"`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3SearchViewContent {
    /// FNV-1a fingerprint of the state the panel was built from.
    pub(super) hash: u64,
}

impl Md3SearchViewContent {
    /// Computes the fingerprint of the panel `state` would render.
    pub(super) fn of(state: &Md3SearchState) -> Self {
        Self {
            hash: Self::hash_of(state),
        }
    }

    /// Hashes the render-relevant fields of `state` (see the type docs
    /// for the collision contract).
    pub(super) fn hash_of(state: &Md3SearchState) -> u64 {
        /// Feeds `bytes` into the FNV-1a `hash`.
        fn mix(hash: &mut u64, bytes: &[u8]) {
            for byte in bytes {
                *hash ^= u64::from(*byte);
                *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        /// Feeds a length-prefixed string into `hash`.
        fn mix_str(hash: &mut u64, value: &str) {
            mix(hash, &value.len().to_le_bytes());
            mix(hash, value.as_bytes());
        }
        /// Feeds a presence tag and, when set, the value into `hash`.
        fn mix_opt_usize(hash: &mut u64, value: Option<usize>) {
            match value {
                Some(value) => {
                    mix(hash, &[1]);
                    mix(hash, &value.to_le_bytes());
                }
                None => mix(hash, &[0]),
            }
        }
        /// Feeds the count and the label, group and value of every item into `hash`.
        fn mix_items(hash: &mut u64, items: &[Md3SearchItem]) {
            mix(hash, &items.len().to_le_bytes());
            for item in items {
                mix_str(hash, &item.label);
                mix_str(hash, &item.group);
                mix_str(hash, &item.value);
            }
        }

        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        mix_str(&mut hash, &state.query);
        mix_items(&mut hash, &state.suggestions);
        mix_items(&mut hash, &state.results);
        mix_opt_usize(&mut hash, state.max_results);
        mix_opt_usize(&mut hash, state.selected_index);
        mix(&mut hash, &[u8::from(state.style.is_divided())]);
        mix(
            &mut hash,
            &state.panel_max_height_dp.to_bits().to_le_bytes(),
        );
        mix(
            &mut hash,
            &[u8::from(state.is_full_screen.unwrap_or(false))],
        );
        mix_opt_usize(&mut hash, state.is_full_screen.map(usize::from));
        mix(&mut hash, &state.view_min_width_dp.to_bits().to_le_bytes());
        mix(&mut hash, &state.view_min_height_dp.to_bits().to_le_bytes());
        match state.view_max_width_dp {
            Some(width) => {
                mix(&mut hash, &[1]);
                mix(&mut hash, &width.to_bits().to_le_bytes());
            }
            None => mix(&mut hash, &[0]),
        }
        hash
    }
}

/// Stores the fingerprint a rendered panel was built from.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3SearchViewRendered(pub(super) Md3SearchViewContent);

/// Focus identity of one rendered search-view row.
///
/// `sync_search_view_system` recycles rows by slot index, so a reused row
/// keeps its entity (and its focus) with the value and position rewritten
/// in place.
///
/// Only a despawned row would leave [`InputFocus`] dangling: an excess
/// slot, a heading/row kind mismatch, or a closing panel. Carrying the
/// owning search, the committed value and the render-order position on
/// the row lets the removal hooks remember which row held focus, so the
/// replacement row can receive it (see `restore_search_view_row_focus`).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(
    on_remove = capture_search_row_focus,
    on_despawn = capture_search_row_focus
)]
pub(super) struct Md3SearchViewRowFocus {
    /// Owning search entity.
    pub(super) owner: Entity,
    /// Committed value of the row as last rendered.
    pub(super) value: String,
    /// Render-order position of the row as last rendered.
    pub(super) position: usize,
}

/// One row whose focus must be restored onto its replacement.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Md3SearchViewFocusPending {
    owner: Entity,
    value: String,
    position: usize,
}

/// Rows captured at panel despawn, waiting for their replacement panel.
///
/// At most one entry per owning search: a rebuild replaces one panel, so
/// a second capture for the same owner supersedes the first.
#[derive(Resource, Debug, Default)]
pub(super) struct Md3SearchViewPendingFocus {
    pending: Vec<Md3SearchViewFocusPending>,
}

/// Remembers a row that held [`InputFocus`] at the moment it is removed.
///
/// Runs from both the `on_remove` and `on_despawn` hooks (whichever the
/// despawn path fires; writing the same pending entry twice is harmless).
/// Only the focused row is recorded — focus on the search field, the
/// clear button, or anywhere else leaves no entry, so the restore queued
/// by the replacement spawn stays a no-op instead of stealing focus.
fn capture_search_row_focus(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    let Some(focused) = world.get_resource_mut::<InputFocus>() else {
        return;
    };
    if focused.get() != Some(entity) {
        return;
    }
    let Some(row) = world.get::<Md3SearchViewRowFocus>(entity) else {
        return;
    };
    let pending = Md3SearchViewFocusPending {
        owner: row.owner,
        value: row.value.clone(),
        position: row.position,
    };
    match world.get_resource_mut::<Md3SearchViewPendingFocus>() {
        Some(mut restore) => {
            restore.pending.retain(|entry| entry.owner != pending.owner);
            restore.pending.push(pending);
        }
        None => {
            world.commands().insert_resource(Md3SearchViewPendingFocus {
                pending: vec![pending],
            });
        }
    }
}

/// Moves [`InputFocus`] onto the replacement row for a captured focus.
///
/// Queued by [`spawn_search_view_panel`] and by the recycling sync in
/// `animation.rs` behind the row spawns/despawns, so every replacement row
/// exists when this runs.
///
/// The match prefers the row with the same value *and* position, then the
/// same value, then the same position. Focus is only moved when it is
/// unset or still points at the despawned row (no longer a live entity):
/// if focus moved to a live entity in the meantime it is left where it is.
pub(super) fn restore_search_view_row_focus(world: &mut World, owner: Entity) {
    let pending = {
        let Some(mut restore) = world.get_resource_mut::<Md3SearchViewPendingFocus>() else {
            return;
        };
        let Some(index) = restore
            .pending
            .iter()
            .position(|entry| entry.owner == owner)
        else {
            return;
        };
        restore.pending.remove(index)
    };

    let mut candidates: Vec<(Entity, String, usize)> = Vec::new();
    {
        let mut rows = world.query::<(Entity, &Md3SearchViewRowFocus)>();
        for (entity, row) in rows.iter(world) {
            if row.owner == owner {
                candidates.push((entity, row.value.clone(), row.position));
            }
        }
    }
    let replacement = candidates
        .iter()
        .find(|(_, value, position)| *value == pending.value && *position == pending.position)
        .or_else(|| {
            candidates
                .iter()
                .filter(|(_, value, _)| *value == pending.value)
                .min_by_key(|(_, _, position)| *position)
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|(_, _, position)| *position == pending.position)
        })
        .map(|(entity, _, _)| *entity);
    let Some(replacement) = replacement else {
        return;
    };

    let current_is_live = world
        .get_resource::<InputFocus>()
        .and_then(InputFocus::get)
        .is_some_and(|current| world.get_entity(current).is_ok());
    if current_is_live {
        return;
    }
    let Some(mut focus) = world.get_resource_mut::<InputFocus>() else {
        return;
    };
    focus.set(replacement, FocusCause::Navigated);
}
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
#[cfg(test)]
mod tests {
    use super::super::markers::Md3SearchSuggestionButton;
    use super::super::{Md3TextInputsPlugin, search_state::Md3SearchState};
    use crate::components::text_inputs::Md3Search;
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy::prelude::{MinimalPlugins, Node};

    const fn placeholder_entity() -> Entity {
        Entity::PLACEHOLDER
    }

    #[test]
    fn search_builder_and_query_editing() {
        let entity = placeholder_entity();
        let mut state = Md3Search::new()
            .query("gr")
            .placeholder("Search fields")
            .expanded(true)
            .build();
        assert_eq!(state.query, "gr");
        assert_eq!(state.cursor, 2);
        assert!(state.expanded);

        assert!(state.insert_char(entity, 'a').is_some());
        assert_eq!(state.query, "gra");
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.query, "gr");
        assert!(state.set_query(entity, "gr").is_none());
        assert!(state.set_query(entity, "").is_some());

        let submitted = state.submit(entity);
        assert_eq!(submitted.value, "");
        assert!(state.clear(entity).is_none());

        state.query = "é".to_owned();
        state.cursor = 2;
        assert!(state.backspace(entity).is_some());
        assert_eq!(state.query, "");
    }

    fn row_for_value(app: &mut App, value: &str) -> Entity {
        let mut rows = app
            .world_mut()
            .query::<(Entity, &Md3SearchSuggestionButton)>();
        rows.iter(app.world())
            .find(|(_, row)| row.value == value)
            .map(|(entity, _)| entity)
            .expect("suggestion row")
    }

    #[test]
    fn search_view_rebuild_preserves_row_focus() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut owner = Entity::PLACEHOLDER;
        let search = Md3Search::new().expanded(true).suggestions([
            super::super::search_state::Md3SearchItem::new("apple"),
            super::super::search_state::Md3SearchItem::new("banana"),
            super::super::search_state::Md3SearchItem::new("cherry"),
        ]);
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                owner = search.spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();

        let old_banana = row_for_value(&mut app, "banana");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(old_banana, FocusCause::Navigated);

        // Changing the highlighted entry changes the rendered hash, so
        // `sync_search_view_system` recycles the panel in place: rows
        // keep their slot-index entities, only their text/selection
        // paint is rewritten.
        app.world_mut()
            .get_mut::<Md3SearchState>(owner)
            .expect("search state")
            .selected_index = Some(2);
        app.update();
        app.update();

        let new_banana = row_for_value(&mut app, "banana");
        assert_eq!(
            new_banana, old_banana,
            "recycling retains the banana row entity (no respawn, no focus rescue needed)"
        );
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(new_banana),
            "focus stays on the retained banana row across the rebuild"
        );

        // Focus elsewhere (the search bar itself) is never stolen by a rebuild.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(owner, FocusCause::Pressed);
        app.world_mut()
            .get_mut::<Md3SearchState>(owner)
            .expect("search state")
            .selected_index = Some(0);
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(owner),
            "rebuild does not steal focus from the bar"
        );
    }

    #[test]
    fn search_view_recycling_restores_focus_after_slot_kind_mismatch() {
        use super::super::search_state::Md3SearchItem;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut owner = Entity::PLACEHOLDER;
        let search = Md3Search::new()
            .expanded(true)
            .suggestions([Md3SearchItem::new("apple"), Md3SearchItem::new("banana")]);
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                owner = search.spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();

        let old_apple = row_for_value(&mut app, "apple");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(old_apple, FocusCause::Navigated);

        // Grouping both entries inserts a heading slot at index 0:
        // the apple row in slot 0 kind-mismatches and despawns (its
        // focus is captured), slot 1's entity is recycled into the
        // apple row, and a fresh banana row spawns. The pending-focus
        // restore must land on the recycled apple row.
        app.world_mut()
            .get_mut::<Md3SearchState>(owner)
            .expect("search state")
            .suggestions = vec![
            Md3SearchItem::new("apple").with_group("Files"),
            Md3SearchItem::new("banana").with_group("Files"),
        ];
        app.update();
        app.update();

        assert!(
            app.world().get_entity(old_apple).is_err(),
            "the mismatched apple row entity was despawned"
        );
        let apple_now = row_for_value(&mut app, "apple");
        assert_ne!(apple_now, old_apple);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(apple_now),
            "pending focus restores onto the recycled apple row"
        );
        let _ = row_for_value(&mut app, "banana");
    }
}
