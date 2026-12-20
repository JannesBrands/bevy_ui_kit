import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:md3_gallery_flutter/main.dart';

/// Per-section reference captures used to validate the Bevy gallery.
///
/// Writes `screenshots/sections/flutter_<slug>_<k>.png` (run with
/// `--update-goldens`), one file per scroll window, plus
/// `titles_<family>.txt` for every non-empty family. `titles.txt` keeps the
/// Material list for backward compatibility.
///
/// The window offsets must match the capture offsets of the Bevy gallery.
/// The step is smaller than the visible content height so consecutive windows
/// overlap and can be stitched.
const List<double> kCaptureOffsets = <double>[
  0,
  400,
  800,
  1200,
  1600,
  2000,
  2400,
  2800,
  3200,
  3600,
  4000,
  4400,
  4800,
];

/// Families captured by the reference run.
///
/// Material comes first so its captures and title list are byte-for-byte the
/// same as before the family switcher existed. Base (primitive cards) and
/// Cupertino (no sections yet) register no `_Section` titles and are skipped
/// cleanly until their catalogs do.
const List<GalleryFamily> kCaptureFamilies = <GalleryFamily>[
  GalleryFamily.material,
  GalleryFamily.base,
  GalleryFamily.cupertino,
];

String slug(String title) =>
    title.toLowerCase().replaceAll(RegExp(r'[^a-z0-9]+'), '_');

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
    try {
      final icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // Fall back to the test font.
    }
    // The Cupertino showcase renders CupertinoIcons glyphs (navigation bars,
    // tab bar, list tiles, ...); load the package font when the test bundle
    // exposes it.
    try {
      final cupertinoIcons = FontLoader('CupertinoIcons')
        ..addFont(
          rootBundle.load(
            'packages/cupertino_icons/assets/CupertinoIcons.ttf',
          ),
        );
      await cupertinoIcons.load();
    } on Object {
      // Fall back to the test font.
    }
  });

  testWidgets('capture every section', (tester) async {
    // The automated test binding replaces every elevation shadow with a solid
    // black outline; the reference captures must show the real shadows. The
    // flag is restored before the test ends because the framework verifies the
    // painting debug variables afterwards.
    debugDisableShadows = false;
    try {
      await _captureSections(tester);
    } finally {
      debugDisableShadows = true;
    }
  });
}

Future<void> _captureSections(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.reset);

  for (final family in kCaptureFamilies) {
    // `gallerySectionTitles` is a process-global set filled by `_Section`
    // while it builds, so it accumulates across pumps: every family pass
    // starts from an empty set.
    gallerySectionTitles.clear();

    await tester.pumpWidget(
      GalleryApp(
        // A distinct key forces a fresh `_GalleryAppState`: `sectionFilter`
        // and `initialFamily` are only read in `initState`.
        key: ValueKey<String>('family#${family.name}'),
        initialReducedMotion: true,
        initialFamily: family,
      ),
    );
    await tester.pump();

    final titles = gallerySectionTitles.toList();
    if (titles.isEmpty) {
      // Nothing registered a section for this family yet.
      continue;
    }

    File('screenshots/sections/titles_${family.name}.txt')
      ..createSync(recursive: true)
      ..writeAsStringSync('${titles.join('\n')}\n');
    if (family == GalleryFamily.material) {
      // Backward-compatible list consumed by older capture scripts.
      File('screenshots/sections/titles.txt')
        ..createSync(recursive: true)
        ..writeAsStringSync('${titles.join('\n')}\n');
    }

    for (final title in titles) {
      for (var window = 0; window < kCaptureOffsets.length; window++) {
        await tester.pumpWidget(
          GalleryApp(
            key: ValueKey('${family.name}#$title#$window'),
            initialReducedMotion: true,
            sectionFilter: title,
            initialFamily: family,
          ),
        );
        await tester.pump();
        if (kCaptureOffsets[window] > 0) {
          final scroller = tester.widget<SingleChildScrollView>(
            find.byType(SingleChildScrollView).first,
          );
          final controller = scroller.controller!;
          // `ScrollPosition.jumpTo` writes `pixels` without clamping, so an
          // offset beyond the content end would scroll the section out of
          // view instead of resting at its bottom like the Bevy gallery does.
          final max = controller.position.maxScrollExtent;
          controller.jumpTo(kCaptureOffsets[window].clamp(0.0, max));
          await tester.pump();
        }
        await expectLater(
          find.byKey(GalleryApp.rootKey),
          matchesGoldenFile(
            '../screenshots/sections/flutter_${slug(title)}_$window.png',
          ),
        );
      }
    }
  }
}
