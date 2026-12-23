# TextEditCore & Formatters

`TextEditCore` is the grapheme-index text-editing state shared by the foundation and design-system text fields. Use it to own text, caret, selection, and undo history. Pair it with formatters to filter input.

## Usage

`TextEditCore` stores a string, a caret, an optional selection anchor, caret affinity, an optional IME `ComposingRange`, validity, and capped undo/redo history.

Start with `TextEditCore::new()`, `with_value(String)`, `from_parts(value, cursor, anchor)`, or `invalid()` for Flutter's empty editing value. `from_parts` clamps positions.

Editing operations include:

- Insert and delete: `insert_str(text, max_graphemes)`, `insert_char`, `backspace`, `delete_forward`, `delete_selection`, `cut_selection`, and `paste_text`.
- History and value: `undo`, `redo`, and `set_value`.
- Selection and movement: `move_left`, `move_right`, `move_home`, `move_end`, word and line moves, `select_word_at`, and `set_selection`.

All indices count extended grapheme clusters. So combining sequences, flags, and ZWJ emoji move and delete as single units.

## Options

`MaxLengthEnforcement` and the `*_with_enforcement` variants control length limiting. The `*_at(now_ms)` variants split undo bursts across the `500 ms` coalescing window.

Formatters operate on a whole-value snapshot in grapheme coordinates. `FormattedTextValue` holds `text`, `cursor`, `anchor`, and `composing`.

`TextInputFormatter` offers built-in variants `DigitsOnly`, `SingleLine`, and `LengthLimiting { max_length, enforcement }`. It also offers `Custom(TextInputFormatterFn)`. That is a plain `fn` pointer, not a closure.

Apply chains from the `text_edit::filter` module with `apply_text_formatters_to_value(&formatters, &old, new)` and `apply_text_formatters_to_insert(&formatters, &old, inserted)`. `apply_text_capitalization(text, TextCapitalization::Words | Sentences | Characters | None, before)` applies insert-time capitalization.

## Behaviour

In the demo, the digit-only formatter chain and `6`-grapheme limit are active from the start with initial value `"12"`. Type digits, move with Left/Right, and use Backspace/Delete. Try the `Undo`, `Redo`, and `Clear` buttons. Watch the value, caret, `can_undo`, and `can_redo` status readout.

## Accessibility

Keep validation messages and input purposes visible and accessible. Formatters silently rejecting input should be paired with helper text so users understand the constraint.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-texteditcore-formatters" title="TextEditCore & Formatters interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-texteditcore-formatters)

## Try it

1. Type digits into the focused field. Watch the value, caret position, and `can_undo`/`can_redo` readout update.
2. Try non-digit input or input beyond the `6`-grapheme limit. The `DigitsOnly` + `LengthLimiting` chain rejects it with a status message.
3. Use Arrow Left/Right, Backspace, and Delete.
4. Try the `Undo`, `Redo`, and `Clear` buttons.

## Minimal example

```rust
use bevy_ui_foundation::text_edit::filter::apply_text_formatters_to_insert;
use bevy_ui_foundation::{
    FormattedTextValue, MaxLengthEnforcement, TextEditCore, TextInputFormatter,
};

fn apply_digits_only(core: &mut TextEditCore, typed: &str) {
    let formatters = [
        TextInputFormatter::DigitsOnly,
        TextInputFormatter::LengthLimiting {
            max_length: 6,
            enforcement: MaxLengthEnforcement::Enforced,
        },
    ];
    let old = FormattedTextValue::new(
        core.value().to_owned(),
        core.cursor(),
        core.anchor(),
        core.is_composing(),
    );
    let next = apply_text_formatters_to_insert(&formatters, &old, typed);
    core.set_value(next.text);
    core.set_selection(next.anchor.unwrap_or(next.cursor), next.cursor);
}
```
