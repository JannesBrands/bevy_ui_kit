part of '../main.dart';

/// Containment category: cards, dialogs, sheets, lists, carousels and dividers.
///
/// The section below mirrors the Rust gallery file
/// `rust/crates/bevy_ui_material/examples/gallery/containment.rs` one-to-one.
/// All private widgets are prefixed with `_Containment` because every section
/// file is a part of the same library.
///
/// The Wave 6 containment widgets are covered as well: expansion tiles
/// (collapsed, initially expanded, with a leading slot and subtitle, disabled),
/// data tables (headings, a numeric column, a sort indicator and a selected
/// row) and steppers (vertical and horizontal, with the indexed, editing,
/// complete, error and disabled step states).
class _ContainmentSection extends StatelessWidget {
  const _ContainmentSection();

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Containment',
      children: _containmentSpaced([
        const _ContainmentGroupHeading(
          'Cards',
          topPadding: 8 - _containmentSectionTitleOffset,
        ),
        const _ContainmentMediaCard(
          variant: _ContainmentCardVariant.elevated,
          mediaToken: _ContainmentColorToken.primaryContainer,
          onMediaToken: _ContainmentColorToken.onPrimaryContainer,
          title: 'Elevated card',
          supporting: 'A themed surface that inherits ThemeContext::Card.',
        ),
        const _ContainmentMediaCard(
          variant: _ContainmentCardVariant.filled,
          mediaToken: _ContainmentColorToken.secondaryContainer,
          onMediaToken: _ContainmentColorToken.onSecondaryContainer,
          title: 'Filled card',
          supporting: 'Surface container highest without a shadow.',
        ),
        const _ContainmentMediaCard(
          variant: _ContainmentCardVariant.outlined,
          mediaToken: _ContainmentColorToken.tertiaryContainer,
          onMediaToken: _ContainmentColorToken.onTertiaryContainer,
          title: 'Outlined card',
          supporting: 'Transparent interior with an outline variant border.',
        ),
        const _ContainmentCard(
          title: 'Interactive card',
          supporting: 'Ripple and hover feedback.',
          interactive: true,
        ),
        const _ContainmentCard(
          title: 'Disabled card',
          supporting: 'Unavailable state.',
          disabled: true,
        ),
        const _ContainmentGroupHeading('Dialogs'),
        const _ContainmentDialogStage(
          title: 'Basic dialog',
          supporting: 'A decision surface above a scrim.',
        ),
        const _ContainmentDialogStage(
          title: 'Dialog with icon',
          supporting: 'An icon introduces the subject.',
          showIcon: true,
        ),
        const _ContainmentDialogStage(
          title: 'Full-screen dialog',
          supporting: 'Fills the viewport edge to edge.',
          fullScreen: true,
        ),
        const _ContainmentGroupHeading('Bottom sheets'),
        const _ContainmentBottomSheetStage(title: 'Standard bottom sheet'),
        const _ContainmentBottomSheetStage(
          title: 'Modal bottom sheet',
          modal: true,
        ),
        const _ContainmentGroupHeading('Side sheets'),
        const _ContainmentSideSheetStage(title: 'Standard side sheet'),
        const _ContainmentSideSheetStage(
          title: 'Modal side sheet',
          modal: true,
        ),
        const _ContainmentGroupHeading('Lists'),
        const _ContainmentList(),
        const _ContainmentGroupHeading('Carousel'),
        const _ContainmentCarouselLabel('Multi-browse'),
        const _ContainmentCarouselStage(
          fraction: 0.4,
          semanticsLabel: 'Multi-browse',
        ),
        const _ContainmentCarouselLabel('Uncontained'),
        const _ContainmentCarouselStage(
          fraction: 0.8,
          semanticsLabel: 'Uncontained',
        ),
        const _ContainmentCarouselLabel('Hero'),
        const _ContainmentCarouselStage(fraction: 0.85, semanticsLabel: 'Hero'),
        const _ContainmentCarouselLabel('Full-screen'),
        const _ContainmentCarouselStage(
          fraction: 1,
          semanticsLabel: 'Full-screen',
        ),
        const _ContainmentGroupHeading('Dividers'),
        const _ContainmentSubLabel('Full-width divider'),
        const _ContainmentDivider(),
        const _ContainmentSubLabel('Inset divider'),
        const _ContainmentDivider(inset: true),
        const _ContainmentGroupHeading('Expansion tiles'),
        const _ContainmentExpansionTiles(),
        const _ContainmentGroupHeading('Data table'),
        const _ContainmentDataTable(),
        const _ContainmentGroupHeading('Stepper'),
        const _ContainmentSubLabel('Vertical stepper'),
        const _ContainmentStepper(axis: Axis.vertical),
        const _ContainmentSubLabel('Horizontal stepper'),
        const _ContainmentStepper(axis: Axis.horizontal),
      ]),
    );
  }
}

/// Inserts the Rust section body's 10 dp row gap between every child.
List<Widget> _containmentSpaced(List<Widget> children) {
  final spaced = <Widget>[];
  for (final child in children) {
    if (spaced.isNotEmpty) {
      spaced.add(const SizedBox(height: 10));
    }
    spaced.add(child);
  }
  return spaced;
}

/// Line box (dp) of a themed text node, mirroring the crate's type scale.
///
/// `bevy_ui_material` binds every text spawned through `spawn_themed_text`
/// to a `ThemeTypography` token, and the crate resolves that token to the M3
/// spec line height (`TypeScaleToken::style().line_height_sp`) — not to a
/// `size * 1.2` multiple:
///
/// | token                        | size / line |
/// |------------------------------|-------------|
/// | `titleMedium` / `bodyLarge`  | 16 / 24     |
/// | `bodyMedium` / `labelLarge`  | 14 / 20     |
/// | `labelMedium`                | 12 / 16     |
/// | `headlineSmall`              | 24 / 32     |
///
/// The gallery used to snap these to `ceil(size * 1.2)` (20/17/15/29), which
/// made every card 7 dp, every carousel and divider label 1 dp and each
/// dialog surface 6 dp shorter than the Rust capture. Those deltas summed to
/// the Wave 5 43 px / 25.3 % section height diff.
double _containmentThemedLineHeight(double fontSize) => switch (fontSize) {
  16.0 => 24,
  14.0 => 20,
  12.0 => 16,
  24.0 => 32,
  _ => fontSize * 1.2,
};

/// Themed line-height ratio for a `TextStyle`.
double _containmentLineHeight(double fontSize) =>
    _containmentThemedLineHeight(fontSize) / fontSize;

/// Line-height ratio of the plain, unthemed group headings.
///
/// The Rust gallery spawns those with a bare `TextFont` and no
/// `ThemeTypography`, so they keep the renderer's 1.2 line box, which Bevy
/// snaps to 20 dp for the 16 sp label.
const double _containmentHeadingLineHeight = 20 / 16;

/// One-time vertical difference of the shared `_Section` title: Flutter lays
/// the 20 sp title out on 28.57 dp (`20 * 20 / 14`), Bevy on 24 dp
/// (`20 * 1.2`). The first group heading absorbs the offset so the whole body
/// below starts on the same row as the Rust reference.
const double _containmentSectionTitleOffset = 20 * (20 / 14 - 1.2);

/// 16 sp group heading in the on-surface role.
class _ContainmentGroupHeading extends StatelessWidget {
  const _ContainmentGroupHeading(this.text, {this.topPadding = 8});

  final String text;
  final double topPadding;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: EdgeInsets.only(top: topPadding),
      child: Text(
        text,
        style: TextStyle(
          fontSize: 16,
          height: _containmentHeadingLineHeight,
          fontWeight: FontWeight.w500,
          color: scheme.onSurface,
        ),
      ),
    );
  }
}

/// 12 sp label in the on-surface-variant role.
class _ContainmentSubLabel extends StatelessWidget {
  const _ContainmentSubLabel(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Text(
      text,
      style: TextStyle(
        fontSize: 12,
        height: _containmentLineHeight(12),
        fontWeight: FontWeight.w500,
        color: scheme.onSurfaceVariant,
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

/// Baseline button metrics shared with the Rust gallery.
///
/// The Rust `action_node` always reserves the 48 dp touch target, so the
/// baseline action buttons render 48 dp high with 24 dp horizontal padding.
const ButtonStyle _containmentBaselineButtonStyle = ButtonStyle(
  minimumSize: WidgetStatePropertyAll<Size>(Size(64, 48)),
  padding: WidgetStatePropertyAll<EdgeInsetsGeometry>(
    EdgeInsets.symmetric(horizontal: 24),
  ),
  // Keep the 48 dp height on desktop, where the default density is compact.
  visualDensity: VisualDensity.standard,
);

/// Dialog action metrics: the Rust gallery uses `Md3ButtonSize::Small`
/// (20 dp horizontal padding, label-medium type).
ButtonStyle _containmentSmallButtonStyle(BuildContext context) {
  return ButtonStyle(
    minimumSize: const WidgetStatePropertyAll<Size>(Size(48, 48)),
    padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
      EdgeInsets.symmetric(horizontal: 20),
    ),
    // Label medium keeps the Inter family from the gallery text theme.
    textStyle: WidgetStatePropertyAll<TextStyle>(
      Theme.of(context).textTheme.labelMedium!,
    ),
    // Keep the 48 dp height on desktop, where the default density is compact.
    visualDensity: VisualDensity.standard,
  );
}

/// Scrim opacity that matches the Rust gallery's rendered stage pixels.
///
/// The crate asks for a 32 % black scrim, but Bevy blends it in linear colour
/// space; the resulting sRGB pixel is the same as an 0.158 alpha over the
/// stage surface. Flutter blends in sRGB, so the raw 0.32 renders far darker
/// than the reference capture.
const double _containmentScrimAlpha = 0.158;

/// M3 disabled-container opacity, mirrored from the crate's
/// `StateLayerTokens::DISABLED_CONTAINER` (`foundations/state_layer.rs`).
const double _containmentDisabledContainerOpacity = 0.12;

/// M3 disabled-content opacity, mirrored from the crate's
/// `StateLayerTokens::DISABLED_CONTENT` (`foundations/state_layer.rs`).
const double _containmentDisabledContentOpacity = 0.38;

/// Opaque disabled container: M3's 12 % `onSurface` composited in linear light
/// over [background], which is how Bevy renders it.
///
/// Flutter blends `Color` in sRGB, so the raw 0.12 alpha lands ~13/255 darker
/// than the Rust capture (`(215,219,210)` instead of `(228,232,222)`). The
/// shared `_linearBlend` helper of the text-input section converts the same M3
/// token through the sRGB transfer function, exactly like the scrim above.
Color _containmentDisabledContainer(ColorScheme scheme, Color background) =>
    _linearBlend(
      scheme.onSurface,
      background,
      _containmentDisabledContainerOpacity,
    );

/// Opaque disabled content: M3's 38 % `onSurface` composited in linear light
/// over the disabled container (Bevy's blend, not Flutter's sRGB one).
///
/// The crate dims *every* disabled role with the same `onSurface` token
/// (`Md3Card::spawn` and `Md3ListItem::spawn` both pass `disabled_content`),
/// so the headline, the supporting line and the leading/trailing slots all use
/// this one tone.
Color _containmentDisabledInk(ColorScheme scheme, Color background) =>
    _linearBlend(
      scheme.onSurface,
      background,
      _containmentDisabledContentOpacity,
    );

enum _ContainmentCardVariant { elevated, filled, outlined }

/// A card with the Material 3 media / text / action slots.
class _ContainmentMediaCard extends StatelessWidget {
  const _ContainmentMediaCard({
    required this.variant,
    required this.title,
    required this.supporting,
    required this.mediaToken,
    required this.onMediaToken,
  });

  final _ContainmentCardVariant variant;
  final String title;
  final String supporting;
  final _ContainmentColorToken mediaToken;
  final _ContainmentColorToken onMediaToken;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final media = _containmentTokenColor(scheme, mediaToken);
    final onMedia = _containmentTokenColor(scheme, onMediaToken);

    final content = Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            height: 72,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: media,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Text(
              'Media',
              style: TextStyle(
                fontSize: 14,
                height: _containmentLineHeight(14),
                fontWeight: FontWeight.w500,
                color: onMedia,
              ),
            ),
          ),
          const SizedBox(height: 12),
          Text(
            title,
            style: TextStyle(
              fontSize: 16,
              height: _containmentLineHeight(16),
              fontWeight: FontWeight.w500,
              color: scheme.onSurface,
            ),
          ),
          const SizedBox(height: 12),
          Text(
            supporting,
            style: TextStyle(
              fontSize: 14,
              height: _containmentLineHeight(14),
              color: scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 12),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              TextButton(
                onPressed: () {},
                style: _containmentBaselineButtonStyle,
                child: const Text('Action'),
              ),
              const SizedBox(width: 8),
              FilledButton(
                onPressed: () {},
                style: _containmentBaselineButtonStyle,
                child: const Text('Save'),
              ),
            ],
          ),
        ],
      ),
    );

    return switch (variant) {
      _ContainmentCardVariant.elevated => Card(
        clipBehavior: Clip.antiAlias,
        child: content,
      ),
      _ContainmentCardVariant.filled => Card.filled(
        clipBehavior: Clip.antiAlias,
        child: content,
      ),
      _ContainmentCardVariant.outlined => Card.outlined(
        // `ThemeContext::Card` raises the outlined card's base `Surface`
        // token to the card tier (`SurfaceContainerHigh`).
        color: scheme.surfaceContainerHigh,
        clipBehavior: Clip.antiAlias,
        child: content,
      ),
    };
  }
}

enum _ContainmentColorToken {
  primaryContainer,
  onPrimaryContainer,
  secondaryContainer,
  onSecondaryContainer,
  tertiaryContainer,
  onTertiaryContainer,
}

Color _containmentTokenColor(ColorScheme scheme, _ContainmentColorToken token) {
  return switch (token) {
    _ContainmentColorToken.primaryContainer => scheme.primaryContainer,
    _ContainmentColorToken.onPrimaryContainer => scheme.onPrimaryContainer,
    _ContainmentColorToken.secondaryContainer => scheme.secondaryContainer,
    _ContainmentColorToken.onSecondaryContainer => scheme.onSecondaryContainer,
    _ContainmentColorToken.tertiaryContainer => scheme.tertiaryContainer,
    _ContainmentColorToken.onTertiaryContainer => scheme.onTertiaryContainer,
  };
}

/// A plain card with only the title and supporting text slots.
///
/// `interactive` cards are real `InkWell` targets: a tap toggles the M3
/// selected state layer so activation is observable. `disabled` cards use the
/// M3 disabled container/label tones and a disabled `InkWell`, which is where
/// the framework's `WidgetState.disabled` branch lives.
class _ContainmentCard extends StatefulWidget {
  const _ContainmentCard({
    required this.title,
    required this.supporting,
    this.interactive = false,
    this.disabled = false,
  }) : assert(!(interactive && disabled));

  final String title;
  final String supporting;
  final bool interactive;
  final bool disabled;

  @override
  State<_ContainmentCard> createState() => _ContainmentCardState();
}

class _ContainmentCardState extends State<_ContainmentCard> {
  bool _selected = false;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // A disabled card sits on the section surface; its container and both text
    // roles composite in linear light in the Rust capture.
    final disabledContainer = widget.disabled
        ? _containmentDisabledContainer(scheme, scheme.surfaceContainerLow)
        : null;
    // Disabled labels keep their semantic role and take the crate's 38 %
    // content opacity (`Md3InteractionState::content_alpha`); the crate dims
    // the headline *and* the supporting line with the same `onSurface` token.
    final titleColor = disabledContainer == null
        ? scheme.onSurface
        : _containmentDisabledInk(scheme, disabledContainer);
    final supportingColor = disabledContainer == null
        ? scheme.onSurfaceVariant
        : _containmentDisabledInk(scheme, disabledContainer);

    final body = Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            widget.title,
            style: TextStyle(
              fontSize: 16,
              height: _containmentLineHeight(16),
              fontWeight: FontWeight.w500,
              color: titleColor,
            ),
          ),
          const SizedBox(height: 12),
          Text(
            widget.supporting,
            style: TextStyle(
              fontSize: 14,
              height: _containmentLineHeight(14),
              color: supportingColor,
            ),
          ),
        ],
      ),
    );

    final Color? cardColor;
    if (widget.disabled) {
      // M3 disabled cards paint the on-surface container at 12 %
      // (`Md3InteractionState::container_alpha`); the opaque tone is Bevy's
      // linear-light composite over the section surface.
      cardColor = disabledContainer;
    } else if (widget.interactive && _selected) {
      // M3 selected state layer: primary at 8 % over the card container.
      cardColor = Color.alphaBlend(
        scheme.primary.withValues(alpha: 0.08),
        scheme.surfaceContainerLow,
      );
    } else {
      cardColor = null;
    }

    return Card(
      color: cardColor,
      elevation: widget.disabled ? 0 : null,
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        // A null `onTap` is the framework's disabled InkWell: it publishes
        // `WidgetState.disabled`, never hovers, never splashes and never takes
        // focus (`ink_well.dart:960-965`, `1374-1396`).
        onTap: widget.disabled || !widget.interactive
            ? null
            : () => setState(() => _selected = !_selected),
        child: body,
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

class _ContainmentDialogStage extends StatefulWidget {
  const _ContainmentDialogStage({
    required this.title,
    required this.supporting,
    this.showIcon = false,
    this.fullScreen = false,
  });

  final String title;
  final String supporting;
  final bool showIcon;
  final bool fullScreen;

  @override
  State<_ContainmentDialogStage> createState() =>
      _ContainmentDialogStageState();
}

/// A real `Dialog` preview inside a fixed-size stage.
///
/// The scrim is a framework `ModalBarrier` (tap-to-dismiss), the surface is a
/// real `Dialog` / `Dialog.fullscreen`, and the actions are real
/// `TextButton`/`FilledButton`s that close the preview. A nested `FocusScope`
/// with `TraversalEdgeBehavior.closedLoop` keeps keyboard traversal inside the
/// open dialog, which is the focus trap a modal route normally provides.
class _ContainmentDialogStageState extends State<_ContainmentDialogStage> {
  late final FocusScopeNode _dialogScope = FocusScopeNode(
    debugLabel: 'Containment dialog ${widget.title}',
    traversalEdgeBehavior: TraversalEdgeBehavior.closedLoop,
  );
  bool _open = true;

  @override
  void dispose() {
    _dialogScope.dispose();
    super.dispose();
  }

  void _dismiss() {
    if (_open) {
      setState(() => _open = false);
    }
  }

  void _show() {
    if (!_open) {
      setState(() => _open = true);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final busy = <Widget>[];
    if (_open) {
      if (!widget.fullScreen) {
        busy.add(
          ModalBarrier(
            dismissible: true,
            onDismiss: _dismiss,
            color: scheme.scrim.withValues(alpha: _containmentScrimAlpha),
            semanticsLabel: 'Dismiss ${widget.title}',
          ),
        );
      }
      final surface = _ContainmentDialogSurface(
        title: widget.title,
        supporting: widget.supporting,
        showIcon: widget.showIcon,
        fullScreen: widget.fullScreen,
        onAction: _dismiss,
      );
      busy.add(
        FocusScope(
          node: _dialogScope,
          child: widget.fullScreen
              ? surface
              : LayoutBuilder(
                  builder: (context, constraints) {
                    // Rust fixes the basic dialog at 560 dp and clamps it to
                    // 92 % of the stage width. `OverflowBox` lets the icon
                    // dialog (252 dp) overhang the 240 dp stage by 6 dp at top
                    // and bottom exactly like the clipped Bevy preview.
                    final width = (constraints.maxWidth * 0.92).clamp(
                      0.0,
                      560.0,
                    );
                    return OverflowBox(
                      minWidth: width,
                      maxWidth: width,
                      minHeight: 0,
                      maxHeight: double.infinity,
                      child: surface,
                    );
                  },
                ),
        ),
      );
    } else {
      busy.add(
        Center(
          child: TextButton(
            onPressed: _show,
            style: _containmentBaselineButtonStyle,
            child: Text('Open ${widget.title}'),
          ),
        ),
      );
    }

    return _ContainmentEscapeDismiss(
      open: _open,
      onDismiss: _dismiss,
      child: _ContainmentStage(
        key: ValueKey('containment-dialog-${widget.title}'),
        height: 240,
        child: Stack(fit: StackFit.expand, children: busy),
      ),
    );
  }
}

class _ContainmentDialogSurface extends StatefulWidget {
  const _ContainmentDialogSurface({
    required this.title,
    required this.supporting,
    required this.showIcon,
    required this.fullScreen,
    required this.onAction,
  });

  final String title;
  final String supporting;
  final bool showIcon;
  final bool fullScreen;
  final VoidCallback onAction;

  @override
  State<_ContainmentDialogSurface> createState() =>
      _ContainmentDialogSurfaceState();
}

class _ContainmentDialogSurfaceState extends State<_ContainmentDialogSurface> {
  // The M3 focus indicator belongs to the primary action. In the Rust preview
  // that action is the focused one, so the Flutter preview autofocuses it and
  // paints the 3 dp ring only while the state is real.
  final FocusNode _cancelFocus = FocusNode(debugLabel: 'Dialog cancel');
  final FocusNode _primaryFocus = FocusNode(debugLabel: 'Dialog primary');
  final WidgetStatesController _primaryStates = WidgetStatesController();

  @override
  void dispose() {
    _cancelFocus.dispose();
    _primaryFocus.dispose();
    _primaryStates.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final cancelLabel = widget.fullScreen ? 'Close' : 'Cancel';
    final confirmLabel = widget.fullScreen ? 'Save' : 'Confirm';
    final actionStyle = _containmentSmallButtonStyle(context);

    final content = Padding(
      padding: const EdgeInsets.all(24),
      child: Column(
        mainAxisSize: widget.fullScreen ? MainAxisSize.max : MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.showIcon) ...[
            Align(
              alignment: Alignment.centerLeft,
              child: SizedBox(
                // The Rust `Md3IconButton` defaults to the medium tier: a
                // 56 dp high, 48 dp wide hit target. The dialog then grows to
                // 252 dp and overhangs the 240 dp stage by 6 dp at the top and
                // bottom, exactly like the clipped Bevy preview.
                width: 48,
                height: 56,
                child: Center(
                  child: Icon(
                    // The crate's `Md3IconId::Info` glyph is the outlined
                    // information circle (`core/assets.rs`), not the filled
                    // `Icons.info`.
                    Icons.info_outline,
                    size: 24,
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 16),
          ],
          Text(
            widget.title,
            style: TextStyle(
              fontSize: 24,
              height: _containmentLineHeight(24),
              color: scheme.onSurface,
            ),
          ),
          const SizedBox(height: 16),
          Text(
            widget.supporting,
            style: TextStyle(
              fontSize: 14,
              height: _containmentLineHeight(14),
              color: scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(height: 16),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              TextButton(
                onPressed: widget.onAction,
                focusNode: _cancelFocus,
                style: actionStyle,
                child: Text(cancelLabel),
              ),
              const SizedBox(width: 8),
              _primaryAction(scheme, actionStyle, confirmLabel),
            ],
          ),
        ],
      ),
    );

    if (widget.fullScreen) {
      return Dialog.fullscreen(
        // `ThemeContext::Dialog` raises the full-screen surface token to the
        // dialog tier (`SurfaceContainerHighest`).
        backgroundColor: scheme.surfaceContainerHighest,
        child: content,
      );
    }
    return Dialog(
      // `ThemeContext::Dialog` raises the surface token to the dialog tier.
      backgroundColor: scheme.surfaceContainerHigh,
      // The Rust preview is flat (Bevy paints no box shadow); the real
      // Dialog's tonal elevation is suppressed so the pixels stay identical.
      elevation: 0,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(28)),
      insetPadding: EdgeInsets.zero,
      child: content,
    );
  }

  /// The primary action, with the M3 focus indicator ring in the full-screen
  /// preview.
  ///
  /// The ring is painted only while the button really owns focus. Rust's
  /// focused button shows the ring without a focus state layer, so the focused
  /// overlay is suppressed (hover and press overlays keep their M3 defaults).
  Widget _primaryAction(
    ColorScheme scheme,
    ButtonStyle actionStyle,
    String label,
  ) {
    final button = FilledButton(
      onPressed: widget.onAction,
      focusNode: _primaryFocus,
      statesController: _primaryStates,
      autofocus: widget.fullScreen,
      style: actionStyle.copyWith(
        overlayColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.focused) &&
              !states.contains(WidgetState.pressed) &&
              !states.contains(WidgetState.hovered)) {
            return Colors.transparent;
          }
          if (states.contains(WidgetState.pressed)) {
            return scheme.onPrimary.withValues(alpha: 0.1);
          }
          if (states.contains(WidgetState.hovered)) {
            return scheme.onPrimary.withValues(alpha: 0.08);
          }
          return null;
        }),
      ),
      child: Text(label),
    );

    if (!widget.fullScreen) {
      return button;
    }

    return ValueListenableBuilder<Set<WidgetState>>(
      valueListenable: _primaryStates,
      builder: (context, states, child) {
        return Stack(
          clipBehavior: Clip.none,
          children: [
            // The M3 focus indicator: a 3 dp secondary ring, 2 dp offset from
            // the pill. It is painted outside the node, so the pill keeps the
            // normal action metrics.
            if (states.contains(WidgetState.focused))
              Positioned(
                left: -5,
                top: -5,
                right: -5,
                bottom: -5,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(29),
                    border: Border.all(color: scheme.secondary, width: 3),
                  ),
                ),
              ),
            child!,
          ],
        );
      },
      child: button,
    );
  }
}

// ---------------------------------------------------------------------------
// Bottom sheets
// ---------------------------------------------------------------------------

/// A real `BottomSheet` preview docked to the bottom-leading stage edge.
///
/// `BottomSheet` owns the M3 surface, the drag gesture and the close
/// threshold (`bottom_sheet.dart:241-330`). The animation controller drives a
/// `SlideTransition`, so dragging translates the sheet and a dismissed sheet
/// slides out before it is removed. The compact handle in the builder keeps the
/// Rust preview's 100 dp sheet and 32x4 handle geometry; the default
/// `showDragHandle` layout would reserve 48 dp above the content.
class _ContainmentBottomSheetStage extends StatefulWidget {
  const _ContainmentBottomSheetStage({required this.title, this.modal = false});

  final String title;
  final bool modal;

  @override
  State<_ContainmentBottomSheetStage> createState() =>
      _ContainmentBottomSheetStageState();
}

class _ContainmentBottomSheetStageState
    extends State<_ContainmentBottomSheetStage>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller =
      BottomSheet.createAnimationController(this);
  bool _open = true;

  @override
  void initState() {
    super.initState();
    _controller.value = 1;
    _controller.addStatusListener(_handleStatus);
  }

  void _handleStatus(AnimationStatus status) {
    if (status == AnimationStatus.dismissed && _open) {
      setState(() => _open = false);
    }
  }

  void _dismiss() {
    if (_open && _controller.status != AnimationStatus.reverse) {
      _controller.reverse();
    }
  }

  void _show() {
    if (!_open) {
      setState(() => _open = true);
      _controller.forward(from: 0);
    }
  }

  @override
  void dispose() {
    _controller.removeStatusListener(_handleStatus);
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return _ContainmentEscapeDismiss(
      open: _open,
      onDismiss: _dismiss,
      focusable: true,
      debugLabel: 'Containment bottom sheet ${widget.title}',
      child: _ContainmentStage(
        key: ValueKey('containment-bottom-sheet-${widget.title}'),
        height: 200,
        child: LayoutBuilder(
          builder: (context, constraints) {
            final sheetWidth = constraints.maxWidth < 640
                ? constraints.maxWidth
                : 640.0;
            return Stack(
              fit: StackFit.expand,
              children: [
                if (widget.modal && _open)
                  ModalBarrier(
                    dismissible: true,
                    onDismiss: _dismiss,
                    color: scheme.scrim.withValues(
                      alpha: _containmentScrimAlpha,
                    ),
                    semanticsLabel: 'Dismiss ${widget.title}',
                  ),
                if (_open)
                  Align(
                    // The Rust sheet is docked to the leading stage edge and
                    // spans its 640 dp maximum width instead of being centred.
                    alignment: Alignment.bottomLeft,
                    child: SizedBox(
                      width: sheetWidth,
                      child: SlideTransition(
                        position:
                            Tween<Offset>(
                              begin: const Offset(0, 1),
                              end: Offset.zero,
                            ).animate(
                              CurvedAnimation(
                                parent: _controller,
                                curve: Curves.easeOutCubic,
                                reverseCurve: Curves.easeInCubic,
                              ),
                            ),
                        child: BottomSheet(
                          animationController: _controller,
                          enableDrag: true,
                          showDragHandle: false,
                          backgroundColor: scheme.surfaceContainerLow,
                          shape: const RoundedRectangleBorder(
                            borderRadius: BorderRadius.vertical(
                              top: Radius.circular(28),
                            ),
                          ),
                          elevation: 1,
                          onClosing: _dismiss,
                          builder: (context) => SizedBox(
                            height: 100,
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 16,
                                vertical: 12,
                              ),
                              child: Column(
                                mainAxisSize: MainAxisSize.min,
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: [
                                  Center(
                                    child: _ContainmentDragHandle(
                                      label: 'Dismiss ${widget.title}',
                                      onDismiss: _dismiss,
                                    ),
                                  ),
                                  // The Rust sheet lays its title out from the
                                  // leading edge; only the drag handle is centred.
                                  Text(
                                    widget.title,
                                    textAlign: TextAlign.start,
                                    style: TextStyle(
                                      fontSize: 16,
                                      height: _containmentLineHeight(16),
                                      fontWeight: FontWeight.w500,
                                      color: scheme.onSurface,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                if (!_open)
                  Center(
                    child: TextButton(
                      onPressed: _show,
                      style: _containmentBaselineButtonStyle,
                      child: Text('Open ${widget.title}'),
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Side sheets
// ---------------------------------------------------------------------------

/// A real `Drawer` preview used as the Material side-sheet surface.
///
/// Flutter has no dedicated `SideSheet` widget; `Drawer` is the M3 side surface
/// (surface-container-low, 16 dp inner corner radius, route semantics). A
/// horizontal drag translates the sheet through an animation controller and
/// dismisses it past the Rust crate's 64 dp detent distance
/// (`SHEET_DETENT_DISTANCE_DP`).
class _ContainmentSideSheetStage extends StatefulWidget {
  const _ContainmentSideSheetStage({required this.title, this.modal = false});

  final String title;
  final bool modal;

  @override
  State<_ContainmentSideSheetStage> createState() =>
      _ContainmentSideSheetStageState();
}

class _ContainmentSideSheetStageState extends State<_ContainmentSideSheetStage>
    with SingleTickerProviderStateMixin {
  static const double _width = 150;
  static const double _dismissDistance = 64;

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 250),
    reverseDuration: const Duration(milliseconds: 200),
    value: 1,
  );
  bool _open = true;

  bool get _trailing => widget.modal;

  @override
  void initState() {
    super.initState();
    _controller.addStatusListener(_handleStatus);
  }

  void _handleStatus(AnimationStatus status) {
    if (status == AnimationStatus.dismissed && _open) {
      setState(() => _open = false);
    }
  }

  void _dismiss() {
    if (_open && _controller.status != AnimationStatus.reverse) {
      _controller.reverse();
    }
  }

  void _show() {
    if (!_open) {
      setState(() => _open = true);
      _controller.forward(from: 0);
    }
  }

  void _handleDragUpdate(DragUpdateDetails details) {
    final delta = (details.primaryDelta ?? 0) / _width;
    final next = _controller.value + (_trailing ? -delta : delta);
    _controller.value = next.clamp(0.0, 1.0);
  }

  void _handleDragEnd(DragEndDetails details) {
    final velocity = details.primaryVelocity ?? 0;
    final flingOut = _trailing ? velocity > 700 : velocity < -700;
    final dragged = _controller.value <= 1 - _dismissDistance / _width;
    if (flingOut || dragged) {
      _dismiss();
    } else {
      _controller.forward();
    }
  }

  @override
  void dispose() {
    _controller.removeStatusListener(_handleStatus);
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final borderRadius = _trailing
        ? const BorderRadius.horizontal(left: Radius.circular(16))
        : const BorderRadius.horizontal(right: Radius.circular(16));

    return _ContainmentEscapeDismiss(
      open: _open,
      onDismiss: _dismiss,
      focusable: true,
      debugLabel: 'Containment side sheet ${widget.title}',
      child: _ContainmentStage(
        key: ValueKey('containment-side-sheet-${widget.title}'),
        height: 200,
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (widget.modal && _open)
              ModalBarrier(
                dismissible: true,
                onDismiss: _dismiss,
                color: scheme.scrim.withValues(alpha: _containmentScrimAlpha),
                semanticsLabel: 'Dismiss ${widget.title}',
              ),
            if (_open)
              Align(
                alignment: _trailing
                    ? Alignment.centerRight
                    : Alignment.centerLeft,
                child: SizedBox(
                  width: _width,
                  child: SlideTransition(
                    position:
                        Tween<Offset>(
                          begin: Offset(_trailing ? 1 : -1, 0),
                          end: Offset.zero,
                        ).animate(
                          CurvedAnimation(
                            parent: _controller,
                            curve: Curves.easeOutCubic,
                            reverseCurve: Curves.easeInCubic,
                          ),
                        ),
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onHorizontalDragUpdate: _handleDragUpdate,
                      onHorizontalDragEnd: _handleDragEnd,
                      child: Drawer(
                        width: _width,
                        backgroundColor: scheme.surfaceContainerLow,
                        shape: RoundedRectangleBorder(
                          borderRadius: borderRadius,
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              Align(
                                alignment: _trailing
                                    ? Alignment.centerLeft
                                    : Alignment.centerRight,
                                child: _ContainmentDragHandle(
                                  label: 'Dismiss ${widget.title}',
                                  onDismiss: _dismiss,
                                  axis: Axis.vertical,
                                ),
                              ),
                              Text(
                                widget.title,
                                style: TextStyle(
                                  fontSize: 16,
                                  height: _containmentLineHeight(16),
                                  fontWeight: FontWeight.w500,
                                  color: scheme.onSurface,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            if (!_open)
              Center(
                child: TextButton(
                  onPressed: _show,
                  style: _containmentBaselineButtonStyle,
                  child: Text('Open ${widget.title}'),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// The compact 32x4 (or 4x32) M3 drag handle shared by the sheet previews.
///
/// The pill itself is a styled box, as in the framework's own `_DragHandle`
/// (`bottom_sheet.dart:440-490`), but it carries a real dismiss semantics
/// action and is draggable through the surrounding sheet widget. The margin
/// lives on an outer `Padding` so the handle box itself measures exactly
/// 32x4 dp (or 4x32 dp) like the crate's `Md3SheetDragHandle` node; the
/// surrounding slot keeps the Rust rhythm (horizontal 8 dp for side sheets,
/// 4/12 dp for the bottom sheet).
class _ContainmentDragHandle extends StatelessWidget {
  const _ContainmentDragHandle({
    required this.label,
    required this.onDismiss,
    this.axis = Axis.horizontal,
  });

  /// `BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP` in the crate.
  static const double _thickness = 4;

  /// `BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP` in the crate.
  static const double _length = 32;

  final String label;
  final VoidCallback onDismiss;
  final Axis axis;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final vertical = axis == Axis.vertical;
    return Semantics(
      label: label,
      button: true,
      onTap: onDismiss,
      child: Padding(
        padding: vertical
            ? const EdgeInsets.symmetric(horizontal: 8)
            : const EdgeInsets.only(top: 4, bottom: 12),
        child: Container(
          // The key addresses the pill itself, not the padded slot, so tests
          // can assert the crate's 4x32 dp geometry.
          key: ValueKey<String>('containment-drag-handle-$label'),
          width: vertical ? _thickness : _length,
          height: vertical ? _length : _thickness,
          decoration: BoxDecoration(
            color: scheme.onSurfaceVariant,
            borderRadius: BorderRadius.circular(_thickness / 2),
          ),
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------

/// The list block: one/two/three-line entries, slots, states and dividers.
///
/// Every row is a real `ListTile` (ink, hover, focus, activation and
/// `selected` semantics). Selection is single-choice across the block, like
/// the crate's `Md3List` observer that moves `Md3Selected` across siblings.
class _ContainmentList extends StatefulWidget {
  const _ContainmentList();

  @override
  State<_ContainmentList> createState() => _ContainmentListState();
}

class _ContainmentListState extends State<_ContainmentList> {
  /// Index of the initially selected row; the crate starts with the
  /// "Selected item" row active.
  int _selectedIndex = 3;

  void _select(int index) {
    if (_selectedIndex != index) {
      setState(() => _selectedIndex = index);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rows = <Widget>[
      _ContainmentListEntry(
        height: 56,
        title: 'One-line item',
        leading: '●',
        trailing: '›',
        selected: _selectedIndex == 0,
        onTap: () => _select(0),
      ),
      const _ContainmentDivider(),
      _ContainmentListEntry(
        height: 72,
        title: 'Two-line item',
        supporting: 'Supporting text',
        leading: '●',
        trailing: '›',
        selected: _selectedIndex == 1,
        onTap: () => _select(1),
      ),
      const _ContainmentDivider(inset: true),
      _ContainmentListEntry(
        height: 88,
        title: 'Three-line item',
        supporting: 'Supporting text on the third line',
        leading: '●',
        selected: _selectedIndex == 2,
        onTap: () => _select(2),
      ),
      _ContainmentListEntry(
        height: 72,
        title: 'Selected item',
        supporting: 'Selected state',
        leading: '●',
        selected: _selectedIndex == 3,
        onTap: () => _select(3),
      ),
      const _ContainmentListEntry(
        height: 56,
        title: 'Disabled item',
        leading: '●',
        disabled: true,
      ),
      _ContainmentListEntry(
        height: 72,
        title: 'Segmented item',
        supporting: 'Expressive, segmented',
        leading: '●',
        segmented: true,
        selected: _selectedIndex == 5,
        onTap: () => _select(5),
      ),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: _containmentSpaced(rows),
    );
  }
}

class _ContainmentListEntry extends StatelessWidget {
  const _ContainmentListEntry({
    required this.height,
    required this.title,
    this.supporting,
    this.leading,
    this.trailing,
    this.selected = false,
    this.disabled = false,
    this.segmented = false,
    this.onTap,
  });

  final double height;
  final String title;
  final String? supporting;
  final String? leading;
  final String? trailing;
  final bool selected;
  final bool disabled;
  final bool segmented;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // The crate keeps the disabled tile background transparent (only the
    // content dims), so the row shows the section surface, and every disabled
    // role composites in linear light like the other disabled tones.
    final Color rowBackground = disabled ? Colors.transparent : scheme.surface;
    final Color disabledBackground = scheme.surfaceContainerLow;
    final Color titleColor = disabled
        ? _containmentDisabledInk(scheme, disabledBackground)
        : selected
        ? scheme.primary
        : scheme.onSurface;
    final Color supportingColor = disabled
        ? _containmentDisabledInk(scheme, disabledBackground)
        : selected
        ? scheme.primary
        : scheme.onSurfaceVariant;
    final Color slotColor = disabled
        ? _containmentDisabledInk(scheme, disabledBackground)
        : scheme.onSurfaceVariant;
    final slotStyle = TextStyle(
      fontSize: 14,
      height: _containmentLineHeight(14),
      fontWeight: FontWeight.w500,
      color: slotColor,
    );
    final shape = segmented
        ? RoundedRectangleBorder(borderRadius: BorderRadius.circular(12))
        : null;

    return Material(
      color: rowBackground,
      shape: shape,
      clipBehavior: segmented ? Clip.antiAlias : Clip.none,
      child: ListTile(
        // The crate's fixed row heights are exactly the M3 ListTile defaults
        // (56/72/88). Passing them as `minTileHeight` keeps the rows fixed even
        // though every row is a single title block.
        minTileHeight: height,
        contentPadding: const EdgeInsets.symmetric(horizontal: 16),
        // The crate uses a 12 dp slot gap and no extra leading reservation.
        horizontalTitleGap: 12,
        minLeadingWidth: 0,
        enabled: !disabled,
        selected: selected,
        shape: shape,
        onTap: disabled ? null : onTap,
        leading: leading == null ? null : Text(leading!, style: slotStyle),
        trailing: trailing == null ? null : Text(trailing!, style: slotStyle),
        // The crate lays the headline and supporting line out as one centred
        // column with a 2 dp gap. Keeping them in `title` reproduces that
        // centring for all three line counts; `subtitle` would pin a
        // three-line row to the top baselines.
        title: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              title,
              style: TextStyle(
                fontSize: 16,
                height: _containmentLineHeight(16),
                color: titleColor,
              ),
            ),
            if (supporting != null) ...[
              const SizedBox(height: 2),
              Text(
                supporting!,
                style: TextStyle(
                  fontSize: 14,
                  height: _containmentLineHeight(14),
                  color: supportingColor,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Carousel
// ---------------------------------------------------------------------------

class _ContainmentCarouselLabel extends StatelessWidget {
  const _ContainmentCarouselLabel(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return _ContainmentSubLabel(text);
  }
}

class _ContainmentCarouselStage extends StatefulWidget {
  const _ContainmentCarouselStage({
    required this.fraction,
    required this.semanticsLabel,
  });

  final double fraction;
  final String semanticsLabel;

  @override
  State<_ContainmentCarouselStage> createState() =>
      _ContainmentCarouselStageState();
}

/// A real `CarouselView` with an explicit controller and both tap/index
/// callbacks.
///
/// Tapping an item calls `animateToItem`, so the selection has a visible
/// effect (the carousel scrolls the item to the leading edge) and
/// `onIndexChanged` tracks the leading index in a semantics value for tests and
/// assistive technology.
class _ContainmentCarouselStageState extends State<_ContainmentCarouselStage> {
  late final CarouselController _controller = CarouselController();
  int _index = 0;

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _handleTap(int index) {
    _controller.animateToItem(
      index,
      duration: const Duration(milliseconds: 250),
      curve: Curves.easeOutCubic,
    );
  }

  void _handleIndexChanged(int index) {
    if (_index != index) {
      setState(() => _index = index);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      container: true,
      value: 'Item ${_index + 1} of 5',
      child: SizedBox(
        key: ValueKey('containment-carousel-${widget.semanticsLabel}'),
        height: 150,
        child: LayoutBuilder(
          builder: (context, constraints) {
            final width = constraints.maxWidth * widget.fraction;
            // Rust lays each item out at `fraction` of the viewport and inserts
            // an 8 dp gap afterwards. `CarouselView` clamps the extent to the
            // viewport, so the full-screen layout drops the gap.
            final gap = width >= constraints.maxWidth ? 0.0 : 8.0;
            return CarouselView(
              controller: _controller,
              onTap: _handleTap,
              onIndexChanged: _handleIndexChanged,
              // The crate's carousel has no inner padding: items span the full
              // viewport width and height. `CarouselView` defaults to 4 dp all
              // around, which shrank every item to 142 dp tall.
              padding: EdgeInsets.zero,
              itemExtent: width + gap,
              itemSnapping: true,
              backgroundColor: Colors.transparent,
              elevation: 0,
              children: [
                for (var index = 0; index < 5; index++)
                  // The item fills its slot up to its own `width`, so the gap
                  // stays on the trailing edge. `CarouselView` compresses the
                  // last visible slot to the remaining paint extent; a fixed
                  // `width` child then ends exactly on the viewport edge instead
                  // of 8 dp early like an inner `margin` would.
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: SizedBox(
                      width: width,
                      height: double.infinity,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: scheme.surfaceContainerHigh,
                          borderRadius: BorderRadius.circular(16),
                        ),
                      ),
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Dividers
// ---------------------------------------------------------------------------

class _ContainmentDivider extends StatelessWidget {
  const _ContainmentDivider({this.inset = false});

  final bool inset;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // Both sides reserve a 16 dp box and centre the 1 dp hairline inside it
    // (`Divider` lays the line out at `(height - thickness) / 2`), which matches
    // the crate's `justify_content: Center` divider node.
    return Divider(
      height: 16,
      thickness: 1,
      indent: inset ? 16 : 0,
      color: scheme.outlineVariant,
    );
  }
}

// ---------------------------------------------------------------------------
// Expansion tiles
// ---------------------------------------------------------------------------

/// The four expansion-tile variants of the crate gallery.
///
/// Each row is a real `ExpansionTile` with the crate's metrics: a 56 dp header
/// (`EXPANSION_TILE_HEADER_HEIGHT_DP`), 16 dp start / 24 dp end tile padding
/// (16 dp padding plus the chevron's 8 dp inset), an `onSurface` title, an
/// `onSurfaceVariant` subtitle, an `onSurfaceVariant → primary` chevron and
/// `bodyMedium` children separated by an 8 dp gap. Expand/collapse runs the
/// framework's 200 ms `Curves.easeIn` animation, exactly like
/// `Md3ExpansionTileState`.
class _ContainmentExpansionTiles extends StatelessWidget {
  const _ContainmentExpansionTiles();

  /// `EXPANSION_TILE_HEADER_HEIGHT_DP` in the crate.
  static const double _headerHeight = 56;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: _containmentSpaced([
        _tile(
          context,
          title: 'Collapsed tile',
          rows: const ['Collapsed row one', 'Collapsed row two'],
        ),
        _tile(
          context,
          title: 'Initially expanded',
          subtitle: 'Open on first frame',
          initiallyExpanded: true,
          rows: const ['Expanded row one', 'Expanded row two'],
        ),
        _tile(
          context,
          title: 'Leading icon',
          subtitle: 'Supporting text',
          leading: '●',
          rows: const ['Leading row one'],
        ),
        _tile(
          context,
          title: 'Disabled tile',
          subtitle: 'Unavailable state',
          enabled: false,
          rows: const ['Disabled row'],
        ),
      ]),
    );
  }

  Widget _tile(
    BuildContext context, {
    required String title,
    String? subtitle,
    String? leading,
    bool initiallyExpanded = false,
    bool enabled = true,
    required List<String> rows,
  }) {
    final scheme = Theme.of(context).colorScheme;
    // The crate leaves every expansion-tile role opaque for disabled tiles
    // (only the interaction is removed), but `ListTile` dims its content when
    // `enabled` is false. Pinning the crate's roles keeps both galleries
    // identical; the dimmed tone is Bevy's linear composite of `onSurface` at
    // 38 % over the section surface.
    final Color? disabledInk = enabled
        ? null
        : _containmentDisabledInk(scheme, scheme.surfaceContainerLow);
    final TextStyle titleStyle = TextStyle(
      fontSize: 16,
      height: _containmentLineHeight(16),
      color: disabledInk ?? scheme.onSurface,
    );
    final TextStyle subtitleStyle = TextStyle(
      fontSize: 14,
      height: _containmentLineHeight(14),
      color: disabledInk ?? scheme.onSurfaceVariant,
    );
    final TextStyle rowStyle = TextStyle(
      fontSize: 14,
      height: _containmentLineHeight(14),
      color: scheme.onSurface,
    );

    return ListTileTheme(
      // The crate's leading slot is exactly as wide as its content; `ListTile`
      // would reserve at least 40 dp (`minLeadingWidth`).
      //
      // M3's default `minVerticalPadding` is 8 dp, which would grow a header
      // with a subtitle to 56 + 2 × 8 = 62 dp. The crate packs the title and
      // subtitle into one 46 dp block inside the fixed 56 dp header, so the
      // vertical padding is removed.
      data: const ListTileThemeData(minLeadingWidth: 0, minVerticalPadding: 0),
      child: ExpansionTile(
        key: ValueKey<String>('containment-expansion-$title'),
        initiallyExpanded: initiallyExpanded,
        enabled: enabled,
        // The crate pins every header to the one-line 56 dp row and centres
        // the title block inside it; `ListTile` would use 72 dp for a
        // title + subtitle header.
        minTileHeight: _headerHeight,
        tilePadding: const EdgeInsetsDirectional.only(start: 16, end: 24),
        childrenPadding: EdgeInsets.zero,
        // The crate lays the body out as a full-width, start-aligned column.
        expandedAlignment: AlignmentDirectional.centerStart,
        expandedCrossAxisAlignment: CrossAxisAlignment.stretch,
        iconColor: scheme.primary,
        collapsedIconColor: scheme.onSurfaceVariant,
        leading: leading == null
            ? null
            : Text(
                leading,
                style: TextStyle(
                  fontSize: 14,
                  height: _containmentLineHeight(14),
                  color: disabledInk ?? scheme.onSurface,
                ),
              ),
        // Title and subtitle form one centred column with a 2 dp gap, like the
        // crate's header (`row_gap: 2.0`); the `subtitle` slot would pin a
        // two-line `ListTile` layout instead.
        title: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: titleStyle),
            if (subtitle != null) ...[
              const SizedBox(height: 2),
              Text(subtitle, style: subtitleStyle),
            ],
          ],
        ),
        children: [
          for (var index = 0; index < rows.length; index++) ...[
            if (index > 0) const SizedBox(height: 8),
            Text(rows[index], style: rowStyle),
          ],
        ],
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Data table
// ---------------------------------------------------------------------------

/// One row of the gallery data table.
class _ContainmentDataRow {
  const _ContainmentDataRow(this.cells, {this.selected = false});

  final List<String> cells;
  final bool selected;
}

/// A real sortable `DataTable` with the crate's metrics.
///
/// Heading 56 dp, data rows 48 dp (`kMinInteractiveDimension`), 24 dp
/// horizontal margin, 56 dp column spacing, 1 dp `outlineVariant` dividers and
/// equal-width columns (the crate gives every cell `flex_grow: 1.0`). Numeric
/// columns are right-aligned and the selected row paints the 8 % `primary`
/// layer with `primary` text, exactly like `Md3DataTable`.
class _ContainmentDataTable extends StatefulWidget {
  const _ContainmentDataTable();

  @override
  State<_ContainmentDataTable> createState() => _ContainmentDataTableState();
}

class _ContainmentDataTableState extends State<_ContainmentDataTable> {
  /// The crate's rows, in the initial sort order (`Dish` ascending).
  static const List<_ContainmentDataRow> _initialRows = [
    _ContainmentDataRow(['Cupcake', '305', '5']),
    _ContainmentDataRow(['Eclair', '262', '16']),
    _ContainmentDataRow(['Yoghurt', '159', '6'], selected: true),
    _ContainmentDataRow(['Pudding', '237', '9']),
  ];

  static const List<String> _labels = ['Dish', 'Calories', 'Fat (g)'];
  static const List<String> _numericColumns = ['Calories', 'Fat (g)'];

  int _sortColumn = 0;
  bool _ascending = true;
  late List<_ContainmentDataRow> _rows;

  @override
  void initState() {
    super.initState();
    _rows = _sorted(_initialRows, _sortColumn, _ascending);
  }

  static List<_ContainmentDataRow> _sorted(
    List<_ContainmentDataRow> rows,
    int column,
    bool ascending,
  ) {
    final sorted = [...rows];
    sorted.sort((a, b) {
      final String left = a.cells[column];
      final String right = b.cells[column];
      final int result = _numericColumns.contains(_labels[column])
          ? int.parse(left).compareTo(int.parse(right))
          : left.toLowerCase().compareTo(right.toLowerCase());
      return ascending ? result : -result;
    });
    return sorted;
  }

  void _sort(int column, bool ascending) {
    setState(() {
      _sortColumn = column;
      _ascending = ascending;
      _rows = _sorted(_rows, column, ascending);
    });
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // M3 selected state layer: primary at 8 % over the section surface. The
    // opaque tone is Bevy's linear-light composite, like the interactive card.
    final Color selectedLayer = Color.alphaBlend(
      scheme.primary.withValues(alpha: 0.08),
      scheme.surfaceContainerLow,
    );
    final TextStyle headingStyle = TextStyle(
      fontSize: 14,
      height: _containmentLineHeight(14),
      color: scheme.onSurfaceVariant,
    );
    final TextStyle sortedHeadingStyle = headingStyle.copyWith(
      color: scheme.onSurface,
    );
    final TextStyle sortGlyphStyle = TextStyle(
      fontSize: 11,
      height: 16 / 11,
      color: scheme.onSurface,
    );

    // The crate paints its five 1 dp dividers inside the row boxes like
    // Flutter (56/48 bounds, 248 total) since div4-m3, so no compensating
    // padding is needed to keep the sections below aligned.
    return DataTable(
      key: const ValueKey<String>('containment-data-table'),
      columns: [
        for (var column = 0; column < _labels.length; column++)
          DataColumn(
            label: Text(
              _labels[column],
              style: column == _sortColumn ? sortedHeadingStyle : headingStyle,
            ),
            numeric: _numericColumns.contains(_labels[column]),
            // Every column is sortable; the crate keeps the same state in
            // `Md3DataTableState`.
            onSort: (index, ascending) => _sort(index, ascending),
            // Equal-width columns mirror the crate's `flex_grow: 1.0` cells.
            columnWidth: const FlexColumnWidth(1),
          ),
      ],
      sortColumnIndex: _sortColumn,
      sortAscending: _ascending,
      headingRowHeight: 56,
      dataRowMinHeight: 48,
      dataRowMaxHeight: 48,
      horizontalMargin: 24,
      columnSpacing: 56,
      dividerThickness: 1,
      showBottomBorder: true,
      // The crate draws the `▲`/`▼` suffix as `labelSmall` text; Flutter's
      // default sort arrow is a 16 px icon with an animated placeholder. The
      // 10 dp box caps the heading footprint at narrow breakpoints.
      sortIconBuilder: (context, visible, ascending) => visible
          ? SizedBox(
              width: 10,
              child: Text(ascending ? '▲' : '▼', style: sortGlyphStyle),
            )
          : const SizedBox(width: 0),
      rows: [
        for (final row in _rows)
          DataRow(
            selected: row.selected,
            color: row.selected
                ? WidgetStatePropertyAll<Color>(selectedLayer)
                : null,
            cells: [
              for (final cell in row.cells)
                DataCell(
                  Text(
                    cell,
                    style: TextStyle(
                      fontSize: 14,
                      height: _containmentLineHeight(14),
                      color: row.selected ? scheme.primary : scheme.onSurface,
                    ),
                  ),
                ),
            ],
          ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Stepper
// ---------------------------------------------------------------------------

/// A real `Stepper` in the crate's vertical or horizontal layout.
///
/// The crate's geometry is Flutter's: 24 dp markers, 16 dp connector segments,
/// 24 dp header padding, a 12 dp title gap, and `start 60 / end 24 / bottom 24`
/// content padding. `stepIconMargin` is zeroed for the vertical layout so the
/// marker column measures 16 + 24 + 16 dp like `Md3StepHeader`; the horizontal
/// layout keeps the framework default because Flutter hard-codes a 72 dp icon
/// row there.
///
/// Marker colours follow `Md3StepState`: active steps paint `primary` with
/// `onPrimary` content, error steps use the `error` role, and inactive markers
/// use the opaque linear composite of `onSurface` at 38 % over the section
/// surface. Tapping an enabled step moves `currentStep`, exactly like
/// `Md3StepperState::go_to`.
class _ContainmentStepper extends StatefulWidget {
  const _ContainmentStepper({required this.axis});

  final Axis axis;

  @override
  State<_ContainmentStepper> createState() => _ContainmentStepperState();
}

class _ContainmentStepperState extends State<_ContainmentStepper> {
  /// Height pinned by the Rust gallery for the horizontal stage.
  static const double _horizontalHeight = 188;

  /// The crate's initial step: the editing step is active in both layouts.
  int _currentStep = 1;

  bool get _horizontal => widget.axis == Axis.horizontal;

  /// Opaque inactive-marker fill: Bevy composites `onSurface` at 38 % over the
  /// section surface.
  Color _inactiveFill(ColorScheme scheme) =>
      _containmentDisabledInk(scheme, scheme.surfaceContainerLow);

  TextStyle _titleStyle(ColorScheme scheme, StepState state, bool active) {
    final Color color = switch (state) {
      StepState.disabled => _containmentDisabledInk(
        scheme,
        scheme.surfaceContainerLow,
      ),
      StepState.error => scheme.error,
      _ when active => scheme.primary,
      _ => scheme.onSurface,
    };
    // Vertical headers use `bodyLarge` (16/24); the crate's horizontal label is
    // `bodyMedium` (14/20).
    final double size = _horizontal ? 14 : 16;
    return TextStyle(
      fontSize: size,
      height: _containmentLineHeight(size),
      color: color,
    );
  }

  TextStyle _subtitleStyle(ColorScheme scheme, StepState state) {
    return TextStyle(
      fontSize: 12,
      height: _containmentLineHeight(12),
      color: state == StepState.disabled
          ? _containmentDisabledInk(scheme, scheme.surfaceContainerLow)
          : scheme.onSurfaceVariant,
    );
  }

  TextStyle _contentStyle(ColorScheme scheme) => TextStyle(
    fontSize: 14,
    height: _containmentLineHeight(14),
    color: scheme.onSurface,
  );

  /// Circle fill and `StepStyle` of one step.
  StepStyle _stepStyle(ColorScheme scheme, StepState state, bool active) {
    final Color fill = switch (state) {
      StepState.error => scheme.error,
      _ when active => scheme.primary,
      _ => _inactiveFill(scheme),
    };
    return StepStyle(color: fill, errorColor: scheme.error);
  }

  /// Marker glyph of one step: index number, edit/check icon or the error `!`.
  Widget _markerGlyph(
    ColorScheme scheme,
    int index,
    StepState state,
    bool active,
  ) {
    final Color fill = switch (state) {
      StepState.error => scheme.error,
      _ when active => scheme.primary,
      _ => _inactiveFill(scheme),
    };
    final Color ink = switch (state) {
      StepState.disabled => _linearBlend(scheme.onSurface, fill, 0.38),
      StepState.error when !active => _linearBlend(scheme.onError, fill, 0.38),
      StepState.error => scheme.onError,
      _ when active => scheme.onPrimary,
      _ => scheme.onSurface,
    };
    final TextStyle style = TextStyle(
      fontSize: 14,
      height: _containmentLineHeight(14),
      color: ink,
    );
    return switch (state) {
      StepState.editing => Icon(Icons.edit, size: 14, color: ink),
      StepState.complete => Icon(Icons.check, size: 14, color: ink),
      StepState.error => Text('!', style: style),
      StepState.indexed ||
      StepState.disabled => Text('${index + 1}', style: style),
    };
  }

  Step _buildStep(
    BuildContext context,
    int index, {
    required String title,
    String? subtitle,
    required String content,
    StepState state = StepState.indexed,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final bool active = index == _currentStep;
    return Step(
      title: Text(title, style: _titleStyle(scheme, state, active)),
      subtitle: subtitle == null
          ? null
          : Text(subtitle, style: _subtitleStyle(scheme, state)),
      content: Text(content, style: _contentStyle(scheme)),
      state: state,
      isActive: active,
      stepStyle: _stepStyle(scheme, state, active),
    );
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final List<Step> steps = _horizontal
        ? [
            _buildStep(
              context,
              0,
              title: 'Indexed',
              content: 'Indexed step content',
            ),
            _buildStep(
              context,
              1,
              title: 'Editing',
              content: 'Horizontal step content',
              state: StepState.editing,
            ),
            _buildStep(
              context,
              2,
              title: 'Complete',
              content: 'Complete step content',
              state: StepState.complete,
            ),
          ]
        : [
            _buildStep(
              context,
              0,
              title: 'Indexed',
              subtitle: 'Step number only',
              content: 'Indexed step content',
            ),
            _buildStep(
              context,
              1,
              title: 'Editing',
              subtitle: 'Active step',
              content: 'Vertical step content',
              state: StepState.editing,
            ),
            _buildStep(
              context,
              2,
              title: 'Complete',
              content: 'Complete step content',
              state: StepState.complete,
            ),
            _buildStep(
              context,
              3,
              title: 'Error',
              content: 'Error step content',
              state: StepState.error,
            ),
            _buildStep(
              context,
              4,
              title: 'Disabled',
              content: 'Disabled step content',
              state: StepState.disabled,
            ),
          ];

    final Widget stepper = Stepper(
      key: ValueKey<String>('containment-stepper-body-${widget.axis.name}'),
      type: _horizontal ? StepperType.horizontal : StepperType.vertical,
      currentStep: _currentStep,
      onStepTapped: (index) {
        if (_currentStep != index) {
          setState(() => _currentStep = index);
        }
      },
      // The crate owns no continue/cancel controls (`Stepper.controlsBuilder`).
      controlsBuilder: (context, details) => const SizedBox.shrink(),
      // The Rust stepper is flat; Flutter's horizontal header defaults to
      // Material elevation 2.
      elevation: _horizontal ? 0 : null,
      // Inactive connectors use `outlineVariant`, active ones `primary`.
      connectorColor: WidgetStateProperty.resolveWith((states) {
        return states.contains(WidgetState.selected)
            ? scheme.primary
            : scheme.outlineVariant;
      }),
      stepIconMargin: _horizontal ? null : EdgeInsets.zero,
      stepIconBuilder: (index, state) =>
          _markerGlyph(scheme, index, state, index == _currentStep),
      steps: steps,
    );

    final Widget keyed = KeyedSubtree(
      key: ValueKey<String>('containment-stepper-${widget.axis.name}'),
      child: stepper,
    );
    if (!_horizontal) {
      return keyed;
    }
    // Flutter's horizontal stepper needs a bounded height for its `Expanded`
    // content area; the crate's gallery pins the same 188 dp stage.
    return SizedBox(height: _horizontalHeight, child: keyed);
  }
}

// ---------------------------------------------------------------------------
// Stage
// ---------------------------------------------------------------------------

/// Adds the M3 `Escape` dismissal to an open dialog / sheet preview stage.
///
/// The previews live inline in the section instead of inside a `ModalRoute`, so
/// they have no route-level keyboard handling. `CallbackShortcuts` restores the
/// modal behaviour: pressing `Escape` while focus is inside the stage dismisses
/// it, and does nothing once the stage is closed.
///
/// Sheet stages have no focusable child, so [focusable] lets the stage itself
/// own a focus node that the shortcut can fire from.
class _ContainmentEscapeDismiss extends StatelessWidget {
  const _ContainmentEscapeDismiss({
    required this.open,
    required this.onDismiss,
    required this.child,
    this.focusable = false,
    this.debugLabel,
  });

  final bool open;
  final VoidCallback onDismiss;
  final Widget child;

  /// Whether the stage itself takes focus (sheets without a focusable child).
  final bool focusable;

  final String? debugLabel;

  @override
  Widget build(BuildContext context) {
    final Widget stage = focusable
        ? Focus(
            // Keep the node focusable while closing as well: flipping
            // `canRequestFocus` on dismiss triggers a focus change that
            // schedules an extra layout frame after the sheet animation.
            skipTraversal: true,
            debugLabel: debugLabel,
            child: child,
          )
        : child;
    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        if (open) const SingleActivator(LogicalKeyboardKey.escape): onDismiss,
      },
      child: stage,
    );
  }
}

class _ContainmentStage extends StatelessWidget {
  const _ContainmentStage({
    super.key,
    required this.height,
    required this.child,
  });

  final double height;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Container(
      height: height,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHighest,
        borderRadius: BorderRadius.circular(12),
      ),
      child: child,
    );
  }
}
