import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:md3_gallery_flutter/main.dart';

/// Reference-sized surface used by every test in this file.
void _setReferenceSize(WidgetTester tester) {
  tester.view.devicePixelRatio = 1.0;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.reset);
}

/// The `_PrimitiveCard` column that owns the "Motion & Reactive" title.
Finder get _motionCard => find
    .ancestor(of: find.text('Motion & Reactive'), matching: find.byType(Column))
    .first;

void main() {
  // Without the bundled fonts the tests fall back to the wide Ahem test font
  // and the fixed label slots of the gallery overflow.
  setUpAll(() async {
    final inter = FontLoader('Inter')
      ..addFont(rootBundle.load('assets/fonts/Inter-Variable.ttf'));
    await inter.load();
    try {
      final icons = FontLoader('MaterialIcons')
        ..addFont(rootBundle.load('fonts/MaterialIcons-Regular.otf'));
      await icons.load();
    } on Object {
      // Fall back to the test font.
    }
  });

  testWidgets('gallery renders both catalogs and the control bar', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp());

    expect(find.text('Material Design 3 + Base Widgets'), findsOneWidget);
    expect(find.text('Base Primitives Catalog'), findsOneWidget);
    expect(find.text('Actions'), findsOneWidget);
    expect(find.text('Badges'), findsOneWidget);
    expect(find.text('Containment'), findsOneWidget);
    expect(find.text('Navigation'), findsOneWidget);
    expect(find.text('Selection'), findsOneWidget);
    expect(find.text('Text Inputs'), findsOneWidget);
    expect(find.text('1.000 Einträge virtualisiert'), findsOneWidget);
  });

  testWidgets('viewport preset constrains the preview width', (tester) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp(initialBreakpointPx: 420));

    final hasMobileConstraint = tester
        .widgetList<ConstrainedBox>(find.byType(ConstrainedBox))
        .any((box) => box.constraints.maxWidth == 420);
    expect(hasMobileConstraint, isTrue);
  });

  // ---------------------------------------------------------------------------
  // Control bar: every control updates the status line and the live preview.
  // ---------------------------------------------------------------------------

  testWidgets(
    'control bar drives polarity, contrast, reduced motion, viewport, '
    'seed and direction',
    (tester) async {
      _setReferenceSize(tester);

      await tester.pumpWidget(const GalleryApp());
      await tester.pump();

      BuildContext preview() =>
          tester.element(find.text('Base Primitives Catalog'));

      expect(
        find.text(
          'light · standard contrast · seed 1/5 · LTR · full motion · '
          'Desktop 1280',
        ),
        findsOneWidget,
      );
      expect(Theme.of(preview()).brightness, Brightness.light);

      // Dark polarity recolours the whole preview.
      await tester.tap(find.text('○ Dark'));
      await tester.pump();
      expect(
        find.text(
          'dark · standard contrast · seed 1/5 · LTR · full motion · '
          'Desktop 1280',
        ),
        findsOneWidget,
      );
      expect(Theme.of(preview()).brightness, Brightness.dark);

      // Contrast level 1.0 = high contrast.
      await tester.tap(find.text('○ High'));
      await tester.pump();
      expect(
        find.text(
          'dark · high contrast · seed 1/5 · LTR · full motion · Desktop 1280',
        ),
        findsOneWidget,
      );

      // Reduced Motion is forwarded as `MediaQuery.disableAnimations` to every
      // section, not just the primitives pulse.
      expect(MediaQuery.of(preview()).disableAnimations, isFalse);
      await tester.tap(find.text('○ An'));
      await tester.pump();
      expect(
        find.text(
          'dark · high contrast · seed 1/5 · LTR · reduced motion · '
          'Desktop 1280',
        ),
        findsOneWidget,
      );
      expect(MediaQuery.of(preview()).disableAnimations, isTrue);

      // Tablet 720 narrows the preview frame.
      await tester.tap(find.text('○ Tablet 720'));
      await tester.pump();
      expect(
        find.text(
          'dark · high contrast · seed 1/5 · LTR · reduced motion · Tablet 720',
        ),
        findsOneWidget,
      );
      expect(
        tester
            .widgetList<ConstrainedBox>(find.byType(ConstrainedBox))
            .any((box) => box.constraints.maxWidth == 720),
        isTrue,
      );

      // Seed colour cycles through the five reference seeds.
      await tester.tap(find.text('Seed colour'));
      await tester.pump();
      expect(
        find.text(
          'dark · high contrast · seed 2/5 · LTR · reduced motion · Tablet 720',
        ),
        findsOneWidget,
      );

      // RTL flips the app-wide directionality.
      expect(Directionality.of(preview()), TextDirection.ltr);
      await tester.tap(find.text('RTL'));
      await tester.pump();
      expect(
        find.text(
          'dark · high contrast · seed 2/5 · RTL · reduced motion · Tablet 720',
        ),
        findsOneWidget,
      );
      expect(Directionality.of(preview()), TextDirection.rtl);
    },
  );

  // ---------------------------------------------------------------------------
  // Primitives catalog: scroll, virtualization and live motion.
  // ---------------------------------------------------------------------------

  testWidgets('scroll primitive and the virtual list scroll; the list stays '
      'virtualized', (tester) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp());
    await tester.pump();

    // ScrollView · 12 Zeilen: the inner list scrolls independently of the page.
    // Revealing the caption only scrolls the outer page, never the inner list.
    await tester.ensureVisible(find.text('ScrollView · 12 Zeilen, Mausrad'));
    await tester.pump();
    final Finder scrollList = find
        .ancestor(
          of: find.text('Scroll-Zeile 1'),
          matching: find.byType(Scrollable),
        )
        .first;
    final ScrollPosition scrollPosition = tester
        .state<ScrollableState>(scrollList)
        .position;
    expect(scrollPosition.pixels, 0);
    await tester.drag(find.text('Scroll-Zeile 2'), const Offset(0, -60));
    await tester.pump();
    expect(
      scrollPosition.pixels,
      greaterThan(0),
      reason: 'dragging the ScrollView primitive must scroll it',
    );

    // VirtualListView · 1.000 Einträge: only a windowed handful of rows exist
    // while the list scrolls to entry 500.
    await tester.ensureVisible(find.text('VirtualListView · 1.000 Einträge'));
    await tester.pump();
    final Finder virtualList = find.byKey(
      const ValueKey<String>('gallery-virtual-list'),
    );
    expect(virtualList, findsOneWidget);
    final Finder virtualScrollable = find
        .descendant(of: virtualList, matching: find.byType(Scrollable))
        .first;
    final ScrollPosition virtualPosition = tester
        .state<ScrollableState>(virtualScrollable)
        .position;
    expect(virtualPosition.pixels, 0);
    expect(find.text('Eintrag 0001'), findsOneWidget);
    expect(find.text('Eintrag 0500'), findsNothing);

    await tester.scrollUntilVisible(
      find.text('Eintrag 0500'),
      // A 400 px step (~15 rows) is smaller than the viewport + cache window,
      // so the row can never be scrolled past between two iterations.
      400,
      scrollable: virtualScrollable,
      maxScrolls: 60,
    );
    expect(find.text('Eintrag 0500'), findsOneWidget);
    expect(find.text('Eintrag 0001'), findsNothing);
    expect(virtualPosition.pixels, greaterThan(1000));
    // Virtualization: a small window instead of 1.000 built rows.
    expect(find.textContaining('Eintrag ').evaluate().length, lessThan(40));
  });

  testWidgets('motion card pulses between 56/72 dp, primary/tertiary and '
      '0.35/1.0 opacity while reduced motion is off', (tester) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp());
    await tester.pump();

    final Finder card = _motionCard;
    final ColorScheme scheme = Theme.of(tester.element(card)).colorScheme;
    AnimatedContainer box() => tester.widget<AnimatedContainer>(
      find.descendant(of: card, matching: find.byType(AnimatedContainer)),
    );
    AnimatedOpacity fade() => tester.widget<AnimatedOpacity>(
      find.descendant(of: card, matching: find.byType(AnimatedOpacity)),
    );

    // The pulse starts expanded: 72 dp tertiary box, opacity target 1.0.
    expect(box().constraints!.maxWidth, 72);
    expect((box().decoration! as BoxDecoration).color, scheme.tertiary);
    expect(fade().opacity, 1.0);
    expect(
      find.descendant(of: card, matching: find.text('expand')),
      findsOneWidget,
    );
    expect(
      tester.binding.transientCallbackCount,
      greaterThan(0),
      reason: 'the pulse animation must be running with full motion',
    );

    // Half period (900 ms) collapses the target values.
    await tester.pump(const Duration(milliseconds: 1000));
    expect(box().constraints!.maxWidth, 56);
    expect((box().decoration! as BoxDecoration).color, scheme.primary);
    expect(fade().opacity, 0.35);
    expect(
      find.descendant(of: card, matching: find.text('collapse')),
      findsOneWidget,
    );

    // The next pulse re-expands and increments the reactive pulse counter.
    await tester.pump(const Duration(milliseconds: 900));
    expect(box().constraints!.maxWidth, 72);
    expect((box().decoration! as BoxDecoration).color, scheme.tertiary);
    expect(fade().opacity, 1.0);
    expect(
      find.descendant(of: card, matching: find.text('expand')),
      findsOneWidget,
    );
    expect(
      tester.widget<Text>(find.textContaining('ReactiveText ·')).data,
      matches(RegExp(r'^ReactiveText · [2-9]\d* Pulse · \d+ s Laufzeit$')),
    );
  });

  testWidgets('reduced motion pins the pulse and reaches MediaQuery', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp(initialReducedMotion: true));
    await tester.pump();

    final Finder card = _motionCard;
    final ColorScheme scheme = Theme.of(tester.element(card)).colorScheme;
    AnimatedContainer box() => tester.widget<AnimatedContainer>(
      find.descendant(of: card, matching: find.byType(AnimatedContainer)),
    );

    expect(
      MediaQuery.of(tester.element(card)).disableAnimations,
      isTrue,
      reason: 'the gallery flag must reach every section',
    );
    expect(box().constraints!.maxWidth, 56);
    expect((box().decoration! as BoxDecoration).color, scheme.primary);
    expect(
      tester
          .widget<AnimatedOpacity>(
            find.descendant(of: card, matching: find.byType(AnimatedOpacity)),
          )
          .opacity,
      0.35,
    );
    expect(
      find.descendant(of: card, matching: find.text('collapse')),
      findsOneWidget,
    );
    expect(find.textContaining('ReactiveText · 0 Pulse'), findsOneWidget);

    // A second of pumped time must not move the pinned demo.
    await tester.pump(const Duration(seconds: 1));
    expect(box().constraints!.maxWidth, 56);
    expect(find.textContaining('ReactiveText · 0 Pulse'), findsOneWidget);
  });

  // ---------------------------------------------------------------------------
  // Wave 7: M3E control-bar metrics and the Wave-6 primitive catalog cards.
  // ---------------------------------------------------------------------------

  testWidgets('control-bar pills use the M3E 16 dp horizontal padding', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp());
    await tester.pump();

    final FilledButton light = tester.widget<FilledButton>(
      find.widgetWithText(FilledButton, '● Light'),
    );
    final EdgeInsetsGeometry? padding = light.style?.padding?.resolve(
      <WidgetState>{},
    );
    final Size? minimumSize = light.style?.minimumSize?.resolve(
      <WidgetState>{},
    );

    expect(padding, const EdgeInsets.symmetric(horizontal: 16));
    expect(minimumSize, const Size(0, 48));
  });

  const List<String> wave7Cards = <String>[
    'Layout-Boxen & Table',
    'Display & Motion',
    'Scroll & Paging',
    'Input & Overlays',
  ];

  /// The `_PrimitiveCard` column that owns [title].
  Finder primitiveCard(String title) =>
      find.ancestor(of: find.text(title), matching: find.byType(Column)).first;

  testWidgets('Wave-6 primitive cards render in the desktop 3-column raster', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp());
    await tester.pump();

    for (final String title in wave7Cards) {
      expect(find.text(title), findsOneWidget, reason: 'card "$title"');
    }

    double cardWidth(String title) {
      final SizedBox box = tester.widget<SizedBox>(
        find
            .ancestor(of: find.text(title), matching: find.byType(SizedBox))
            .first,
      );
      return box.width!;
    }

    final List<double> widths = <double>[
      for (final String title in const <String>[
        'Layout & Display',
        'Layout-Boxen & Table',
        'Display & Motion',
      ])
        cardWidth(title),
    ];
    expect(widths.toSet().length, 1, reason: 'three equal desktop columns');
    // 1280 window − 16 root padding − 4 preview padding − 16 catalog padding
    // − 1 dp catalog border per side, three columns with 16 dp gaps.
    expect(widths.first, closeTo((1206 - 32) / 3, 0.5));

    // The new cards demonstrate the Wave-6 primitives.
    expect(find.text('Kennzahl'), findsOneWidget);
    expect(find.text('Index 1'), findsOneWidget);
    expect(find.text('AnimatedCrossFade · first'), findsOneWidget);
    expect(
      find.descendant(
        of: primitiveCard('Display & Motion'),
        matching: find.byType(FadeInImage),
      ),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey<String>('gallery-paging-virtual')),
      findsOneWidget,
    );
    expect(
      find.descendant(
        of: primitiveCard('Scroll & Paging'),
        matching: find.byType(PageView),
      ),
      findsOneWidget,
    );
  });

  testWidgets('mobile 420 stacks every card in one column', (tester) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp(initialBreakpointPx: 420));
    await tester.pump();

    for (final String title in wave7Cards) {
      final SizedBox box = tester.widget<SizedBox>(
        find
            .ancestor(of: find.text(title), matching: find.byType(SizedBox))
            .first,
      );
      // 420 preview − 4 × 2 preview padding − 16 × 2 catalog padding
      // − 1 × 2 catalog border.
      expect(box.width, closeTo(378, 0.5), reason: 'card "$title"');
    }
  });

  testWidgets('reduced motion pins every Wave-6 animation demo', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp(initialReducedMotion: true));
    await tester.pump();

    final Finder displayCard = primitiveCard('Display & Motion');
    final Iterable<AnimatedCrossFade> crossFades = tester
        .widgetList<AnimatedCrossFade>(
          find.descendant(
            of: displayCard,
            matching: find.byType(AnimatedCrossFade),
          ),
        );
    expect(crossFades, isNotEmpty);
    for (final AnimatedCrossFade fade in crossFades) {
      expect(fade.duration, Duration.zero);
    }

    for (final AnimatedScale scale in tester.widgetList<AnimatedScale>(
      find.descendant(of: displayCard, matching: find.byType(AnimatedScale)),
    )) {
      expect(scale.duration, Duration.zero);
    }
    for (final AnimatedRotation rotation in tester.widgetList<AnimatedRotation>(
      find.descendant(of: displayCard, matching: find.byType(AnimatedRotation)),
    )) {
      expect(rotation.turns, 0.25);
      expect(rotation.duration, Duration.zero);
    }
    for (final AnimatedSlide slide in tester.widgetList<AnimatedSlide>(
      find.descendant(of: displayCard, matching: find.byType(AnimatedSlide)),
    )) {
      expect(slide.offset, const Offset(0.15, 0));
      expect(slide.duration, Duration.zero);
    }

    final FadeInImage fadeIn = tester.widget<FadeInImage>(
      find.descendant(of: displayCard, matching: find.byType(FadeInImage)),
    );
    expect(fadeIn.fadeInDuration, Duration.zero);
  });

  testWidgets('gesture, dismissible, menu and reactive-effect demos react', (
    tester,
  ) async {
    _setReferenceSize(tester);

    await tester.pumpWidget(const GalleryApp(initialReducedMotion: true));
    await tester.pump();

    expect(find.text('zuletzt: Tap · 0 Ereignisse'), findsOneWidget);

    final Finder gesture = find.byKey(
      const ValueKey<String>('gallery-gesture'),
    );
    await tester.ensureVisible(gesture);
    await tester.pump();
    await tester.tap(gesture);
    // A tap is only promoted once the 300 ms double-tap window elapsed.
    await tester.pump(const Duration(milliseconds: 350));
    await tester.pump();
    expect(find.text('zuletzt: Tap · 1 Ereignisse'), findsOneWidget);
    expect(find.text('ReactiveEffect · 1'), findsOneWidget);

    await tester.longPress(gesture);
    await tester.pump();
    expect(find.text('zuletzt: LongPress · 2 Ereignisse'), findsOneWidget);

    final Finder dismissible = find.byKey(
      const ValueKey<String>('gallery-dismissible'),
    );
    await tester.ensureVisible(dismissible);
    await tester.pump();
    await tester.drag(dismissible, const Offset(-320, 0));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump(const Duration(milliseconds: 300));
    // The resize animation gets its first tick on the frame after the slide
    // completes, so it needs one more 300 ms window before `onDismissed` runs.
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump();
    expect(dismissible, findsNothing);
    expect(find.text('ReactiveEffect · 3'), findsOneWidget);

    final Finder anchor = find.byKey(const ValueKey<String>('gallery-anchor'));
    await tester.ensureVisible(anchor);
    await tester.pump();
    await tester.tap(anchor);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text('Anchor · below start'), findsOneWidget);

    final Iterable<Scrollbar> scrollbars = tester.widgetList<Scrollbar>(
      find.byType(Scrollbar),
    );
    expect(
      scrollbars.any(
        (Scrollbar bar) =>
            (bar.thumbVisibility ?? false) && (bar.trackVisibility ?? false),
      ),
      isTrue,
      reason: 'the pinned ScrollView shows thumb and track',
    );
  });
}
