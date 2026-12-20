# bevy_ui_kit — Interactive Widget Samples

This site documents every widget and foundation in the `bevy_ui_kit` workspace
with an English guide followed by a live WebAssembly demo. The samples are
built from the same crates that ship in the repository:

- **Foundation** — `bevy_ui_foundation`: layout, display, input, scrolling,
  motion, reactive bindings, and accessibility primitives.
- **Material 3** — `bevy_ui_material`: foundations, effects, adaptive
  scaffolds, and the Material Design 3 component set.
- **Cupertino** — `bevy_ui_cupertino`: Apple HIG foundations, actions, containment,
  feedback, navigation, selection, pickers, and text inputs.

## How the samples are served

Each docs page embeds one iframe from the family's shared WASM binary:

| Family | Demo base | Rustdoc |
| --- | --- | --- |
| Foundation | [Open sample index](../demo/foundation/) | [API docs](../api/bevy_ui_foundation/) |
| Material 3 | [Open sample index](../demo/material/) | [API docs](../api/bevy_ui_material/) |
| Cupertino | [Open sample index](../demo/cupertino/) | [API docs](../api/bevy_ui_cupertino/) |

All sample pages use the query parameter `sample=<family>-<slug>` and can be
opened directly in a new browser tab. Use **Reset** in the sample shell or
reload the iframe to start a demo from scratch.

## Reading a sample page

Every page follows the same structure:

1. **Prose explanation** — purpose, mental model, key builders, variants,
   theming, accessibility, and known limitations (always before the demo).
2. **Interactive demo** — the live WASM build with the target widget(s).
3. **Try it** — the interactions worth exercising.
4. **Minimal example** — a short Rust snippet using the real API.

## Themes and controls

The docs and the embedded demos follow the same light/dark theme preference
where the widget supports appearance switching. Demos that exercise RTL,
text scaling, reduced motion, or contrast expose their own controls. The
family binaries are single-threaded WebGL2 builds so they run on GitHub Pages
without custom response headers.

## Local development

```bash
# Build one family binary with Trunk (from the repository root)
cargo run --quiet -p xtask -- samples-build --family foundation --release

# Build all three family binaries
cargo run --quiet -p xtask -- samples-build --all --release

# Build the docs site
mdbook build docs

# Check manifest, prose, iframe targets, and route registration
cargo run --quiet -p xtask -- samples-check
```

The local runtime opens a native Bevy window; pass a sample route explicitly:

```bash
cargo run -p widget_samples --no-default-features --features family-foundation -- foundation-row
```

## Source and licensing

The samples live in `crates/widget_samples`, the guides in `docs/src`,
and the single source of truth for IDs, routes, and iframe targets is
`samples/manifest.toml` at the repository root. License texts and
third-party notices for the workspace, the Flutter-derived material, and
the bundled fonts are collected on the
[Licenses and Third-Party Notices](licenses.md) page.
