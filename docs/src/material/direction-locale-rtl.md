# Direction, Locale & RTL

`LayoutDirection` has two values, `Ltr` and `Rtl`. `Md3Theme::direction` stores the active writing direction and is updated with `set_direction` or `with_direction`; `direction_sign()` returns `1.0` for LTR and `-1.0` for RTL, while `mirror_factor()` and `mirror_x` on the enum give host backends the same sign without branching. Locale is separate: `Md3Theme::locale` holds a BCP 47 `Locale` from `bevy_ui_foundation::date`, constructed with `Locale::parse`, defaulting to `"en"`, and used for date formatting and first-day-of-week rules. `Locale::direction()` offers a heuristic derivation from explicit RTL scripts or default RTL languages, but it is deliberately not wired into theme direction; the host decides whether a locale flips the layout, mirroring Flutter's explicit `Directionality`.

Direction-aware helpers live in `bevy_ui_material::core::a11y`: `resolve_horizontal_direction` reads the theme, `mirror_edge_insets` swaps left and right padding while keeping top and bottom physical, `mirror_alignment` swaps `Md3Align::Start` and `End`, and `resolve_logical_edge` maps `Md3LogicalEdge::Start` or `End` onto a physical left or right edge. `ShapeSpec::resolve` mirrors asymmetric corner radii, `Md3EdgeInsets::resolve` swaps left and right, and badge and side-sheet placement resolvers follow the same direction. Physical safe-area insets stay physical; only logical content insets mirror.

The demo toggles LTR and RTL, cycles five locales (`en-US`, `ar-EG`, `he-IL`, `de-DE`, `ja-JP`), offers `Sync direction from locale` and `Reset LTR + en-US`, and shows a Start/Middle/End row and asymmetric corner box alongside a readout of direction sign, logical edges, mirrored alignment and insets, and locale-formatted date with week start. The locale direction heuristic is intentionally small and does not perform full CLDR likely-subtag maximisation, so exotic combinations default to LTR; hosts needing exact CLDR data should resolve direction themselves.

## Interactive demo

<iframe src="../../demo/material/?sample=material-direction-locale-rtl" title="Direction, Locale & RTL interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-direction-locale-rtl)

## Try it

Toggle LTR and RTL and watch the Start/Middle/End row reverse order and the asymmetric corners, logical edges, alignment, and mirrored inset readout update. Cycle the locale to compare the derived direction heuristic with the theme direction plus the formatted date and week start, then use `Sync direction from locale` and `Reset LTR + en-US` to see both controls.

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
