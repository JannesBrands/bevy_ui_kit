# UiSelectableText + SelectionHandle

`UiSelectableText` shows read-only text that users can select. Use it for copyable paragraphs and labels.

It combines a real `UiText` entity tree with `SelectableTextState`.

`SelectableTextState` holds a grapheme `TextEditCore`.

## Usage

Build it with `UiSelectableText::new("...")`.

Delegate styling through `.size(f32)`, `.color(Color)`, `.align(UiTextAlign)`, `.soft_wrap(bool)`, or `.ui_text(UiText)`.

Pointer press and drag observers select text.

They use glyph-accurate hit testing.

The paint sync splits text into before, selected, and after sections.

`SelectableTextState` is public and live. It exposes:

- `text()`, `set_text(...)`, `selected_text()`
- `selection_range()`, `cursor()`
- `select_all()`, `clear_selection()`, `set_selection(anchor, cursor)`
- Access to the underlying grapheme core.

Programmatic selection still works when pointer selection is disabled.

## Options

Options mirror Flutter selectable text.

| Method | Effect |
| --- | --- |
| `.show_cursor(bool)` | Defaults to `false`. |
| `.cursor_width(px)` | Defaults to `2.0`. |
| `.selection_color(Color)` | Customizes the highlight. |
| `.interactive_selection(bool)` | Defaults to `true`. |
| `.selection_handles(bool)` | Defaults to `true`. |
| `.selection_toolbar(bool)` | Defaults to `false`. |

## Behaviour

With handles enabled, the builder spawns start and end `SelectionHandle` knobs.

Each knob is a `14` logical-pixel node.

Each carries `SelectionHandle { owner, side }`.

`side` is `SelectionHandleSide::Start` or `SelectionHandleSide::End`.

Handle positions come from `selection_handle_position`.

They use layout metrics with a shaped-glyph fallback.

Handles remain hidden when no geometry is available.

With the toolbar enabled, a portal-anchored pill opens above the selection.

It contains policy-filtered `Copy` and `Select all` actions.

It is not an editable field. `Cut` and `Paste` do not exist.

`Copy` writes through the Bevy `Clipboard` resource when available.

Otherwise it emits `SelectableTextCopyRequested` on the owner for the host to service.

## Limitations

The scope is single-text only.

Multi-text `SelectionArea` containers are not implemented.

Authored `UiText` spans are dropped.

`UiTextLimits` is suppressed.

Selection paint and limits rewriting would fight over the same text string.

There is no magnifier.

Use plain `UiText` for rich multi-section content.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiselectabletext-selectionhandle" title="UiSelectableText + SelectionHandle interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiselectabletext-selectionhandle)

## Try it

- Drag across the Variant A paragraph to select text.
- Watch the highlight and start/end handles track the glyphs.
- Click `Select all`, `Select phrase` (the first `16` graphemes), or `Clear`.

Read the status line for the selection range, selected count, and handles/toolbar flags.

Variant A starts with the first phrase selected (`0..16`, “Drag across this”).

So the handles and toolbar are visible immediately.

Variant B shows the non-interactive configuration.

Pointer selection, cursor, handles, and toolbar are disabled there.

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
