# UiSelectableText + SelectionHandle

`UiSelectableText` is the read-only selectable text widget, combining a real `UiText` entity tree with a `SelectableTextState` that holds a grapheme `TextEditCore`. Build it with `UiSelectableText::new("...")` and delegate styling through `.size(f32)`, `.color(Color)`, `.align(UiTextAlign)`, `.soft_wrap(bool)`, or `.ui_text(UiText)`. Options mirror Flutter's selectable text: `.show_cursor(bool)` defaults to `false`, `.cursor_width(px)` defaults to `2.0`, `.selection_color(Color)` customizes highlight, `.interactive_selection(bool)` defaults to `true`, `.selection_handles(bool)` defaults to `true`, and `.selection_toolbar(bool)` defaults to `false`. Pointer press and drag observers select text using glyph-accurate hit testing, and the paint sync splits the text into before, selected, and after sections.

`SelectableTextState` is public and live: it exposes methods such as `text()`, `set_text(...)`, `selected_text()`, `selection_range()`, `cursor()`, `select_all()`, `clear_selection()`, `set_selection(anchor, cursor)`, and access to the underlying grapheme core. With handles enabled, the builder spawns start and end `SelectionHandle` knobs, each a 14 logical-pixel node carrying `SelectionHandle { owner, side }` with `SelectionHandleSide::Start` or `End`. Handle positions come from `selection_handle_position` using layout metrics with a shaped-glyph fallback and remain hidden when no geometry is available. With the toolbar enabled, a portal-anchored pill opens above the selection containing policy-filtered Copy and Select all actions; it is not an editable field, so Cut and Paste do not exist. Copy writes through Bevy's `Clipboard` resource when available; otherwise it emits `SelectableTextCopyRequested` on the owner for the host to service.

The single-text scope carries several deliberate limits: multi-text `SelectionArea` containers are not implemented, authored `UiText` spans are dropped and `UiTextLimits` is suppressed because selection paint and limits rewriting would fight over the same text string, and there is no magnifier. Programmatic selection still works when pointer selection is disabled. Use plain `UiText` for rich multi-section content.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiselectabletext-selectionhandle" title="UiSelectableText + SelectionHandle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiselectabletext-selectionhandle)

## Try it

Drag across the Variant A paragraph to select text and watch the highlight and start/end handles track the glyphs. Variant A starts with the first phrase selected (`0..16`, “Drag across this”), so the handles and toolbar are visible immediately. Click Select all, Select phrase (the first 16 graphemes), or Clear, and read the status line for the selection range, selected count, and handles/toolbar flags. Variant B shows the non-interactive configuration with pointer selection, cursor, handles, and toolbar disabled.

## Minimal example

```rust
UiSelectableText::new("Drag to select this read-only sentence.")
    .size(16.0)
    .color(Color::WHITE)
    .show_cursor(false)
    .cursor_width(2.0)
    .selection_handles(true)
    .selection_toolbar(true)
    .interactive_selection(true)
    .spawn_into(commands, Some(parent));
```
