//! Thin binary entry point for the interactive gallery.
//!
//! The gallery itself lives in the `material_design_3_examples` library
//! (`src/gallery.rs`), shared with the parity interaction driver.

fn main() -> bevy::app::AppExit {
    material_design_3_examples::gallery::run()
}
