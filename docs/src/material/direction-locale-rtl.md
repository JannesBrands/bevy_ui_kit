# Direction, Locale & RTL

`LayoutDirection` has two values, `Ltr` and `Rtl`. Direction and locale are separate settings. Set direction for layout. Set locale for dates.

## Usage

`Md3Theme::direction` stores the active writing direction. Update it with `set_direction` or `with_direction`.

`Md3Theme::locale` holds a BCP 47 `Locale` from `bevy_ui_foundation::date`. Construct it with `Locale::parse`. It defaults to `"en"`. It drives date formatting and first-day-of-week rules.

## Options

| Method | Effect |
| --- | --- |
| `direction_sign()` | Returns `1.0` for LTR and `-1.0` for RTL |
| `mirror_factor()` / `mirror_x` | Same sign on the enum, without branching |
| `Locale::direction()` | Derives direction heuristically |
| `resolve_horizontal_direction` | Reads the theme |
| `mirror_edge_insets` | Swaps left/right padding; top/bottom stay physical |
| `mirror_alignment` | Swaps `Md3Align::Start` and `End` |
| `resolve_logical_edge` | Maps `Md3LogicalEdge::Start`/`End` to physical left/right |
| `ShapeSpec::resolve` | Mirrors asymmetric corner radii |
| `Md3EdgeInsets::resolve` | Swaps left and right |

Direction-aware helpers live in `bevy_ui_material::core::a11y`.

`Locale::direction()` uses explicit RTL scripts or default RTL languages. It is deliberately not wired into theme direction. The host decides whether a locale flips the layout. This mirrors Flutter's explicit `Directionality`.

## Behaviour

Badge and side-sheet placement resolvers follow the same direction. Physical safe-area insets stay physical. Only logical content insets mirror.

### Demo

The demo toggles LTR and RTL. It cycles five locales: `en-US`, `ar-EG`, `he-IL`, `de-DE`, and `ja-JP`. It offers `Sync direction from locale` and `Reset LTR + en-US`.

It shows a Start/Middle/End row and asymmetric corner box. The readout shows direction sign, logical edges, mirrored alignment and insets, and locale-formatted date with week start.

## Limitations

The locale direction heuristic is intentionally small. It does not perform full CLDR likely-subtag maximisation. Exotic combinations default to LTR. Hosts needing exact CLDR data should resolve direction themselves.

## Interactive demo

<iframe src="../../demo/material/?sample=material-direction-locale-rtl" title="Direction, Locale & RTL interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-direction-locale-rtl)

## Try it

1. Toggle LTR and RTL. Watch the Start/Middle/End row reverse order. Watch the asymmetric corners, logical edges, alignment, and mirrored inset readout update.
2. Cycle the locale. Compare the derived direction heuristic with the theme direction.
3. Check the formatted date and week start.
4. Use `Sync direction from locale` and `Reset LTR + en-US` to see both controls.

## Minimal example

```rust
use bevy_ui_foundation::date::Locale;
use bevy_ui_material::core::a11y::{
    mirror_alignment, resolve_logical_edge, Md3LogicalEdge, Md3PhysicalEdge,
};
use bevy_ui_material::core::layout::Md3Align;
use bevy_ui_material::{LayoutDirection, Md3Theme};

let theme = Md3Theme::default()
    .with_direction(LayoutDirection::Rtl)
    .with_locale(Locale::parse("ar-EG").unwrap_or_default());
assert_eq!(theme.direction_sign(), -1.0);
assert_eq!(
    mirror_alignment(Md3Align::Start, theme.direction),
    Md3Align::End
);
assert_eq!(
    resolve_logical_edge(Md3LogicalEdge::Start, theme.direction),
    Md3PhysicalEdge::Right
);
```
