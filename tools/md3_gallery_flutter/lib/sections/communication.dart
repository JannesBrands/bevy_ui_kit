part of '../main.dart';

/// Full circle in radians, used by the hand-drawn Expressive indicators.
const double _tau = 6.283185307179586;

/// Painted sweep of the crate's three-quarter border ring.
///
/// A rounded `bevy_ui` border quarter bleeds roughly 14° into the open quarter
/// at each end, so the 270° three-quarter arc covers about 298° of pixels
/// (flat rings and loading arc). The reduced-motion
/// snapshots pass this fraction to the real SDK ring so the rest-state
/// footprint matches the Rust capture while full motion keeps the SDK arc.
const double _kBorderRingSweep = 298 / 360;

/// Rotation that centres the flat ring's gap on the left edge.
///
/// The SDK starts determinate arcs at the top; the crate's border ring leaves
/// the left quarter open. `-59°` turns the 298° arc's gap into 149°..211°
/// (centred at 180°), which is the measured Rust rest state.
const double _kFlatRingGapRotation = -_tau * 59 / 360;

/// Rotation that centres the loading ring's gap on the bottom edge.
///
/// The crate's loading orb opens its bottom border edge; the 298° arc runs
/// 121°..419°, so its gap covers 59°..121° around the bottom.
const double _kLoadingGapRotation = -_tau * 149 / 360;

/// Small Taylor approximation of sine so the part file needs no `dart:math`.
double _sin(double x) {
  var radians = x % _tau;
  if (radians > _tau / 2) {
    radians -= _tau;
  }
  final squared = radians * radians;
  return radians *
      (1 -
          squared / 6 +
          squared * squared / 120 -
          squared * squared * squared / 5040 +
          squared * squared * squared * squared / 362880);
}

double _cos(double x) => _sin(x + _tau / 4);

/// Whether the gallery's Reduced Motion state is active.
///
/// `_ComponentsGrid` is `const` in `main.dart` and does not forward the flag,
/// so the communication previews read the value from the enclosing
/// [GalleryApp]. It matches `initialReducedMotion`; a live toggle does not
/// rebuild the const grid (documented in the findings). A platform
/// [MediaQuery] animation preference is honoured as a fallback when a section
/// is hosted outside the gallery.
bool _reducedMotionOf(BuildContext context) {
  final state = context.findAncestorStateOfType<_GalleryAppState>();
  if (state != null) {
    return state._reducedMotion;
  }
  return MediaQuery.maybeOf(context)?.disableAnimations ?? false;
}

/// Vertical lift that compensates for Inter's taller 20 sp title line box.
///
/// The Bevy section title renders in a 6 dp shorter box, so every preview body
/// starts 5 dp lower here. Section bodies that cannot shrink their first block
/// are painted back up by this amount.
const double _sectionBodyLift = 5;

/// 11 sp caption that sits above a preview surface.
///
/// The Rust gallery spaces captions and previews by a 10 dp column gap. With
/// Inter's taller line box the same visual gaps need to be set as padding:
/// 22 dp from the caption glyph to the surface and 13 dp from a surface to the
/// next caption.
///
/// The first caption is painted 7 dp higher while its bottom padding shrinks by
/// 6 dp. That pulls the whole following flow up onto the Rust raster and drops
/// the 6 dp the Inter title box added, so content-sized sections end at the
/// same height as the reference.
class _PreviewCaption extends StatelessWidget {
  const _PreviewCaption(this.text, {this.first = false});

  final String text;
  final bool first;

  @override
  Widget build(BuildContext context) {
    final caption = Text(
      text,
      style: TextStyle(
        fontSize: 11,
        color: Theme.of(context).colorScheme.onSurfaceVariant,
      ),
    );
    if (first) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 3),
        child: Transform.translate(offset: const Offset(0, -7), child: caption),
      );
    }
    // One extra dp of top padding keeps the 82 dp preview pitch of the
    // reference (the Inter caption box is 1 dp shorter than Bevy's).
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 10),
      child: caption,
    );
  }
}

/// 14 sp sub-group heading that separates the new Wave-6 widgets inside a
/// section without renaming the section itself.
class _Subheading extends StatelessWidget {
  const _Subheading(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: 16, bottom: 8),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 14,
          fontWeight: FontWeight.w500,
          height: 1.2,
          color: Theme.of(context).colorScheme.onSurfaceVariant,
        ),
      ),
    );
  }
}

class _CommunicationSection extends StatelessWidget {
  const _CommunicationSection();

  @override
  Widget build(BuildContext context) {
    final reducedMotion = _reducedMotionOf(context);
    return _SectionFlow(
      children: [
        const _BadgesSection(),
        const SizedBox(height: 16),
        _ProgressIndicatorsSection(reducedMotion: reducedMotion),
        const SizedBox(height: 16),
        _LoadingIndicatorSection(reducedMotion: reducedMotion),
        const SizedBox(height: 16),
        _SnackbarSection(reducedMotion: reducedMotion),
        const SizedBox(height: 16),
        const _TooltipsSection(),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Badges
// ---------------------------------------------------------------------------

class _BadgesSection extends StatelessWidget {
  const _BadgesSection();

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget anchor(IconData icon) => Container(
      width: 40,
      height: 40,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHigh,
        shape: BoxShape.circle,
      ),
      child: Icon(icon, size: 20, color: scheme.onSurfaceVariant),
    );

    // The Rust gallery stacks a 72 px wide column per badge: a 48 px holder
    // with the circle centred inside, then a centred, wrapping caption.
    Widget item(String caption, Widget badge) => SizedBox(
      width: 72,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(width: 48, height: 48, child: Center(child: badge)),
          // 5 dp instead of the Rust 6 dp: the Inter caption glyph sits 1 dp
          // lower inside its line box, so the raster gap is identical.
          const SizedBox(height: 5),
          Text(
            caption,
            textAlign: TextAlign.center,
            style: TextStyle(
              fontSize: 11,
              height: 1.2,
              color: scheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );

    // Circle avatars share the 56 dp slot so 32/40/56 dp circles sit on one
    // baseline, mirroring the Rust gallery's avatar cells.
    Widget avatar(String caption, Widget circle) => SizedBox(
      width: 64,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(width: 56, height: 56, child: Center(child: circle)),
          const SizedBox(height: 5),
          Text(
            caption,
            textAlign: TextAlign.center,
            style: TextStyle(
              fontSize: 11,
              height: 1.2,
              color: scheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );

    return _Section(
      title: 'Badges',
      children: [
        Transform.translate(
          offset: const Offset(0, -_sectionBodyLift),
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              item('Small dot', Badge(child: anchor(Icons.favorite_border))),
              item(
                'Count 3',
                Badge.count(count: 3, child: anchor(Icons.home_outlined)),
              ),
              item(
                'Count 12',
                Badge.count(count: 12, child: anchor(Icons.person_outlined)),
              ),
              item(
                'Overflow 999+',
                Badge.count(
                  count: 1000,
                  maxCount: 999,
                  child: anchor(Icons.star_border),
                ),
              ),
              item(
                'Label',
                Badge(
                  label: const Text('New'),
                  child: anchor(Icons.settings_outlined),
                ),
              ),
            ],
          ),
        ),
        const _Subheading('Circle Avatars'),
        Wrap(
          spacing: 12,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            avatar(
              'Initials',
              CircleAvatar(
                radius: 20,
                backgroundColor: scheme.primaryContainer,
                foregroundColor: scheme.onPrimaryContainer,
                child: const Text('AB'),
              ),
            ),
            avatar(
              'Icon',
              CircleAvatar(
                radius: 20,
                backgroundColor: scheme.primaryContainer,
                foregroundColor: scheme.onPrimaryContainer,
                child: const Icon(Icons.person_outline),
              ),
            ),
            avatar(
              'Small 32',
              CircleAvatar(
                radius: 16,
                backgroundColor: scheme.primaryContainer,
                foregroundColor: scheme.onPrimaryContainer,
                child: const Text('AB'),
              ),
            ),
            avatar(
              'Medium 40',
              CircleAvatar(
                radius: 20,
                backgroundColor: scheme.primaryContainer,
                foregroundColor: scheme.onPrimaryContainer,
                child: const Text('AB'),
              ),
            ),
            avatar(
              'Large 56',
              CircleAvatar(
                radius: 28,
                backgroundColor: scheme.primaryContainer,
                foregroundColor: scheme.onPrimaryContainer,
                child: const Text('AB'),
              ),
            ),
            avatar(
              'Custom colors',
              CircleAvatar(
                radius: 20,
                backgroundColor: scheme.tertiaryContainer,
                foregroundColor: scheme.onTertiaryContainer,
                child: const Text('AB'),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Progress indicators
// ---------------------------------------------------------------------------

class _ProgressIndicatorsSection extends StatelessWidget {
  const _ProgressIndicatorsSection({required this.reducedMotion});

  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget captionText(String text) => Padding(
      // 5 dp instead of the Rust 6 dp: the Inter caption glyph sits 1 dp lower
      // inside its line box, so the raster gap is identical.
      padding: const EdgeInsets.only(top: 5),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 11,
          height: 1.2,
          color: scheme.onSurfaceVariant,
        ),
      ),
    );

    Widget item(String caption, Widget indicator, {bool centered = false}) =>
        SizedBox(
          width: 190,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: centered
                ? CrossAxisAlignment.center
                : CrossAxisAlignment.start,
            children: [indicator, captionText(caption)],
          ),
        );

    Widget flatLinear({required double? value, required bool stop}) {
      // Real indeterminate indicator while motion is enabled. Reduced Motion
      // freezes the crate's representative quarter phase (0.25,
      // `indicators.rs:596-600`), mirroring the deterministic Rust snapshot.
      final bool indeterminate = value == null;
      final double? fraction = indeterminate
          ? (reducedMotion ? 0.25 : null)
          : value;
      return SizedBox(
        width: 180,
        height: 6,
        child: Stack(
          children: [
            Positioned.fill(
              child: ClipRRect(
                borderRadius: BorderRadius.circular(3),
                child: LinearProgressIndicator(
                  value: fraction,
                  minHeight: 6,
                  color: scheme.primary,
                  backgroundColor: scheme.secondaryContainer,
                ),
              ),
            ),
            if (stop && fraction != null)
              Positioned(
                right: 0,
                top: 1,
                child: Container(
                  width: 4,
                  height: 4,
                  decoration: BoxDecoration(
                    color: scheme.primary,
                    shape: BoxShape.circle,
                  ),
                ),
              ),
          ],
        ),
      );
    }

    Widget flatCircular({required double? value, required bool stop}) {
      // The SDK ring is drawn on a 32 dp box with a centred 4 dp stroke, so the
      // outermost edge spans the crate's 36 dp (16 dp radius + 2 dp stroke).
      final bool indeterminate = value == null;
      final double? fraction = indeterminate
          ? (reducedMotion ? _kBorderRingSweep : null)
          : value;
      Widget ring = CircularProgressIndicator(
        value: fraction,
        strokeWidth: 4,
        color: scheme.primary,
        constraints: const BoxConstraints.tightFor(width: 32, height: 32),
      );
      if (indeterminate && reducedMotion) {
        // The frozen snapshot reproduces the crate's left-open border ring
        // instead of the SDK's top start, preserving the reference capture.
        ring = Transform.rotate(angle: _kFlatRingGapRotation, child: ring);
      }
      return SizedBox(
        width: 56,
        height: 56,
        child: Stack(
          alignment: Alignment.center,
          clipBehavior: Clip.none,
          children: [
            ring,
            if (stop && fraction != null)
              Positioned(
                left: 26 + 18 * _cos(-_tau / 4 + _tau * fraction),
                // The dot sits on the ring's centreline (centre 28, radius 18),
                // matching the crate's arc end; the old `+30` offset pushed it
                // 4 dp below the arc.
                top: 26 + 18 * _sin(-_tau / 4 + _tau * fraction),
                width: 4,
                height: 4,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: scheme.primary,
                    shape: BoxShape.circle,
                  ),
                ),
              ),
          ],
        ),
      );
    }

    Widget wavyLinear({required double? value, required bool stop}) {
      return _WavyLinearProgress(
        value: value,
        color: scheme.primary,
        trackColor: scheme.secondaryContainer,
        showStop: stop,
        reducedMotion: reducedMotion,
      );
    }

    Widget wavyCircular({required double? value, required bool stop}) {
      return _WavyCircularProgress(
        value: value,
        color: scheme.primary,
        trackColor: scheme.secondaryContainer,
        showStop: stop,
        reducedMotion: reducedMotion,
      );
    }

    return _Section(
      title: 'Progress Indicators',
      children: [
        Transform.translate(
          offset: const Offset(0, -_sectionBodyLift),
          child: Wrap(
            spacing: 12,
            // 10 dp instead of the Rust 8 dp: the Inter caption box is 1 dp
            // shorter, which would tighten every run otherwise.
            runSpacing: 10,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              item('Linear determinate', flatLinear(value: 0.72, stop: true)),
              item(
                'Linear determinate · no stop',
                flatLinear(value: 0.72, stop: false),
              ),
              item(
                'Linear indeterminate',
                flatLinear(value: null, stop: false),
              ),
              item(
                'Linear wavy determinate',
                wavyLinear(value: 0.65, stop: true),
              ),
              item(
                'Linear wavy indeterminate',
                wavyLinear(value: null, stop: false),
              ),
              item(
                'Circular determinate',
                flatCircular(value: 0.64, stop: true),
                centered: true,
              ),
              item(
                'Circular determinate · no stop',
                flatCircular(value: 0.64, stop: false),
                centered: true,
              ),
              item(
                'Circular indeterminate',
                flatCircular(value: null, stop: false),
                centered: true,
              ),
              item(
                'Circular wavy determinate',
                wavyCircular(value: 0.5, stop: true),
                centered: true,
              ),
              item(
                'Circular wavy indeterminate',
                wavyCircular(value: null, stop: false),
                centered: true,
              ),
              item(
                'Circular four-color',
                _FourColorProgress(reducedMotion: reducedMotion),
                centered: true,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

/// Expressive wavy linear track drawn as a sampled sine wave.
///
/// Determinate tracks are static. Indeterminate tracks animate the fill phase
/// (1400 ms cycle, `indicators.rs:72`) and scroll the wave (1800 ms,
/// `indicators.rs:73-74`); Reduced Motion freezes the reference frame the Rust
/// gallery captures (every dot active, `examples/gallery/communication.rs:338`).
class _WavyLinearProgress extends StatefulWidget {
  const _WavyLinearProgress({
    required this.value,
    required this.color,
    required this.trackColor,
    this.showStop = false,
    required this.reducedMotion,
  });

  final double? value;
  final Color color;
  final Color trackColor;
  final bool showStop;
  final bool reducedMotion;

  static const double _width = 180;
  static const double _height = 24;
  static const double _amplitude = 3;

  @override
  State<_WavyLinearProgress> createState() => _WavyLinearProgressState();
}

class _WavyLinearProgressState extends State<_WavyLinearProgress>
    with SingleTickerProviderStateMixin {
  /// One wave cycle; the fill phase runs faster (1400 ms) inside it.
  static const Duration _cycle = Duration(milliseconds: 1800);
  static const double _fillCyclesPerWaveCycle = 1800 / 1400;

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: _cycle,
  );

  bool get _animate => widget.value == null && !widget.reducedMotion;

  @override
  void initState() {
    super.initState();
    if (_animate) {
      _controller.repeat();
    }
  }

  @override
  void didUpdateWidget(covariant _WavyLinearProgress oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_animate && !_controller.isAnimating) {
      _controller.repeat();
    } else if (!_animate && _controller.isAnimating) {
      _controller
        ..stop()
        ..value = 0;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final fraction = widget.value;
    return SizedBox(
      width: _WavyLinearProgress._width,
      height: _WavyLinearProgress._height,
      child: AnimatedBuilder(
        animation: _controller,
        builder: (context, child) {
          final fill = _animate
              ? (_controller.value * _fillCyclesPerWaveCycle) % 1.0
              : fraction;
          final wavePhase = _animate ? _controller.value : 0.0;
          return Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned.fill(
                child: CustomPaint(
                  painter: _WavyLinearPainter(
                    value: fill,
                    wavePhase: wavePhase,
                    color: widget.color,
                    trackColor: widget.trackColor,
                    amplitude: _WavyLinearProgress._amplitude,
                  ),
                ),
              ),
              if (widget.showStop && fraction != null)
                Positioned(
                  left: _WavyLinearProgress._width * fraction - 2.5,
                  top:
                      _WavyLinearProgress._height / 2 +
                      _WavyLinearProgress._amplitude *
                          _sin(fraction * _tau * 7.5) -
                      2.5,
                  child: Container(
                    width: 5,
                    height: 5,
                    decoration: BoxDecoration(
                      color: widget.color,
                      shape: BoxShape.circle,
                    ),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

class _WavyLinearPainter extends CustomPainter {
  const _WavyLinearPainter({
    required this.value,
    required this.wavePhase,
    required this.color,
    required this.trackColor,
    required this.amplitude,
  });

  /// Number of sampled dots in the sine track, matching the Rust gallery.
  static const int _dotCount = 45;
  static const double _dot = 4;
  static const double _wavelength = 24;

  final double? value;

  /// Normalised horizontal scroll of the sine wave in `0.0..1.0`.
  final double wavePhase;
  final Color color;
  final Color trackColor;
  final double amplitude;

  @override
  void paint(Canvas canvas, Size size) {
    final fraction = value;
    final activePaint = Paint()..color = color;
    final trackPaint = Paint()..color = trackColor;
    for (var index = 0; index < _dotCount; index++) {
      final t = index / (_dotCount - 1);
      final x = size.width * t;
      final angle = (t * size.width / _wavelength + wavePhase) * _tau;
      final y = size.height / 2 + amplitude * _sin(angle);
      final active = fraction == null || t <= fraction;
      canvas.drawCircle(
        Offset(x, y),
        _dot / 2,
        active ? activePaint : trackPaint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _WavyLinearPainter oldDelegate) {
    return oldDelegate.value != value ||
        oldDelegate.wavePhase != wavePhase ||
        oldDelegate.color != color ||
        oldDelegate.trackColor != trackColor ||
        oldDelegate.amplitude != amplitude;
  }
}

/// Expressive wavy circular ring drawn as a scalloped dot ring.
class _WavyCircularProgress extends StatefulWidget {
  const _WavyCircularProgress({
    required this.value,
    required this.color,
    required this.trackColor,
    this.showStop = false,
    required this.reducedMotion,
  });

  final double? value;
  final Color color;
  final Color trackColor;
  final bool showStop;
  final bool reducedMotion;

  @override
  State<_WavyCircularProgress> createState() => _WavyCircularProgressState();
}

class _WavyCircularProgressState extends State<_WavyCircularProgress>
    with SingleTickerProviderStateMixin {
  static const int _dotCount = 24;
  static const double _size = 56;
  static const double _center = _size / 2;
  static const double _radius = 20;
  static const double _amplitude = 3;
  static const double _dot = 4;

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1400),
  );

  bool get _animate => widget.value == null && !widget.reducedMotion;

  @override
  void initState() {
    super.initState();
    if (_animate) {
      _controller.repeat();
    }
  }

  @override
  void didUpdateWidget(covariant _WavyCircularProgress oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_animate && !_controller.isAnimating) {
      _controller.repeat();
    } else if (!_animate && _controller.isAnimating) {
      _controller
        ..stop()
        ..value = 0;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Widget _dotAt(double theta, Color color, double diameter) {
    final radius = _radius + _amplitude * _sin(theta * 5);
    return Positioned(
      left: _center + radius * _cos(theta) - diameter / 2,
      top: _center + radius * _sin(theta) - diameter / 2,
      width: diameter,
      height: diameter,
      child: DecoratedBox(
        decoration: BoxDecoration(color: color, shape: BoxShape.circle),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final value = widget.value;
    final activeCount = value == null ? 18 : (value * _dotCount).round();

    final ring = SizedBox(
      width: _size,
      height: _size,
      child: Stack(
        children: [
          for (var index = 0; index < _dotCount; index++)
            _dotAt(
              -_tau / 4 + _tau * index / _dotCount,
              index < activeCount ? widget.color : widget.trackColor,
              _dot,
            ),
          if (widget.showStop && value != null)
            Positioned(
              left: _center + _radius * _cos(-_tau / 4 + _tau * value) - 2,
              top: _center + _radius * _sin(-_tau / 4 + _tau * value) - 2,
              width: 4,
              height: 4,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: widget.color,
                  shape: BoxShape.circle,
                ),
              ),
            ),
        ],
      ),
    );

    if (_animate) {
      return RotationTransition(turns: _controller, child: ring);
    }
    return ring;
  }
}

/// Indeterminate circular indicator whose active colour walks the four-colour
/// Expressive palette, one step per quarter of the 1.8 s cycle.
///
/// Reduced Motion freezes the crate's representative quarter phase
/// (`indicators.rs:986`), which is the second colour (`primaryContainer`), and
/// paints the same 298° border footprint as the flat indeterminate ring.
class _FourColorProgress extends StatefulWidget {
  const _FourColorProgress({required this.reducedMotion});

  final bool reducedMotion;

  @override
  State<_FourColorProgress> createState() => _FourColorProgressState();
}

class _FourColorProgressState extends State<_FourColorProgress>
    with SingleTickerProviderStateMixin {
  static const Duration _cycle = Duration(milliseconds: 1800);

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: _cycle,
  );

  bool get _animate => !widget.reducedMotion;

  @override
  void initState() {
    super.initState();
    if (_animate) {
      _controller.repeat();
    }
  }

  @override
  void didUpdateWidget(covariant _FourColorProgress oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_animate && !_controller.isAnimating) {
      _controller.repeat();
    } else if (!_animate && _controller.isAnimating) {
      _controller
        ..stop()
        ..value = 0;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final List<Color> colors = <Color>[
      scheme.primary,
      scheme.primaryContainer,
      scheme.tertiary,
      scheme.tertiaryContainer,
    ];

    if (!_animate) {
      return SizedBox(
        width: 56,
        height: 56,
        child: Stack(
          alignment: Alignment.center,
          children: [
            Transform.rotate(
              angle: _kFlatRingGapRotation,
              child: CircularProgressIndicator(
                value: _kBorderRingSweep,
                strokeWidth: 4,
                color: colors[1],
                constraints: const BoxConstraints.tightFor(
                  width: 32,
                  height: 32,
                ),
              ),
            ),
          ],
        ),
      );
    }

    return SizedBox(
      width: 56,
      height: 56,
      child: Stack(
        alignment: Alignment.center,
        children: [
          AnimatedBuilder(
            animation: _controller,
            builder: (context, child) {
              final int index = (_controller.value * 4)
                  .floor()
                  .clamp(0, 3)
                  .toInt();
              return CircularProgressIndicator(
                strokeWidth: 4,
                color: colors[index],
                constraints: const BoxConstraints.tightFor(
                  width: 32,
                  height: 32,
                ),
              );
            },
          ),
        ],
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Loading indicator
// ---------------------------------------------------------------------------

class _LoadingIndicatorSection extends StatelessWidget {
  const _LoadingIndicatorSection({required this.reducedMotion});

  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget captionText(String text) => Padding(
      // 5 dp instead of the Rust 6 dp: the Inter caption glyph sits 1 dp lower
      // inside its line box, so the raster gap is identical.
      padding: const EdgeInsets.only(top: 5),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 11,
          height: 1.2,
          color: scheme.onSurfaceVariant,
        ),
      ),
    );

    Widget item(String caption, bool contained) {
      return SizedBox(
        width: 96,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 48,
              height: 48,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: contained ? scheme.primaryContainer : null,
                shape: BoxShape.circle,
              ),
              child: _LoadingArc(
                color: scheme.primary,
                reducedMotion: reducedMotion,
              ),
            ),
            captionText(caption),
          ],
        ),
      );
    }

    return _Section(
      title: 'Loading Indicator',
      children: [
        Transform.translate(
          offset: const Offset(0, -_sectionBodyLift),
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [item('Contained', true), item('Uncontained', false)],
          ),
        ),
        const _Subheading('Refresh indicators'),
        Wrap(
          spacing: 12,
          runSpacing: 8,
          children: [
            _refreshItem(context, 'Rest', _RefreshDemo.rest, reducedMotion),
            _refreshItem(
              context,
              'Pulled 0.6',
              _RefreshDemo.pulled,
              reducedMotion,
            ),
            _refreshItem(
              context,
              'Refreshing',
              _RefreshDemo.refreshing,
              reducedMotion,
            ),
          ],
        ),
      ],
    );
  }

  Widget _refreshItem(
    BuildContext context,
    String caption,
    _RefreshDemo demo,
    bool reducedMotion,
  ) {
    final scheme = Theme.of(context).colorScheme;
    return SizedBox(
      width: 96,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            width: 96,
            height: 56,
            child: Stack(
              alignment: Alignment.topCenter,
              clipBehavior: Clip.none,
              children: [
                Transform.translate(
                  // A held 60 % pull rests 16 dp above the leading edge
                  // (`position × displacement − indicator size`).
                  offset: Offset(0, demo == _RefreshDemo.pulled ? -16 : 0),
                  child: Opacity(
                    opacity: demo == _RefreshDemo.rest ? 0 : 1,
                    child: _RefreshSpinner(
                      demo: demo,
                      reducedMotion: reducedMotion,
                    ),
                  ),
                ),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.only(top: 5),
            child: Text(
              caption,
              style: TextStyle(
                fontSize: 11,
                height: 1.2,
                color: scheme.onSurfaceVariant,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// The three gallery refresh states.
enum _RefreshDemo { rest, pulled, refreshing }

/// The real `RefreshProgressIndicator` used inside Flutter's
/// `RefreshProgressIndicator`: a 40 dp surface at elevation 3 with a 2.5 dp
/// primary ring, matching `Md3RefreshIndicator::spawn`.
class _RefreshSpinner extends StatelessWidget {
  const _RefreshSpinner({required this.demo, required this.reducedMotion});

  final _RefreshDemo demo;
  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bool indeterminate =
        demo == _RefreshDemo.refreshing && !reducedMotion;
    return RefreshProgressIndicator(
      // The rest preview is painted transparent; a determinate zero value
      // keeps it from starting the indeterminate ticker.
      value: indeterminate
          ? null
          : demo == _RefreshDemo.pulled
          ? 0.6
          : (demo == _RefreshDemo.refreshing ? _kBorderRingSweep : 0.0),
      strokeWidth: 2.5,
      color: scheme.primary,
      backgroundColor: scheme.surface,
      elevation: 3,
      // The SDK lays the ring out on a 41 dp surface; the crate rounds that to
      // 40 dp. Zero margin removes the extra 4 dp safety inset and 8.5 dp of
      // inner padding leaves the crate's 24 dp ring.
      indicatorMargin: EdgeInsets.zero,
      indicatorPadding: const EdgeInsets.all(8.5),
    );
  }
}

/// Three-quarter loading ring from the Rust gallery: a 28 dp outer ring with a
/// 3.5 dp stroke whose bottom quarter stays open in the Reduced Motion capture.
///
/// The SDK indicator is laid out on a 24.5 dp box so the centred stroke paints
/// exactly the crate's 28 dp outer diameter. The frozen snapshot uses the
/// crate's measured 298° border footprint (270° plus corner bleed) and the
/// extra rotation centres its 62° gap on the bottom edge.
class _LoadingArc extends StatelessWidget {
  const _LoadingArc({required this.color, required this.reducedMotion});

  static const double _size = 28;
  static const double _stroke = 3.5;

  final Color color;
  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: _size,
      height: _size,
      child: Center(
        child: Transform.rotate(
          angle: _kLoadingGapRotation,
          child: CircularProgressIndicator(
            value: reducedMotion ? _kBorderRingSweep : null,
            strokeWidth: _stroke,
            color: color,
            constraints: const BoxConstraints.tightFor(
              width: _size - _stroke,
              height: _size - _stroke,
            ),
          ),
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Snackbar
// ---------------------------------------------------------------------------

class _SnackbarSection extends StatelessWidget {
  const _SnackbarSection({required this.reducedMotion});

  final bool reducedMotion;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    void acknowledge(String action) {
      ScaffoldMessenger.maybeOf(context)
          ?.showSnackBar(SnackBar(content: Text(action)));
    }

    Widget banner({
      required String message,
      required List<String> actions,
      bool leading = false,
      bool forceActionsBelow = false,
    }) {
      return MaterialBanner(
        content: Text(
          message,
          style: TextStyle(fontSize: 14, height: 1.25, color: scheme.onSurface),
        ),
        leading: leading
            ? Icon(Icons.info_outline, size: 24, color: scheme.onSurfaceVariant)
            : null,
        actions: <Widget>[
          for (final String action in actions)
            TextButton(
              style: TextButton.styleFrom(
                foregroundColor: scheme.primary,
                minimumSize: const Size(0, 40),
                padding: const EdgeInsets.symmetric(horizontal: 12),
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                textStyle: const TextStyle(
                  fontSize: 14,
                  height: 1.2,
                  fontWeight: FontWeight.w500,
                ),
              ),
              onPressed: () => acknowledge(action),
              child: Text(action),
            ),
        ],
        forceActionsBelow: forceActionsBelow,
        backgroundColor: scheme.surfaceContainerLow,
        dividerColor: scheme.outlineVariant,
        elevation: 1,
      );
    }

    return _Section(
      title: 'Snackbar',
      children: [
        _SnackbarPreview(
          caption: 'Fixed · no action',
          message: 'Draft saved',
          first: true,
          reducedMotion: reducedMotion,
        ),
        _SnackbarPreview(
          caption: 'Fixed · action',
          message: 'Draft saved',
          action: 'Undo',
          reducedMotion: reducedMotion,
        ),
        _SnackbarPreview(
          caption: 'Fixed · close icon',
          message: 'Draft saved',
          showCloseIcon: true,
          reducedMotion: reducedMotion,
        ),
        _SnackbarPreview(
          caption: 'Fixed · two-line',
          message:
              'Your draft was saved to the cloud and will sync on the next '
              'connection.',
          reducedMotion: reducedMotion,
        ),
        _SnackbarPreview(
          caption: 'Floating · action',
          message: 'Draft saved',
          action: 'Undo',
          behavior: SnackBarBehavior.floating,
          reducedMotion: reducedMotion,
        ),
        _SnackbarPreview(
          caption: 'Floating · action + close',
          message: 'Draft saved',
          action: 'Undo',
          showCloseIcon: true,
          behavior: SnackBarBehavior.floating,
          reducedMotion: reducedMotion,
        ),
        const _Subheading('Banners'),
        _PreviewCaption('One line · 1 action'),
        banner(message: 'You are offline', actions: const ['Retry']),
        _PreviewCaption('Two lines · leading icon'),
        banner(
          message:
              'Your draft is stored locally and will sync once you '
              'reconnect.',
          actions: const ['Dismiss'],
          leading: true,
        ),
        _PreviewCaption('Two actions'),
        banner(
          message: 'A new version is available.',
          actions: const ['Later', 'Update'],
        ),
        _PreviewCaption('One action · forced below'),
        banner(
          message: 'Your session expires in five minutes.',
          actions: const ['Stay signed in'],
          forceActionsBelow: true,
        ),
      ],
    );
  }
}

/// One snackbar preview with the real [SnackBar] widget and its M3 lifecycle.
///
/// The bar starts visible so the static section keeps its reference layout.
/// Tapping the bar starts the 4000 ms display timer; when it elapses the bar
/// animates out, rests for one second and animates back in. The action button
/// dismisses immediately. Reduced Motion collapses both transitions to zero.
class _SnackbarPreview extends StatefulWidget {
  const _SnackbarPreview({
    required this.caption,
    required this.message,
    this.action,
    this.showCloseIcon = false,
    this.behavior = SnackBarBehavior.fixed,
    this.first = false,
    required this.reducedMotion,
  });

  final String caption;
  final String message;
  final String? action;
  final bool showCloseIcon;
  final SnackBarBehavior behavior;
  final bool first;
  final bool reducedMotion;

  @override
  State<_SnackbarPreview> createState() => _SnackbarPreviewState();
}

class _SnackbarPreviewState extends State<_SnackbarPreview>
    with TickerProviderStateMixin {
  /// M3 snackbar display duration (`snack_bar.dart:31`).
  static const Duration _displayDuration = Duration(milliseconds: 4000);
  static const Duration _transitionDuration = Duration(milliseconds: 250);
  static const Duration _restDuration = Duration(milliseconds: 1000);

  late final AnimationController _visibility;
  late final AnimationController _dwell;
  bool _visible = true;
  bool _hiding = false;

  /// Whether the entry/exit height animation is running.
  ///
  /// The SDK clips each bar with a `ClipRect` so the height animation can
  /// shrink it. That clip would also cut the elevation shadow, so it is only
  /// enabled while the bar actually moves.
  bool _animating = false;

  @override
  void initState() {
    super.initState();
    _visibility = AnimationController(
      vsync: this,
      duration: widget.reducedMotion ? Duration.zero : _transitionDuration,
      value: 1,
    )..addStatusListener(_onVisibilityStatus);
    _dwell = AnimationController(vsync: this, duration: _displayDuration)
      ..addStatusListener(_onDwellStatus);
  }

  @override
  void didUpdateWidget(covariant _SnackbarPreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.reducedMotion != widget.reducedMotion) {
      _visibility.duration = widget.reducedMotion
          ? Duration.zero
          : _transitionDuration;
    }
  }

  @override
  void dispose() {
    _visibility
      ..removeStatusListener(_onVisibilityStatus)
      ..dispose();
    _dwell
      ..removeStatusListener(_onDwellStatus)
      ..dispose();
    super.dispose();
  }

  void _onDwellStatus(AnimationStatus status) {
    if (status != AnimationStatus.completed) {
      return;
    }
    if (_hiding) {
      _show();
    } else {
      _dismiss();
    }
  }

  void _onVisibilityStatus(AnimationStatus status) {
    if (status == AnimationStatus.completed && _animating) {
      setState(() => _animating = false);
      return;
    }
    if (status != AnimationStatus.dismissed || !_visible) {
      return;
    }
    setState(() {
      _visible = false;
      _hiding = true;
      _animating = false;
    });
    _dwell
      ..duration = _restDuration
      ..forward(from: 0);
  }

  /// Starts the display-duration countdown (tap on the bar).
  ///
  /// M3 snackbars that carry an action stay visible until the action (or a
  /// close affordance) dismisses them (`snack_bar.dart:303`, `persist = true`),
  /// so tapping an action snackbar must not start the 4000 ms timer.
  void _startDisplayTimer() {
    if (widget.action != null) {
      return;
    }
    if (!_visible || _hiding || _dwell.isAnimating) {
      return;
    }
    _dwell
      ..duration = _displayDuration
      ..forward(from: 0);
  }

  void _dismiss() {
    if (!_visible || _hiding) {
      return;
    }
    setState(() {
      _hiding = true;
      _animating = true;
    });
    _dwell.stop();
    _visibility.reverse();
  }

  void _show() {
    setState(() {
      _visible = true;
      _hiding = false;
      _animating = true;
    });
    _visibility.forward(from: 0);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bool floating = widget.behavior == SnackBarBehavior.floating;
    final double horizontalPadding = floating ? 16 : 24;
    final bool hasTrailing = widget.action != null || widget.showCloseIcon;
    // The crate insets floating bars by 15/5/15/10 dp. SnackBar already adds
    // that margin internally, but then the SnackBar render box still spans the
    // full row and only the inner Material shrinks. Carrying the horizontal
    // margin outside makes the box itself 30 dp narrower while the visible bar
    // keeps the same 15 dp inset; the vertical margin stays on the SnackBar so
    // its rect keeps the expected 63 dp height.
    final SnackBar snackBar = SnackBar(
      animation: _visibility,
      // One text line plus the 14 dp vertical padding is 46 dp; the
      // 20 dp minimum content box lifts every bar to the crate's
      // 48 dp without freezing the SDK exit animation (an outer
      // min-height would stop the height factor from shrinking).
      content: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 20),
        child: Text(
          widget.message,
          style: TextStyle(
            fontSize: 14,
            height: 1.3,
            color: scheme.onInverseSurface,
          ),
        ),
      ),
      action: widget.action == null
          ? null
          : SnackBarAction(label: widget.action!, onPressed: _dismiss),
      showCloseIcon: widget.showCloseIcon,
      behavior: widget.behavior,
      margin: floating ? const EdgeInsets.only(top: 5, bottom: 10) : null,
      dismissDirection: DismissDirection.none,
      // The SDK wraps every SnackBar in `ClipRect(clipBehavior:
      // widget.clipBehavior)` (`snack_bar.dart:899-902`) and clips
      // with hardEdge by default, which also cuts away the
      // Material elevation shadow. The clip is dropped at rest so
      // the level-3 shadow can paint into the section surface like
      // the crate (`feedback.rs:179-184`), and kept while the
      // height animation shrinks the bar.
      clipBehavior: _animating ? Clip.hardEdge : Clip.none,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(4)),
      ),
      elevation: 3,
      // Fixed bars use the crate's 24 dp content padding, floating
      // bars 16 dp (`feedback.rs`). A trailing action/close icon
      // removes the end padding; 4 dp vertical padding keeps the
      // shrink-wrapped 40 dp controls at the 48 dp bar height.
      padding: hasTrailing
          ? EdgeInsets.fromLTRB(horizontalPadding, 4, 0, 4)
          : EdgeInsets.symmetric(horizontal: horizontalPadding, vertical: 14),
      backgroundColor: scheme.inverseSurface,
    );
    final Widget framedSnackBar = floating
        ? Padding(
            padding: const EdgeInsets.symmetric(horizontal: 15),
            child: snackBar,
          )
        : snackBar;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _PreviewCaption(widget.caption, first: widget.first),
        if (_visible)
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            // Action snackbars are persistent: only the action (or a close
            // affordance) dismisses them, so they get no tap timer at all.
            onTap: widget.action == null ? _startDisplayTimer : null,
            child: HeroMode(
              enabled: false,
              child: Theme(
                // Keep the Rust bar's 48 dp height: the default padded tap
                // target would stretch the action row to 76 dp. The shadow
                // alpha is calibrated to the crate's `BoxShadow`: Skia's
                // level-3 profile is much steeper than the crate's (which
                // peaks at 17/255 below the bar and fades over ~19 rows), so
                // 0x4A (29 % opacity) reproduces the 224..231 core while
                // keeping the real Material shadow and its extent.
                data: Theme.of(context).copyWith(
                  materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  colorScheme: scheme.copyWith(shadow: const Color(0x4A000000)),
                ),
                // The crate gives the snackbar a 4 dp radius and M3 elevation
                // level 3 (`feedback.rs:179-184`). The shape and margins live
                // on the SnackBar built above.
                child: framedSnackBar,
              ),
            ),
          ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Tooltips
// ---------------------------------------------------------------------------

class _TooltipsSection extends StatelessWidget {
  const _TooltipsSection();

  /// M3 mouse hover delay for tooltips.
  static const Duration _wait = Duration(milliseconds: 500);

  /// Matches the SDK defaults so the overlay lifecycle is observable.
  static const Duration _showDuration = Duration(milliseconds: 1500);
  static const Duration _exitDuration = Duration(milliseconds: 100);

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    Widget tooltip(String message, Widget child) {
      return Tooltip(
        message: message,
        waitDuration: _wait,
        showDuration: _showDuration,
        exitDuration: _exitDuration,
        triggerMode: TooltipTriggerMode.longPress,
        child: child,
      );
    }

    Widget plain(String text) {
      return Align(
        alignment: AlignmentDirectional.centerStart,
        child: tooltip(
          text,
          Container(
            constraints: const BoxConstraints(maxWidth: 280),
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
            decoration: BoxDecoration(
              color: scheme.inverseSurface,
              borderRadius: BorderRadius.circular(4),
            ),
            child: Text(
              text,
              style: TextStyle(
                fontSize: 12,
                height: 1.25,
                color: scheme.onInverseSurface,
              ),
            ),
          ),
        ),
      );
    }

    Widget rich({
      String? title,
      required String supporting,
      List<String> actions = const [],
    }) {
      return Align(
        alignment: AlignmentDirectional.centerStart,
        child: tooltip(
          supporting,
          Container(
            constraints: const BoxConstraints(maxWidth: 280),
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: scheme.surfaceContainer,
              borderRadius: BorderRadius.circular(12),
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (title != null) ...[
                  Text(
                    title,
                    style: TextStyle(
                      fontSize: 14,
                      height: 1.2,
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 4),
                ],
                Text(
                  supporting,
                  style: TextStyle(
                    fontSize: 14,
                    height: 1.2,
                    color: scheme.onSurfaceVariant,
                  ),
                ),
                for (final action in actions) ...[
                  const SizedBox(height: 4),
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: TextButton(
                      style: TextButton.styleFrom(
                        foregroundColor: scheme.primary,
                        minimumSize: const Size(0, 40),
                        padding: const EdgeInsets.symmetric(horizontal: 8),
                        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                        textStyle: const TextStyle(
                          fontSize: 14,
                          height: 1.2,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      onPressed: () =>
                          ScaffoldMessenger.maybeOf(context)
                              ?.showSnackBar(SnackBar(content: Text(action))),
                      child: Text(action),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      );
    }

    return _Section(
      title: 'Tooltips',
      children: [
        _PreviewCaption('Plain', first: true),
        plain('Plain tooltip'),
        _PreviewCaption('Rich'),
        rich(title: 'Rich tooltip', supporting: 'Heading and supporting text.'),
        _PreviewCaption('Rich without title'),
        rich(supporting: 'Rich tooltip without a heading.'),
        _PreviewCaption('Rich with actions'),
        rich(
          title: 'With actions',
          supporting: 'Up to two actions.',
          actions: const ['Learn more', 'Dismiss'],
        ),
      ],
    );
  }
}
