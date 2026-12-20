# Md3NavigationBar

`Md3NavigationBar` is the compact bottom navigation surface for Material Design 3. Create destinations as `Md3NavigationDestination::new(id, label, icon)` values (3 to 5 are supported), optionally chaining `.selected_icon(...)`, `.with_badge("3")`, `.tooltip(...)`, `.disabled(true)`, or `.custom(entity)`. Pass them to `Md3NavigationBar::new(vec![...])`, then configure `.selected_index(...)`, `.labels(bool)`, `.label_behavior(Md3NavigationLabelBehavior::{AlwaysShow, AlwaysHide, OnlyShowSelected})`, `.background(token)`, `.indicator(token)`, `.height_dp(dp)`, `.label_style(TypeScaleToken)`, `.theme_data(...)`, safe-area options, or `.action(bundle)` before `.spawn(parent, theme)`.

The default bar is 80 dp tall with a `surfaceContainer` background, `secondaryContainer` active pill, `labelMedium` labels, and an `AlwaysShow` label rule. Badges format counts through `format_badge_text` (zero hides, above 99 becomes `99+`, text truncates to four characters). Activating an enabled destination selects it in `Md3NavigationState`, mirrors `Md3Selected` and accessibility selection on siblings, and triggers `Md3SelectionChanged` on the bar. Disabled destinations dim to 38 % and ignore activation.

The bar exposes a labelled `TabList` semantic role and keeps the label slot reserved in every label behavior so height never jumps. Bottom safe-area handling grows the bar above its base height and adds padding. Known limitations: destination counts outside 3–5 assert in debug builds (release clamps selection), custom destination widgets own their layout and must ignore picking at their root, and the bar rests shadow-free unless themed elevation opts in.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationbar" title="Md3NavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationbar)

## Try it

Compare the 3-destination bar, the 5-destination bar with badges and a disabled Reports destination, the labels-hidden bar, and the only-selected-label bar; select destinations to move the active pill and read the bar caption plus selected index in the status pill, and confirm Reports stays dimmed and inert.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination,
};
use bevy_ui_material::{Md3IconId, Md3Theme};

fn spawn_nav_bar(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3NavigationBar::new(vec![
        Md3NavigationDestination::new(0, "Documents", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday).with_badge("3"),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ])
    .selected_index(0)
    .spawn(parent, theme);
}
```
