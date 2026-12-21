//! The `default-assets` fonts are bundled inside the crate and
//! registered as embedded assets, so `Md3FontRegistry::with_default_assets`
//! resolves its `fonts/…` paths even when the host asset root does not
//! contain them.

// Tests assert on exact state and use expect, so the lints below are allowed.
#![cfg(feature = "default-assets")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use bevy::asset::{AssetPlugin, Assets, LoadState};
use bevy::prelude::*;
use bevy::text::{Font, TextPlugin};

use bevy_ui_material::Md3Plugin;
use bevy_ui_material::core::assets::{FontRole, Md3FontRegistry};

#[test]
fn bundled_fonts_load_from_embedded_assets() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        // Point the file source at a directory that does not exist: if
        // the fonts resolve now, they came from the embedded source.
        .add_plugins(AssetPlugin {
            file_path: "/nonexistent-md3-embedded-test-assets".into(),
            ..AssetPlugin::default()
        })
        .add_plugins(TextPlugin)
        .add_plugins(Md3Plugin);

    let asset_server = app.world().resource::<AssetServer>().clone();
    let registry = Md3FontRegistry::with_default_assets(&asset_server);

    assert_eq!(
        registry.family_name(FontRole::Brand),
        Some("Roboto"),
        "brand family is Roboto"
    );
    // Flutter's default typography uses Roboto for both roles; Noto Sans
    // is registered as a named fallback family (see `with_default_assets`).
    assert_eq!(
        registry.family_name(FontRole::Plain),
        Some("Roboto"),
        "plain family defaults to Roboto (Noto Sans stays a named family)"
    );

    let mut handles = Vec::new();
    for role in [FontRole::Brand, FontRole::Plain] {
        let family = registry.family(role);
        for handle in [&family.regular, &family.medium, &family.bold] {
            handles.push(
                handle
                    .as_ref()
                    .expect("every bundled weight is registered")
                    .clone(),
            );
        }
    }

    for _ in 0..60 {
        app.update();
    }

    let fonts = app.world().resource::<Assets<Font>>();
    for handle in &handles {
        assert!(
            matches!(
                asset_server.get_load_state(handle.id()),
                Some(LoadState::Loaded)
            ),
            "bundled font {handle:?} reached the loaded state (state: {:?})",
            asset_server.get_load_state(handle.id())
        );
        assert!(
            fonts.get(handle.id()).is_some(),
            "bundled font {handle:?} is present in Assets<Font>"
        );
    }
}
