//! iOS-style search field: builder, spawn, and live-filter helper.
//!
//! Spawns the shared text-field stack with a leading magnifier, a
//! trailing clear button, and optional scroll-driven chrome fading
//! (`search_scroll`). Mirrors Flutter's `CupertinoSearchTextField`
//! (`cupertino/search_field.dart`).

use super::CLEAR_BUTTON_ACCESSIBILITY_LABEL;
use super::search_scroll::CupertinoSearchScrollLink;
use super::text_field_stack::{
    CupertinoTextFieldScrollBinding, CupertinoTextFieldUndoController, TextFieldStackSpawn,
    spawn_text_field_stack,
};
use super::{
    AlignItems, BackgroundColor, BorderRadius, ChildOf, Commands, Component, CupertinoBgColor,
    CupertinoColors, CupertinoDynamicColor, CupertinoIcon, CupertinoKeyboardType,
    CupertinoOverlayVisibilityMode, CupertinoTextCapitalization,
    CupertinoTextFieldAccessibilityLabel, CupertinoTextFieldAutofocusRequest,
    CupertinoTextFieldState, CupertinoTextFieldSurface, CupertinoTextInputAction,
    CupertinoThemeData, Entity, Justify, Node, Pickable, SEARCH_FIELD_BORDER_RADIUS_DP,
    SEARCH_FIELD_ICON_SIZE_DP, SEARCH_FIELD_PADDING_X_DP, SEARCH_FIELD_PADDING_Y_DP,
    SEARCH_FIELD_PREFIX_INSET_DP, SEARCH_FIELD_SUFFIX_INSET_DP, TEXT_FIELD_LINE_HEIGHT_FACTOR,
    TabIndex, TextLayout, UiRect, Val, on_text_field_activate, on_text_field_click,
    on_text_field_magnifier_cancel, on_text_field_magnifier_drag_end, on_text_field_pointer_drag,
    on_text_field_pointer_press, on_text_field_secondary_press, solved_alpha_on_backdrop,
    solved_exact_on_backdrop, spawn_clear_button, text_field_semantics, text_justify,
};
use crate::components::shared::spawn_icon_text;
use accesskit::Role;
use bevy_ui_foundation::TextInputFormatter;
use bevy_ui_foundation::{AutofillHint, AutofillHints, KeyboardScrollExempt};

// ---------------------------------------------------------------------------
// Search field
// ---------------------------------------------------------------------------

/// Marker for the root of a [`CupertinoSearchTextField`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSearchTextFieldRoot;

/// One search-field icon (prefix magnifier or suffix clear icon) whose
/// size follows the text scale (C60).
///
/// The visual sync rewrites the icon's font size to
/// `theme.scaled_font_size(item_size_dp)` and hides the prefix icon while
/// the field is focused and the scaled size reaches
/// [`super::SEARCH_FIELD_MAX_PREFIX_ICON_SIZE_DP`] (Flutter
/// `search_field.dart:536-538`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSearchTextFieldIcon {
    /// Owning search field root.
    pub owner: Entity,
    /// Unscaled item size in logical pixels (Flutter `itemSize`).
    pub item_size_dp: f32,
    /// `true` for the prefix (search) icon, `false` for the suffix icon.
    pub prefix: bool,
}

/// What tapping the search suffix icon does, mirroring Flutter's
/// `onSuffixTap` (`search_field.dart:259-273`).
///
/// Components never store closures, so the custom behaviour is the
/// [`Self::Custom`] variant: hosts observe
/// [`crate::components::text_inputs::CupertinoSearchSuffixTapped`] on the
/// search-field root and clear (or not) themselves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoSearchSuffixTapBehavior {
    /// Clear the text (the default `onSuffixTap ?? _defaultOnSuffixTap`).
    #[default]
    ClearText,
    /// Emit `CupertinoSearchSuffixTapped` and leave the text untouched.
    Custom,
}

/// Builder for an iOS-style search field.
///
/// The field sizes to its content (no fixed height) with a 9 dp radius
/// and the translucent `tertiarySystemFill` background, a leading
/// magnifier, and a trailing clear icon. Every edit is announced as
/// [`crate::components::text_inputs::CupertinoTextChanged`] on the root,
/// which is the live-filter callback; [`Self::filter`] is the matching
/// pure helper.
#[derive(Debug, Clone)]
pub struct CupertinoSearchTextField {
    pub(super) state: CupertinoTextFieldState,
    accessibility_label: Option<String>,
    prefix_icon: CupertinoIcon,
    suffix_icon: CupertinoIcon,
    item_color: CupertinoDynamicColor,
    item_size_dp: f32,
    background_color: CupertinoDynamicColor,
    border_radius_dp: f32,
    scroll_entity: Option<Entity>,
    autofill_hints: Vec<AutofillHint>,
}

impl Default for CupertinoSearchTextField {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoSearchTextField {
    /// Creates an empty search field with the `"Search"` placeholder and a
    /// clear button that appears while editing.
    #[must_use]
    pub fn new() -> Self {
        let mut state = CupertinoTextFieldState::new();
        state.placeholder.push_str("Search");
        state.clear_button_mode = CupertinoOverlayVisibilityMode::WhileEditing;
        // Flutter's search field hardcodes
        // `TextInputAction.search` (`search_field.dart:588`).
        state.text_input_action = CupertinoTextInputAction::Search;
        Self {
            state,
            accessibility_label: None,
            prefix_icon: CupertinoIcon::Search,
            suffix_icon: CupertinoIcon::XmarkCircleFill,
            item_color: CupertinoColors::SECONDARY_LABEL,
            item_size_dp: SEARCH_FIELD_ICON_SIZE_DP,
            background_color: CupertinoColors::TERTIARY_SYSTEM_FILL,
            border_radius_dp: SEARCH_FIELD_BORDER_RADIUS_DP,
            scroll_entity: None,
            autofill_hints: Vec::new(),
        }
    }

    /// Overrides the placeholder.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
    }

    /// Sets the accessibility label announced by assistive technology.
    ///
    /// Defaults to the placeholder (`"Search"` unless overridden); an
    /// explicit label is kept in sync from a
    /// `CupertinoTextFieldAccessibilityLabel` marker on the root.
    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<String>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Prefills the query.
    #[must_use]
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.state.set_value(query);
        self
    }

    /// Disables the field: no focus, no edits, no events.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.state.disabled = disabled;
        self
    }

    /// Sets whether the host IME may autocorrect (default `true`).
    #[must_use]
    pub const fn autocorrect(mut self, autocorrect: bool) -> Self {
        self.state.autocorrect = autocorrect;
        self
    }

    /// Sets the autofill hints inserted as [`AutofillHints`] on the root
    /// when spawned (Flutter `autofillHints`); the first hint matters most.
    #[must_use]
    pub fn autofill_hints(mut self, hints: impl IntoIterator<Item = AutofillHint>) -> Self {
        self.autofill_hints = hints.into_iter().collect();
        self
    }

    /// Sets whether dictation input is accepted (default `true`).
    #[must_use]
    pub const fn dictation(mut self, dictation: bool) -> Self {
        self.state.dictation = dictation;
        self
    }

    /// Sets the prefix (magnifier) icon (Flutter `prefixIcon`).
    #[must_use]
    pub const fn prefix_icon(mut self, icon: CupertinoIcon) -> Self {
        self.prefix_icon = icon;
        self
    }

    /// Sets the suffix (clear) icon (Flutter `suffixIcon`).
    #[must_use]
    pub const fn suffix_icon(mut self, icon: CupertinoIcon) -> Self {
        self.suffix_icon = icon;
        self
    }

    /// Sets the icon colour for both icons (Flutter `itemColor`).
    #[must_use]
    pub const fn item_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.item_color = color;
        self
    }

    /// Sets the unscaled icon size in logical pixels (Flutter
    /// `itemSize`, default `20`); the icons scale it by the theme text
    /// scale at spawn and in the visual sync.
    #[must_use]
    pub const fn item_size(mut self, size_dp: f32) -> Self {
        self.item_size_dp = size_dp.max(0.0);
        self
    }

    /// Overrides the field background (Flutter `backgroundColor`,
    /// `cupertino/search_field.dart:125`; WP-14/C50). The decoration
    /// colour paints in every state — focused and disabled included
    /// (the former invented focus tint is gone).
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = color;
        self
    }

    /// Overrides the corner radius in logical pixels (Flutter
    /// `borderRadius`, default 9; WP-14/C50).
    #[must_use]
    pub const fn border_radius(mut self, radius_dp: f32) -> Self {
        self.border_radius_dp = radius_dp.max(0.0);
        self
    }

    /// Binds the page scroll view driving the scroll fade
    /// (WP-14/C50 `scroll_entity` pattern): as its Y offset grows,
    /// the prefix/suffix icons and placeholder fade out and the top
    /// inset halves, mirroring Flutter's scroll-notification fade
    /// (`search_field.dart:466-501`).
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.scroll_entity = Some(entity);
        self
    }

    /// Unbinds any scroll entity (see [`Self::scroll_entity`]).
    #[must_use]
    pub const fn clear_scroll_entity(mut self) -> Self {
        self.scroll_entity = None;
        self
    }

    /// Returns the bound scroll entity, if any.
    #[must_use]
    pub const fn bound_scroll_entity(&self) -> Option<Entity> {
        self.scroll_entity
    }

    /// Stores the soft-keyboard hint (Flutter `keyboardType`).
    /// Host-IME no-op in this crate (WP-14/C52), as on the text field.
    #[must_use]
    pub const fn keyboard_type(mut self, keyboard_type: CupertinoKeyboardType) -> Self {
        self.state.keyboard_type = keyboard_type;
        self
    }

    /// Overrides the Enter action (Flutter defaults the search
    /// field to `TextInputAction.search`, `search_field.dart:588`;
    /// WP-14/C48).
    #[must_use]
    pub const fn text_input_action(mut self, action: CupertinoTextInputAction) -> Self {
        self.state.text_input_action = action;
        self
    }

    /// Appends one formatter to the chain (WP-14/C52; the search
    /// field forwards through the shared state pipeline).
    #[must_use]
    pub fn input_formatter(mut self, formatter: TextInputFormatter) -> Self {
        self.state.formatters.push(formatter);
        self
    }

    /// Replaces the formatter chain (WP-14/C52).
    #[must_use]
    pub fn input_formatters(
        mut self,
        formatters: impl IntoIterator<Item = TextInputFormatter>,
    ) -> Self {
        self.state.formatters = formatters.into_iter().collect();
        self
    }

    /// Sets capitalization for inserted text (WP-14/F7).
    #[must_use]
    pub const fn text_capitalization(mut self, mode: CupertinoTextCapitalization) -> Self {
        self.state.text_capitalization = mode;
        self
    }

    /// Selects the whole query when the field gains focus (Flutter
    /// `selectAllOnFocus`; WP-14/F7).
    #[must_use]
    pub const fn select_all_on_focus(mut self, select: bool) -> Self {
        self.state.select_all_on_focus = select;
        self
    }

    /// Dictates when the suffix (clear) icon appears (Flutter
    /// `suffixMode`); mapped onto the shared clear-button mode.
    #[must_use]
    pub const fn suffix_mode(mut self, mode: CupertinoOverlayVisibilityMode) -> Self {
        self.state.clear_button_mode = mode;
        self
    }

    /// Sets what tapping the suffix icon does (Flutter `onSuffixTap`):
    /// clear the text by default, or emit
    /// [`crate::components::text_inputs::CupertinoSearchSuffixTapped`]
    /// for the host to handle.
    #[must_use]
    pub const fn on_suffix_tap(mut self, behavior: CupertinoSearchSuffixTapBehavior) -> Self {
        self.state.suffix_tap_clears_text =
            matches!(behavior, CupertinoSearchSuffixTapBehavior::ClearText);
        self
    }

    /// Requests input focus when the field spawns (Flutter `autofocus`).
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.state.autofocus = autofocus;
        self
    }

    /// Sets caret visibility (Flutter `showCursor`).
    #[must_use]
    pub const fn show_cursor(mut self, show_cursor: Option<bool>) -> Self {
        self.state.show_cursor = show_cursor;
        self
    }

    /// Sets the caret colour (Flutter `cursorColor`).
    #[must_use]
    pub const fn cursor_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.state.cursor_color = Some(color);
        self
    }

    /// Sets the caret corner radius in logical pixels (Flutter
    /// `cursorRadius`).
    #[must_use]
    pub const fn cursor_radius(mut self, radius_dp: f32) -> Self {
        self.state.cursor_radius_dp = radius_dp.max(0.0);
        self
    }

    /// Sets the caret height in logical pixels (Flutter `cursorHeight`).
    #[must_use]
    pub fn cursor_height(mut self, height_dp: Option<f32>) -> Self {
        self.state.cursor_height_dp = height_dp.map(|height| height.max(0.0));
        self
    }

    /// Sets the caret width in logical pixels (Flutter `cursorWidth`).
    #[must_use]
    pub const fn cursor_width(mut self, width_dp: f32) -> Self {
        self.state.cursor_width_dp = width_dp.max(0.0);
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> &CupertinoTextFieldState {
        &self.state
    }

    /// Case-insensitive live filter over candidate strings.
    ///
    /// An empty query keeps every candidate, mirroring the usual
    /// `onChanged` filter.
    #[must_use]
    pub fn filter<'a>(&self, candidates: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let needle = self.state.value.to_lowercase();
        candidates
            .into_iter()
            .filter(|candidate| candidate.to_lowercase().contains(&needle))
            .collect()
    }

    /// Spawns the search field under `parent` and returns the root entity.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the field subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // No fixed height (C60): the row sizes to its tallest child (the
        // 20 dp item or the body line, each plus 8 dp vertical padding).
        let font_size_dp = theme.scaled_style_size(&theme.text_theme.text);
        // The search field delegates to `CupertinoTextField`
        // (`cupertino/search_field.dart:565-578`), so value and
        // placeholder tracking are the `textTheme.text` style's
        // (-0.41, `cupertino/text_field.dart:1493-1505`) — carried
        // by the bound style the stack spawn reads from the theme.
        let justify = text_justify(
            self.state.text_align,
            self.state.resolved_text_direction(theme.direction).is_rtl(),
        );
        let scaled_item_size = theme.scaled_font_size(self.item_size_dp);
        // Full height for the scroll fade (WP-14/C50): tallest of
        // the scaled icon or the body line, plus vertical padding.
        let full_height_dp = scaled_item_size
            .max(font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR)
            .mul_add(1.0, 2.0 * SEARCH_FIELD_PADDING_Y_DP)
            .max(1.0);
        let root_direction = self.state.resolved_text_direction(theme.direction);
        // The translucent tertiary fill, placeholder and item icons
        // blend over the scaffold / field surface in Flutter's sRGB
        // compositing; Bevy blends in linear space (the fill showed
        // 244 against Flutter's 239, the placeholder ink ~30% pale),
        // so the defaults are exact-solved against their backdrops
        // and explicit host colours keep their RGB alpha-matched.
        let scaffold = &theme.scaffold_background_color;
        let solved_background = if self.background_color == CupertinoColors::TERTIARY_SYSTEM_FILL {
            solved_exact_on_backdrop(&self.background_color, scaffold)
        } else {
            solved_alpha_on_backdrop(&self.background_color, scaffold)
        };
        let effective_background = solved_background.blend_over(*scaffold);
        let solved_item_color = if self.item_color == CupertinoColors::SECONDARY_LABEL {
            solved_exact_on_backdrop(&self.item_color, &effective_background)
        } else {
            solved_alpha_on_backdrop(&self.item_color, &effective_background)
        };
        let solved_placeholder_color =
            solved_exact_on_backdrop(&CupertinoColors::SECONDARY_LABEL, &effective_background);
        let root = commands
            .spawn((
                Node {
                    // RTL spawn: icon/text/clear order mirrors.
                    flex_direction: crate::components::shared::rtl_row_direction(root_direction),
                    align_items: AlignItems::Center,
                    width: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(self.border_radius_dp)),
                    ..Node::default()
                },
                CupertinoBgColor(solved_background),
                BackgroundColor(theme.resolved_color(&solved_background)),
                CupertinoSearchTextFieldRoot,
                // WP-7 follow-up: query arrow keys stay with the search
                // field while focus is inside it (foundation keyboard
                // scrolling skips exempt subtrees).
                KeyboardScrollExempt,
                self.state.clone(),
                text_field_semantics(
                    Role::SearchInput,
                    &self.state,
                    self.accessibility_label.as_deref(),
                ),
                ChildOf(parent),
            ))
            .id();
        if !self.autofill_hints.is_empty() {
            commands
                .entity(root)
                .insert(AutofillHints(self.autofill_hints.clone()));
        }
        if let Some(label) = self
            .accessibility_label
            .as_deref()
            .filter(|label| !label.is_empty())
        {
            commands
                .entity(root)
                .insert(CupertinoTextFieldAccessibilityLabel(label.to_owned()));
        }
        commands
            .entity(root)
            .observe(on_text_field_click)
            .observe(on_text_field_activate)
            .observe(on_text_field_pointer_press)
            .observe(on_text_field_secondary_press)
            .observe(on_text_field_pointer_drag)
            // WP-21-3/CUP-17: see the text-field spawn.
            .observe(on_text_field_magnifier_drag_end)
            .observe(on_text_field_magnifier_cancel);
        // The click observers resolve through the surface link; the search
        // field itself is the surface.
        commands.entity(root).insert(CupertinoTextFieldSurface {
            owner: root,
            borderless: true,
        });
        if self.state.autofocus {
            commands
                .entity(root)
                .insert(CupertinoTextFieldAutofocusRequest);
        }
        // WP-14/C54: a disabled field is not a tab stop; the visual
        // sync keeps TabIndex in step with runtime `disabled` writes.
        if !self.state.disabled {
            commands.entity(root).insert(TabIndex(0));
        }
        commands
            .entity(root)
            .insert(CupertinoTextFieldUndoController { owner: root });
        // WP-14/C50 scroll-fade coupling (see `search_scroll`).
        commands.entity(root).insert(CupertinoSearchScrollLink {
            scroll: self.scroll_entity,
            fade_extent: 0.0,
            full_height_dp,
            value_top_inset_dp: SEARCH_FIELD_PADDING_Y_DP,
        });

        let icon = spawn_icon_text(
            commands,
            root,
            self.prefix_icon,
            scaled_item_size,
            solved_item_color,
            theme,
        );
        commands.entity(icon).insert((
            CupertinoSearchTextFieldIcon {
                owner: root,
                item_size_dp: self.item_size_dp,
                prefix: true,
            },
            Pickable::IGNORE,
            Node {
                width: Val::Px(scaled_item_size),
                margin: crate::components::shared::mirror_ui_rect(
                    UiRect::left(Val::Px(SEARCH_FIELD_PREFIX_INSET_DP)),
                    root_direction,
                ),
                ..Node::default()
            },
            TextLayout::justify(Justify::Center),
        ));

        // The editable slot is the shared stack (WP-5, C04/C05):
        // placeholder underlay, in-flow value inside its internal
        // horizontal scroll viewport (search fields are single-line),
        // absolute caret; see `super::text_field_stack`. The clear
        // button stays aligned to the trailing edge of the root row.
        let scroll_view = spawn_text_field_stack(
            commands,
            TextFieldStackSpawn {
                surface: root,
                owner: root,
                theme,
                state: &self.state,
                font_size_dp,
                justify,
                padding: UiRect::axes(
                    Val::Px(SEARCH_FIELD_PADDING_X_DP),
                    Val::Px(SEARCH_FIELD_PADDING_Y_DP),
                ),
                placeholder_color: solved_placeholder_color,
            },
        );
        commands
            .entity(root)
            .insert(CupertinoTextFieldScrollBinding {
                owner: root,
                scroll_view,
            });

        let (_button, suffix_icon_entity) = spawn_clear_button(
            commands,
            root,
            root,
            scaled_item_size,
            crate::components::shared::mirror_ui_rect(
                UiRect::right(Val::Px(SEARCH_FIELD_SUFFIX_INSET_DP)),
                root_direction,
            ),
            theme,
            self.suffix_icon,
            solved_item_color,
            CLEAR_BUTTON_ACCESSIBILITY_LABEL,
            true,
        );
        commands
            .entity(suffix_icon_entity)
            .insert(CupertinoSearchTextFieldIcon {
                owner: root,
                item_size_dp: self.item_size_dp,
                prefix: false,
            });
        root
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::super::CupertinoTextFieldCaret;
    use super::*;
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;

    #[test]
    fn search_field_spawns_a_caret_owned_by_its_root() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoSearchTextField::new()
                .query("do")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let caret = {
            let mut query = app
                .world_mut()
                .query::<(Entity, &CupertinoTextFieldCaret)>();
            query
                .iter(app.world())
                .next()
                .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
        };
        assert_ne!(
            caret,
            Entity::PLACEHOLDER,
            "search field must spawn a caret like the text field"
        );
        assert_eq!(
            app.world()
                .get::<CupertinoTextFieldCaret>(caret)
                .unwrap()
                .owner,
            root
        );
    }
}
