# Third-Party Notices — bevy_ui_material

`bevy_ui_material` is dual-licensed under MIT OR Apache-2.0 (see
`LICENSE-MIT` and `LICENSE-APACHE`). The following third-party material is
incorporated into this crate and remains governed by its own license.

## Flutter framework and material_ui (BSD-3-Clause)

Substantial portions of this crate — including its Material Design 3 widgets,
foundations, effects, adaptive scaffolds, and the 1:1 Flutter parity test
fixtures in `tests/flutter_parity_*` — are ports, translations, or behavioral
mirrors of the Flutter framework (https://github.com/flutter/flutter) and the
Flutter `material_ui` 1.12.0 package
(https://github.com/flutter/packages/tree/main/packages/material_ui). This
includes the ink-sparkle functions in `assets/shaders/md_ripple.wgsl` (ported
from Flutter's `shaders/ink_sparkle.frag`) and the color/tone/HCT behavior
noted below.

Copyright 2013 The Flutter Authors
Copyright 2014 The Flutter Authors. All rights reserved.

Copyright 2013 The Flutter Authors
Copyright 2014 The Flutter Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above
      copyright notice, this list of conditions and the following
      disclaimer in the documentation and/or other materials provided
      with the distribution.
    * Neither the name of Google Inc. nor the names of its
      contributors may be used to endorse or promote products derived
      from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Material Color Utilities (Apache-2.0)

The Material Design 3 color foundations in `src/foundations/color/` and
`src/foundations/hct.rs` mirror algorithms from Google's
material-color-utilities (Apache License 2.0):
https://github.com/material-foundation/material-color-utilities

This is a Rust port/reimplementation; the upstream project and its
contributors retain copyright in their algorithms and notices. A copy of the
Apache License 2.0 is included in `LICENSE-APACHE` and
`assets/fonts/Apache-2.0.txt`.

## AndroidX Graphics Shapes (Apache-2.0)

The rounded-polygon, feature-matching, and morph code in
`src/foundations/polygon/`, and the seven loading-indicator shapes in
`src/foundations/polygon/shapes.rs`, are ports of androidx
graphics-shapes and the Material 3 `MaterialShapes` definitions
(Apache License 2.0):
https://github.com/androidx/androidx (graphics-shapes)

This is a Rust port/reimplementation; the upstream project and its
contributors retain copyright in their algorithms and notices. A copy
of the Apache License 2.0 is included in `LICENSE-APACHE` and
`assets/fonts/Apache-2.0.txt`.

## Bundled fonts

The `default-assets` feature embeds the Roboto and Noto Sans font binaries
from `assets/fonts/`:

- Roboto — Apache License 2.0, Copyright 2011 Google Inc.
  (`assets/fonts/Apache-2.0.txt`)
- Noto Sans — SIL Open Font License 1.1, Copyright 2015 Google LLC
  (`assets/fonts/OFL-1.1-NotoSans.txt`)

See `assets/fonts/LICENSE.txt` in this crate for the full per-font index.
Other font license texts in `assets/fonts/` cover fonts used by the workspace
gallery and samples but not embedded in this crate.
