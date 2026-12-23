# ThemeScope

`ThemeScope` is the Bevy counterpart of Flutter nested `Theme`. Use it to theme one subtree differently from the global `Md3Theme` resource.

## Usage

Add a `ThemeScope` that wraps an `Md3Theme` to an entity. Every entity at or below that entity in the `ChildOf` hierarchy resolves the scoped theme.

Builder spawn methods still receive an explicit `&Md3Theme`. World hosts should call a builder `spawn_scoped` variant instead. Or pass the result of `theme_for_spawn_parent`.

## Options

| Helper | Effect |
|---|---|
| `nearest_theme_scope` | Expose the nearest-scope lookup to host code |
| `theme_for_entity` | Expose the scoped theme lookup to host code |
| `theme_for_spawn_parent` | Expose the spawn-parent lookup to host code |
| `spawn_scoped` | Builder variant for World hosts |

## Behaviour

### Precedence

Resolution for a themed entity follows this order:

1. The nearest `ThemeScope` on the ancestor chain.
2. A published transitional theme or scheme from a running `Md3ThemeTransition`.
3. The global `Md3Theme` resource.

Nesting scopes works like nested `Theme` widgets. The nearest scope wins. Entities outside every scope keep resolving the global resource unchanged.

### Updates

Inserting, mutating, or removing a `ThemeScope` re-resolves affected descendants in the same frame. Reparenting into or out of a scoped subtree does the same.

This happens through the foundational syncs and the effect runtimes. It includes themed colour bindings, typography, and elevation shadows. It includes touch-target density, ripples, shape morph, and button repaints.

The ancestor walk is bounded by `MAX_THEME_CONTEXT_DEPTH` (`256`).

## Limitations

- Scopes only affect Material themed syncs and effect runtimes.
- They do not affect arbitrary host systems that query the global resource directly.

## Interactive demo

<iframe src="../../demo/material/?sample=material-themescope" title="ThemeScope interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-themescope)

## Try it

- See an outer dark, ocean-seeded scope inside a global-theme panel.
- See a light, rose-seeded scope nested inside it.
- Each level renders bound surface text and three role swatches.
- The outer scope has a filled action and progress indicator. The nested scope has a tonal action.
- Toggle the outer or nested appearance.
- Cycle either scope seed.
- Watch only that subtree repaint. The status pill reports the change.
- Cycle the global seed. Confirm the scoped panels keep their own appearance and seeds.
- Note the nested light rose palette overrides the outer dark ocean scope.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{
    Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeMode, ThemeScope,
};

fn spawn_scoped_panel(mut commands: Commands) {
    let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
    commands.spawn(ThemeScope::new(dark)).with_children(|parent| {
        parent.spawn((
            Node::default(),
            ThemeBackgroundColor::new(SemanticToken::Surface),
        ));
    });
}
```
