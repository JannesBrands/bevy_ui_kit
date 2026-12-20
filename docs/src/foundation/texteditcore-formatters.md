# TextEditCore & Formatters

`TextEditCore` is the grapheme-index text-editing state shared by the foundation and design-system text fields. It stores a string, a caret, an optional selection anchor, caret affinity, an optional IME `ComposingRange`, validity, and capped undo/redo history. Start with `TextEditCore::new()`, `with_value(String)`, `from_parts(value, cursor, anchor)` (which clamps positions), or `invalid()` for Flutter's empty editing value. Editing operations include `insert_str(text, max_graphemes)`, `insert_char`, `backspace`, `delete_forward`, `delete_selection`, `cut_selection`, `paste_text`, `undo`/`redo`, `set_value`, and selection or movement helpers (`move_left`, `move_right`, `move_home`, `move_end`, word and line moves, `select_word_at`, `set_selection`). All indices count extended grapheme clusters, so combining sequences, flags, and ZWJ emoji move and delete as single units. `MaxLengthEnforcement` and the `*_with_enforcement` variants control length limiting, and `*_at(now_ms)` variants split undo bursts across the 500 ms coalescing window.

Formatters operate on a whole-value snapshot in grapheme coordinates. `FormattedTextValue` holds `text`, `cursor`, `anchor`, and `composing`; `TextInputFormatter` offers built-in `DigitsOnly`, `SingleLine`, and `LengthLimiting { max_length, enforcement }` variants plus `Custom(TextInputFormatterFn)` (a plain `fn` pointer, not a closure). Apply chains with `apply_text_formatters_to_value(&formatters, &old, new)` and `apply_text_formatters_to_insert(&formatters, &old, inserted)` from the `text_edit::filter` module; `apply_text_capitalization(text, TextCapitalization::Words | Sentences | Characters | None, before)` applies insert-time capitalization. In the demo, the digit-only formatter chain and 6-grapheme limit are active from the start with initial value "12"; type digits, move with Left/Right, use Backspace/Delete, and try the Undo, Redo, and Clear buttons while watching the value, caret, can_undo, and can_redo status readout. Keep validation messages and input purposes visible and accessible; formatters silently rejecting input should be paired with helper text so users understand the constraint.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-texteditcore-formatters" title="TextEditCore & Formatters interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-texteditcore-formatters)

## Try it

Type digits into the focused field and watch the value, caret position, and `can_undo`/`can_redo` readout update; non-digit input or input beyond the 6-grapheme limit is rejected by the `DigitsOnly` + `LengthLimiting` chain with a status message. Use Arrow Left/Right, Backspace, and Delete, then try the Undo, Redo, and Clear buttons.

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
