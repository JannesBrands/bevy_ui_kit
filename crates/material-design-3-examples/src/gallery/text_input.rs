//! Gallery section: text inputs. Owned by one worker; add variants freely.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input_focus::AutoFocus;

use bevy_ui_material::components::text_inputs::{
    Md3SearchItem, Md3SearchStyle, Md3TextSelectionAction, Md3TextSelectionToolbar,
};

use super::shared::spawn_caption_child;
use super::*;

/// Whether the clear-action demo of `section` should own the initial focus.
///
/// The clear affordance is only visible while its owner is focused.
/// Flutter's `EditableText` scrolls a field into view when it gains focus, so
/// the unfiltered gallery and the long variant sections never autofocus (that
/// would move the captured window).
///
/// A section-filtered capture focuses the one short demo inside its section;
/// exactly one demo holds focus at a time, matching the single `InputFocus`
/// resource.
fn autofocus_clear_action(section: &str) -> bool {
    section_filter().as_deref() == Some(section)
}

/// Spawns the Text Inputs category: filled and outlined fields, character
/// counters, search bars, and search views.
pub(super) fn spawn_text_input_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    // Keep the MD3 category heading as the first card; its content is the
    // filled variant, the outlined variant follows in its own section.
    spawn_text_field_section(
        commands,
        grid,
        theme,
        Md3TextFieldVariant::Filled,
        "Text Inputs",
    );
    spawn_text_field_section(
        commands,
        grid,
        theme,
        Md3TextFieldVariant::Outlined,
        "Text Fields – Outlined",
    );
    spawn_counter_section(commands, grid, theme);
    spawn_search_bar_section(commands, grid, theme);
    spawn_search_view_section(commands, grid, theme);
}

/// Filled or outlined text fields: label, placeholder, supporting text,
/// prefix/suffix, error, disabled, read-only, and the focus-gated clear action.
fn spawn_text_field_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    variant: Md3TextFieldVariant,
    title: &str,
) {
    let section = spawn_section(commands, grid, title, theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Label and placeholder", 11.0);
        Md3TextField::new("Name")
            .variant(variant)
            .placeholder("Ada Lovelace")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Supporting text", 11.0);
        Md3TextField::new("Email")
            .variant(variant)
            .value("ada@example.com")
            .supporting_text("We will never share it")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Prefix and suffix", 11.0);
        Md3TextField::new("Price")
            .variant(variant)
            .value("12.00")
            .prefix("$")
            .suffix("USD")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Error", 11.0);
        Md3TextField::new("Email")
            .variant(variant)
            .value("ada@")
            .error_text("Enter a valid email")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Disabled", 11.0);
        Md3TextField::new("Email")
            .variant(variant)
            .value("ada@example.com")
            .disabled(true)
            .spawn(parent, theme);

        spawn_extra_text_field_variants(parent, theme, variant);
    });
}

/// Wave-7 additions: the read-only, multiline, clear-action, and selection
/// toolbar states live in the same two variant sections, appended after the
/// original five so their captions and metrics stay untouched.
fn spawn_extra_text_field_variants(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    variant: Md3TextFieldVariant,
) {
    // Read-only keeps focus, selection, and copy alive while rejecting edits
    // (`Md3TextFieldState::read_only`, Flutter `TextField.readOnly`).
    spawn_caption_child(parent, theme, "Read-only", 11.0);
    Md3TextField::new("Email")
        .variant(variant)
        .value("ada@example.com")
        .supporting_text("Read-only · copy and select still work")
        .read_only(true)
        .spawn(parent, theme);

    // The crate shell is deliberately single-line (`insert_char` drops `\n`
    // and the native mirror sets `allow_newlines = false`). Flutter mirrors
    // that limitation instead of advertising a variant the crate cannot draw.
    spawn_caption_child(parent, theme, "Multiline – single-line shell", 11.0);

    // `clear_button(true)` spawns a real `Md3TextFieldClearButton`; the button
    // is only visible while the field is focused, enabled, writable, and
    // non-empty, exactly like a Material `suffixIcon` clear affordance. The
    // unfocused preview keeps the long section's captured window in place; the
    // counter section below carries the focused capture.
    spawn_caption_child(parent, theme, "Trailing clear action", 11.0);
    Md3TextField::new("Search term")
        .variant(variant)
        .value("haystack")
        .supporting_text("Clear keeps the focus")
        .clear_button(true)
        .spawn(parent, theme);

    if variant.is_filled() {
        // Real `Md3TextSelectionToolbar` surface: 44 dp pill, 22 dp radius,
        // `surface`, elevation 1, one real button per Material action.
        spawn_caption_child(parent, theme, "Selection toolbar", 11.0);
        let toolbar = Md3TextSelectionToolbar::new()
            .actions(Md3TextSelectionAction::ALL)
            .spawn(parent, theme);
        parent
            .commands()
            .entity(toolbar)
            .insert(ParityKey("selection-toolbar"));
    }
}

/// Character counter below the field, normal / at limit / focused clear /
/// with error.
fn spawn_counter_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Text Fields – Character Counter", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Counter", 11.0);
        Md3TextField::new("Display name")
            .value("Ada")
            .max_chars(20)
            .supporting_text("Visible on your profile")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "At limit", 11.0);
        Md3TextField::new("Code")
            .value("ABC-123")
            .max_chars(7)
            .spawn(parent, theme);

        // Focused clear action on a counter: a section-filtered capture keeps
        // the field inside its window, so `AutoFocus` reveals the trailing
        // `Md3TextFieldClearButton` without moving the captured scroll offset.
        spawn_caption_child(parent, theme, "Clear action with counter", 11.0);
        let clear = Md3TextField::new("Code")
            .value("ABC-123")
            .max_chars(7)
            .supporting_text("Clear keeps the focus")
            .clear_button(true)
            .spawn(parent, theme);
        if autofocus_clear_action("Text Fields – Character Counter") {
            parent.commands().entity(clear).insert(AutoFocus);
        }

        spawn_caption_child(parent, theme, "Outlined counter", 11.0);
        Md3TextField::new("Display name")
            .variant(Md3TextFieldVariant::Outlined)
            .value("Ada")
            .max_chars(20)
            .supporting_text("Visible on your profile")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Error with counter", 11.0);
        Md3TextField::new("Code")
            .value("ABC-123")
            .max_chars(7)
            .error_text("This code has expired")
            .spawn(parent, theme);
    });
}

/// Contained / divided search bars, with query, and disabled.
fn spawn_search_bar_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Search – Search Bar", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Contained", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "With query", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .query("card")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Divided", 11.0);
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .placeholder("Search components")
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Disabled", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .disabled(true)
            .spawn(parent, theme);

        // `clear_button(true)` spawns a real `Md3SearchClearButton`. Like the
        // field action it appears on focus; the Search View demo below carries
        // the focused capture because focusing a search expands its panel.
        spawn_caption_child(parent, theme, "Trailing clear action", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .query("card")
            .clear_button(true)
            .spawn(parent, theme);
    });
}

/// Expanded search view with grouped and filtered suggestions.
fn spawn_search_view_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Search – Search View", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Grouped suggestions", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Card").with_group("Components"),
                Md3SearchItem::new("Button").with_group("Components"),
                Md3SearchItem::new("Chip").with_group("Components"),
                Md3SearchItem::new("Primary").with_group("Tokens"),
                Md3SearchItem::new("Surface").with_group("Tokens"),
            ])
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Filtered suggestions", 11.0);
        let filtered = Md3Search::new()
            .placeholder("Search components")
            .query("car")
            .expanded(true)
            .clear_button(true)
            .suggestions([
                Md3SearchItem::new("Card").with_group("Components"),
                Md3SearchItem::new("Carousel").with_group("Components"),
                Md3SearchItem::new("Chip").with_group("Components"),
            ])
            .spawn(parent, theme);
        if autofocus_clear_action("Search – Search View") {
            // A focused search keeps its expanded panel open, so the clear
            // action and the filtered suggestions share one deterministic
            // state in the static capture.
            parent.commands().entity(filtered).insert(AutoFocus);
        }

        spawn_caption_child(parent, theme, "Divided suggestions", 11.0);
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .placeholder("Search components")
            .query("but")
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Button").with_group("Components"),
                Md3SearchItem::new("Button group").with_group("Components"),
            ])
            .spawn(parent, theme);

        // Suggestion rows are real `Md3SearchSuggestionButton`s: a click (or
        // keyboard `Activate`) commits the row's value into the query.
        spawn_caption_child(parent, theme, "Clickable suggestions · 600 ms reveal", 11.0);
        Md3Search::new()
            .placeholder("Search components")
            .expanded(true)
            .suggestions([
                Md3SearchItem::new("Name").with_group("Fields"),
                Md3SearchItem::new("Phone")
                    .with_group("Fields")
                    .with_value("Phone"),
            ])
            .spawn(parent, theme);
    });
}
