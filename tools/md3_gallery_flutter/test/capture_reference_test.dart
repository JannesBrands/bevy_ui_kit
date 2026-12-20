import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:md3_gallery_flutter/main.dart';

/// One reference screenshot preset.
///
/// Every preset renders at a 1280 x 900 test surface with a device pixel ratio
/// of 1.0, so the generated PNGs are directly comparable. `width` is the
/// preview width (the gallery's breakpoint), `offset` the initial scroll
/// offset, and `rtl` flips the gallery direction.
typedef _ReferencePreset = ({
  String name,
  GalleryFamily family,
  bool dark,
  double contrast,
  double width,
  double offset,
  bool rtl,
});

/// Screenshot presets captured by this golden test.
///
/// The Material entries keep their original names, arguments and golden files;
/// the Cupertino entries cover the new family with the same surface setup.
///
/// Offsets: the Cupertino showcase is rendered after the shared base
/// primitives catalog, at the same position the MD3 component grid occupies
/// for the Material family. The `620` offset of the existing `md3_components`
/// presets is therefore reused for every Cupertino entry, so the family
/// captures frame the same page region as their Material counterparts instead
/// of inventing a family-specific magic number. The mobile preset keeps the
/// same offset too: only the preview width changes, which keeps the golden a
/// pure width comparison against the Bevy preset.
const List<_ReferencePreset> presets = <_ReferencePreset>[
  (
    name: 'light_desktop',
    family: GalleryFamily.material,
    dark: false,
    contrast: 0.0,
    width: 1280,
    offset: 0.0,
    rtl: false,
  ),
  (
    name: 'dark_desktop',
    family: GalleryFamily.material,
    dark: true,
    contrast: 0.0,
    width: 1280,
    offset: 0.0,
    rtl: false,
  ),
  (
    name: 'high_contrast_dark',
    family: GalleryFamily.material,
    dark: true,
    contrast: 1.0,
    width: 1280,
    offset: 0.0,
    rtl: false,
  ),
  (
    name: 'mobile_420',
    family: GalleryFamily.material,
    dark: true,
    contrast: 0.0,
    width: 420,
    offset: 0.0,
    rtl: false,
  ),
  (
    name: 'md3_components_light',
    family: GalleryFamily.material,
    dark: false,
    contrast: 0.0,
    width: 1280,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'md3_components_dark',
    family: GalleryFamily.material,
    dark: true,
    contrast: 0.0,
    width: 1280,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'md3_controls_light',
    family: GalleryFamily.material,
    dark: false,
    contrast: 0.0,
    width: 1280,
    offset: 1120.0,
    rtl: false,
  ),
  (
    name: 'md3_controls_dark',
    family: GalleryFamily.material,
    dark: true,
    contrast: 0.0,
    width: 1280,
    offset: 1120.0,
    rtl: false,
  ),
  (
    name: 'cupertino_light_desktop',
    family: GalleryFamily.cupertino,
    dark: false,
    contrast: 0.0,
    width: 1280,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'cupertino_dark_desktop',
    family: GalleryFamily.cupertino,
    dark: true,
    contrast: 0.0,
    width: 1280,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'cupertino_high_contrast_dark',
    family: GalleryFamily.cupertino,
    dark: true,
    contrast: 1.0,
    width: 1280,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'cupertino_mobile_420',
    family: GalleryFamily.cupertino,
    dark: true,
    contrast: 0.0,
    width: 420,
    offset: 620.0,
    rtl: false,
  ),
  (
    name: 'cupertino_rtl_desktop',
    family: GalleryFamily.cupertino,
    dark: false,
    contrast: 0.0,
    width: 1280,
    offset: 620.0,
    rtl: true,
  ),
];

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    final inter = FontLoader('Inter')
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await inter.load();
    // CupertinoAlertDialog/CupertinoActionSheet hardcode the
    // 'CupertinoSystemText'/'CupertinoSystemDisplay' families with
    // inherit:false, bypassing the theme's Inter styles; on Linux those
    // families don't exist and dialog text renders as test-font bars.
    // Alias these families (and 'Roboto', specified by some M3
    // defaults) to the bundled Inter face.
    for (final String family in <String>[
      'CupertinoSystemText',
      'CupertinoSystemDisplay',
      'Roboto',
    ]) {
      final FontLoader alias = FontLoader(family)
        ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
      await alias.load();
    }

    // Load Material Icons as well so goldens stay meaningful if they ever
    // include component sections with icons. Failure is non-fatal: the
    // reference presets only require the Inter face.
    try {
      final icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // Icons fall back to the test font on Flutter versions that do not
      // expose the bundled Material Icons asset to the test bundle.
    }

    // The Cupertino showcase renders CupertinoIcons glyphs (navigation bars,
    // tab bar, list tiles, ...). The font ships with the cupertino_icons
    // dependency; loading it is best-effort for the same reason as the
    // Material Icons block above.
    try {
      final cupertinoIcons = FontLoader('CupertinoIcons')
        ..addFont(
          rootBundle.load(
            'packages/cupertino_icons/assets/CupertinoIcons.ttf',
          ),
        );
      await cupertinoIcons.load();
    } on Object {
      // Cupertino glyphs fall back to the test font when the package asset is
      // not part of the test bundle.
    }
  });

  for (final preset in presets) {
    testWidgets('reference screenshot ${preset.name}', (tester) async {
      tester.view.devicePixelRatio = 1.0;
      tester.view.physicalSize = const Size(1280, 900);
      addTearDown(tester.view.reset);

      await tester.pumpWidget(
        GalleryApp(
          initialFamily: preset.family,
          initialDark: preset.dark,
          initialContrastLevel: preset.contrast,
          initialBreakpointPx: preset.width,
          initialRtl: preset.rtl,
          initialScrollOffset: preset.offset,
          // The motion demo pulses on a repeating controller; pinning reduced
          // motion keeps the reference goldens independent of how long the
          // test process has been running.
          initialReducedMotion: true,
        ),
      );
      await tester.pump();

      await expectLater(
        find.byKey(GalleryApp.rootKey),
        matchesGoldenFile('../screenshots/flutter_${preset.name}.png'),
      );
    });
  }
}
