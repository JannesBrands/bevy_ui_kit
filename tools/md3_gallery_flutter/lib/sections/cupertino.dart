part of '../main.dart';

// ---------------------------------------------------------------------------
// Cupertino showcase
//
// Mirrors the Bevy Cupertino gallery
// (rust/crates/bevy_ui_material/examples/gallery/cupertino.rs). Every section
// registers its title through `_Section`, so the capture pipeline can isolate
// it with `--section`.
// ---------------------------------------------------------------------------

/// The gallery's Cupertino text theme.
///
/// Starts from the platform defaults (so every style keeps its dynamic text
/// color) and applies the shared Inter typeface to all of them.
CupertinoTextThemeData _cupertinoTextTheme() {
  const CupertinoTextThemeData base = CupertinoTextThemeData(
    primaryColor: CupertinoColors.activeBlue,
  );
  TextStyle inter(TextStyle style) => style.copyWith(fontFamily: 'Inter');
  return base.copyWith(
    textStyle: inter(base.textStyle),
    actionTextStyle: inter(base.actionTextStyle),
    actionSmallTextStyle: inter(base.actionSmallTextStyle),
    tabLabelTextStyle: inter(base.tabLabelTextStyle),
    navTitleTextStyle: inter(base.navTitleTextStyle),
    navLargeTitleTextStyle: inter(base.navLargeTitleTextStyle),
    navActionTextStyle: inter(base.navActionTextStyle),
    pickerTextStyle: inter(base.pickerTextStyle),
    dateTimePickerTextStyle: inter(base.dateTimePickerTextStyle),
  );
}

/// The gallery's Cupertino body text style.
TextStyle _cupertinoTextStyle(BuildContext context) =>
    CupertinoTheme.of(context).textTheme.textStyle;

/// Caption line above a Cupertino demo group.
class _CupertinoCaption extends StatelessWidget {
  const _CupertinoCaption(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(top: 12, bottom: 6),
      child: Text(
        text,
        style: _cupertinoTextStyle(context).copyWith(
          fontSize: 11,
          color: CupertinoColors.secondaryLabel.resolveFrom(context),
        ),
      ),
    );
  }
}

/// Centres a fixed-size preview of a widget that normally fills the screen.
///
/// Dialogs and action sheets read `MediaQuery.size` to size themselves, so the
/// frame also narrows the media query to the preview box. That way they lay out
/// like on a phone instead of spanning the whole gallery.
class _CupertinoPreviewFrame extends StatelessWidget {
  const _CupertinoPreviewFrame({
    required this.width,
    required this.height,
    required this.child,
  });

  final double width;
  final double height;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: SizedBox(
        width: width,
        height: height,
        child: MediaQuery(
          data: MediaQuery.of(context).copyWith(size: Size(width, height)),
          child: child,
        ),
      ),
    );
  }
}

/// The complete Cupertino catalog inside one [CupertinoTheme].
class _CupertinoShowcase extends StatelessWidget {
  const _CupertinoShowcase({required this.contrastLevel});

  final double contrastLevel;

  @override
  Widget build(BuildContext context) {
    return MediaQuery(
      // The gallery's High contrast preset resolves the high-contrast quadrant
      // of every CupertinoDynamicColor.
      data: MediaQuery.of(context)
          .copyWith(highContrast: contrastLevel >= 0.75),
      child: CupertinoTheme(
        data: CupertinoThemeData(
          brightness: Theme.of(context).brightness,
          primaryColor: CupertinoColors.activeBlue,
          textTheme: _cupertinoTextTheme(),
        ),
        // The gallery is a MaterialApp from `package:material_ui`, whose
        // Localizations only install the Material and Widgets delegates.
        // Cupertino widgets (tab bar, dialogs, pickers, expansion tiles, ...)
        // require CupertinoLocalizations, so the catalog supplies them for its
        // own subtree.
        child: Localizations(
          locale: const Locale('en', 'US'),
          delegates: const <LocalizationsDelegate<Object>>[
            DefaultCupertinoLocalizations.delegate,
            DefaultWidgetsLocalizations.delegate,
          ],
          child: Directionality(
            // Localizations derives its own Directionality from the en_US
            // WidgetsLocalizations. Re-apply the gallery's direction so the
            // RTL control still flips the Cupertino catalog.
            textDirection: Directionality.of(context),
            child: const _CupertinoGrid(),
          ),
        ),
      ),
    );
  }
}

/// Lays the eight Cupertino sections out in the gallery's wrapping grid.
class _CupertinoGrid extends StatelessWidget {
  const _CupertinoGrid();

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = _columnsFor(constraints.maxWidth, 440);
        final sectionWidth =
            (constraints.maxWidth - 16 * (columns - 1)) / columns;
        return _sectionCells(const <Widget>[
          _CupertinoButtonsSection(),
          _CupertinoSelectionSection(),
          _CupertinoNavigationSection(),
          _CupertinoListsSection(),
          _CupertinoDialogsSection(),
          _CupertinoPickersSection(),
          _CupertinoTextInputsSection(),
          _CupertinoFeedbackSection(),
        ], sectionWidth);
      },
    );
  }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

class _CupertinoButtonsSection extends StatefulWidget {
  const _CupertinoButtonsSection();

  @override
  State<_CupertinoButtonsSection> createState() =>
      _CupertinoButtonsSectionState();
}

class _CupertinoButtonsSectionState extends State<_CupertinoButtonsSection> {
  int _taps = 0;

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Buttons',
      children: <Widget>[
        Wrap(
          spacing: 12,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            CupertinoButton(
              key: const ValueKey<String>('cupertino.button'),
              onPressed: () => setState(() => _taps++),
              child: const Text('Plain'),
            ),
            CupertinoButton.tinted(
              onPressed: _noop,
              child: const Text('Tinted'),
            ),
            CupertinoButton.filled(
              onPressed: _noop,
              child: const Text('Filled'),
            ),
            const CupertinoButton(onPressed: null, child: Text('Disabled')),
          ],
        ),
        Text(
          'Taps: $_taps',
          key: const ValueKey<String>('cupertino.buttonCount'),
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
        const _CupertinoCaption('CupertinoContextMenu · long press'),
        CupertinoContextMenu(
          actions: <Widget>[
            CupertinoContextMenuAction(
              onPressed: _noop,
              trailingIcon: CupertinoIcons.doc_on_doc,
              child: const Text('Copy'),
            ),
            CupertinoContextMenuAction(
              isDestructiveAction: true,
              onPressed: _noop,
              trailingIcon: CupertinoIcons.trash,
              child: const Text('Delete'),
            ),
          ],
          child: Container(
            width: 156,
            height: 84,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: CupertinoColors.systemGrey5.resolveFrom(context),
              borderRadius: BorderRadius.circular(14),
            ),
            child: const Text('Long press'),
          ),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------

class _CupertinoSelectionSection extends StatefulWidget {
  const _CupertinoSelectionSection();

  @override
  State<_CupertinoSelectionSection> createState() =>
      _CupertinoSelectionSectionState();
}

class _CupertinoSelectionSectionState
    extends State<_CupertinoSelectionSection> {
  bool _switchValue = true;
  bool _switchOffValue = false;
  bool _checkboxValue = true;
  int _radioValue = 0;
  double _continuousSlider = 0.4;
  double _discreteSlider = 3;
  int _segmented = 0;
  int _slidingSegmented = 0;

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Selection',
      children: <Widget>[
        const _CupertinoCaption('CupertinoSwitch · on / off / disabled'),
        Row(
          spacing: 12,
          children: <Widget>[
            CupertinoSwitch(
              key: const ValueKey<String>('cupertino.switch'),
              value: _switchValue,
              onChanged: (value) {
                setState(() => _switchValue = value);
              },
            ),
            CupertinoSwitch(
              value: _switchOffValue,
              onChanged: (value) {
                setState(() => _switchOffValue = value);
              },
            ),
            const CupertinoSwitch(value: true, onChanged: null),
          ],
        ),
        const _CupertinoCaption('CupertinoCheckbox / CupertinoRadio'),
        Row(
          spacing: 12,
          children: <Widget>[
            CupertinoCheckbox(
              value: _checkboxValue,
              onChanged: (value) {
                setState(() => _checkboxValue = value ?? false);
              },
            ),
            CupertinoCheckbox(
              value: null,
              tristate: true,
              onChanged: (value) {},
            ),
            const CupertinoCheckbox(value: true, onChanged: null),
            RadioGroup<int>(
              groupValue: _radioValue,
              onChanged: (value) {
                if (value != null) {
                  setState(() => _radioValue = value);
                }
              },
              child: Row(
                spacing: 4,
                children: <Widget>[
                  const CupertinoRadio<int>(value: 0),
                  const CupertinoRadio<int>(value: 1),
                ],
              ),
            ),
          ],
        ),
        const _CupertinoCaption('CupertinoSlider · continuous'),
        CupertinoSlider(
          key: const ValueKey<String>('cupertino.slider'),
          value: _continuousSlider,
          onChanged: (value) {
            setState(() => _continuousSlider = value);
          },
        ),
        Text(
          '${(_continuousSlider * 100).round()} %',
          key: const ValueKey<String>('cupertino.sliderValue'),
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
        const _CupertinoCaption('CupertinoSlider · divisions 5'),
        CupertinoSlider(
          value: _discreteSlider,
          min: 0,
          max: 5,
          divisions: 5,
          onChanged: (value) {
            setState(() => _discreteSlider = value);
          },
        ),
        const _CupertinoCaption('CupertinoSegmentedControl'),
        CupertinoSegmentedControl<int>(
          groupValue: _segmented,
          onValueChanged: (value) {
            setState(() => _segmented = value);
          },
          children: const <int, Widget>{
            0: Text('One'),
            1: Text('Two'),
            2: Text('Three'),
          },
        ),
        const _CupertinoCaption('CupertinoSlidingSegmentedControl'),
        CupertinoSlidingSegmentedControl<int>(
          key: const ValueKey<String>('cupertino.slidingSegmented'),
          groupValue: _slidingSegmented,
          onValueChanged: (value) {
            if (value != null) {
              setState(() => _slidingSegmented = value);
            }
          },
          children: const <int, Widget>{
            0: Text('Home'),
            1: Text('Map'),
            2: Text('Plan'),
          },
        ),
        const _CupertinoCaption('CupertinoMenuAnchor'),
        CupertinoMenuAnchor(
          key: const ValueKey<String>('cupertino.menuAnchor'),
          menuChildren: <Widget>[
            CupertinoMenuItem(onPressed: _noop, child: const Text('Archive')),
            CupertinoMenuItem(onPressed: _noop, child: const Text('Duplicate')),
            CupertinoMenuItem(onPressed: _noop, child: const Text('Flag')),
          ],
          builder: (context, controller, child) => CupertinoButton(
            onPressed: () =>
                controller.isOpen ? controller.close() : controller.open(),
            child: child!,
          ),
          child: const Text('Menu Anchor'),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

class _CupertinoNavigationSection extends StatefulWidget {
  const _CupertinoNavigationSection();

  @override
  State<_CupertinoNavigationSection> createState() =>
      _CupertinoNavigationSectionState();
}

class _CupertinoNavigationSectionState
    extends State<_CupertinoNavigationSection> {
  int _tab = 0;

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Navigation',
      children: <Widget>[
        const _CupertinoCaption('CupertinoNavigationBar'),
        CupertinoNavigationBar(
          leading: CupertinoButton(
            sizeStyle: CupertinoButtonSize.small,
            padding: EdgeInsets.zero,
            onPressed: _noop,
            child: const Icon(CupertinoIcons.back),
          ),
          middle: const Text('Settings'),
          trailing: CupertinoButton(
            sizeStyle: CupertinoButtonSize.small,
            padding: EdgeInsets.zero,
            onPressed: _noop,
            child: const Icon(CupertinoIcons.ellipsis),
          ),
        ),
        const _CupertinoCaption('CupertinoSliverNavigationBar'),
        SizedBox(
          height: 200,
          child: CustomScrollView(
            slivers: <Widget>[
              CupertinoSliverNavigationBar(
                largeTitle: const Text('Inbox'),
                leading: const Icon(CupertinoIcons.person),
                trailing: const Icon(CupertinoIcons.add),
              ),
              SliverList(
                delegate: SliverChildBuilderDelegate(
                  (context, index) => Container(
                    height: 32,
                    padding: const EdgeInsets.symmetric(horizontal: 16),
                    alignment: Alignment.centerLeft,
                    child: Text('Message ${index + 1}'),
                  ),
                  childCount: 8,
                ),
              ),
            ],
          ),
        ),
        const _CupertinoCaption('CupertinoTabBar'),
        CupertinoTabBar(
          currentIndex: _tab,
          onTap: (index) => setState(() => _tab = index),
          items: const <BottomNavigationBarItem>[
            BottomNavigationBarItem(
              icon: Icon(CupertinoIcons.home),
              label: 'Home',
            ),
            BottomNavigationBarItem(
              icon: Icon(CupertinoIcons.map),
              label: 'Map',
            ),
            BottomNavigationBarItem(
              icon: Icon(CupertinoIcons.settings),
              label: 'Settings',
            ),
          ],
        ),
        const _CupertinoCaption('CupertinoPageScaffold'),
        SizedBox(
          height: 150,
          child: CupertinoPageScaffold(
            navigationBar: const CupertinoNavigationBar(
              middle: Text('Scaffold'),
            ),
            child: Center(
              child: Text('Body content', style: _cupertinoTextStyle(context)),
            ),
          ),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------

class _CupertinoListsSection extends StatelessWidget {
  const _CupertinoListsSection();

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Lists',
      children: <Widget>[
        const _CupertinoCaption('CupertinoListSection'),
        CupertinoListSection(
          header: const Text('Base section'),
          children: <Widget>[
            CupertinoListTile(
              leading: const Icon(CupertinoIcons.wifi),
              title: const Text('Wi-Fi'),
              onTap: _noop,
            ),
            CupertinoListTile(
              leading: const Icon(CupertinoIcons.bluetooth),
              title: const Text('Bluetooth'),
            ),
          ],
        ),
        const _CupertinoCaption(
          'CupertinoListSection.insetGrouped · subtitle + trailing',
        ),
        CupertinoListSection.insetGrouped(
          header: const Text('Inset grouped'),
          children: <Widget>[
            CupertinoListTile(
              title: const Text('Notifications'),
              subtitle: const Text('Banners, sounds and badges'),
              trailing: const CupertinoListTileChevron(),
              onTap: _noop,
            ),
            CupertinoListTile(
              title: const Text('Focus'),
              subtitle: const Text('Silence notifications'),
              trailing: const Icon(CupertinoIcons.moon),
            ),
          ],
        ),
        const _CupertinoCaption('CupertinoFormSection + CupertinoFormRow'),
        Form(
          child: CupertinoFormSection.insetGrouped(
            header: const Text('Profile'),
            children: <Widget>[
              CupertinoFormRow(
                prefix: const Text('Name'),
                child: CupertinoTextField.borderless(placeholder: 'Jane Doe'),
              ),
              CupertinoFormRow(
                prefix: const Text('Email'),
                helper: const Text('Helper text'),
                child: CupertinoTextField.borderless(
                  placeholder: 'jane@example.com',
                ),
              ),
            ],
          ),
        ),
        const _CupertinoCaption('CupertinoExpansionTile'),
        CupertinoListSection.insetGrouped(
          children: <Widget>[
            CupertinoExpansionTile(
              title: const Text('Advanced'),
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: Text(
                  'Expanded content stays inside the section.',
                  style: _cupertinoTextStyle(context),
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
// Dialogs
// ---------------------------------------------------------------------------

class _CupertinoDialogsSection extends StatelessWidget {
  const _CupertinoDialogsSection();

  @override
  Widget build(BuildContext context) {
    final TextStyle style = _cupertinoTextStyle(context);
    return _Section(
      title: 'Cupertino Dialogs',
      children: <Widget>[
        const _CupertinoCaption('CupertinoAlertDialog · inline'),
        _CupertinoPreviewFrame(
          width: 320,
          height: 220,
          child: CupertinoAlertDialog(
            title: const Text('Allow notifications?'),
            content: const Text(
              'Notifications may include alerts, sounds and icon badges.',
            ),
            actions: <Widget>[
              CupertinoDialogAction(
                onPressed: _noop,
                child: const Text("Don't Allow"),
              ),
              CupertinoDialogAction(
                isDefaultAction: true,
                onPressed: _noop,
                child: const Text('Allow'),
              ),
            ],
          ),
        ),
        const _CupertinoCaption('CupertinoActionSheet · inline'),
        _CupertinoPreviewFrame(
          width: 320,
          height: 340,
          child: CupertinoActionSheet(
            title: const Text('Choose a photo'),
            message: const Text('Select a source'),
            actions: <Widget>[
              CupertinoActionSheetAction(
                onPressed: _noop,
                child: const Text('Camera'),
              ),
              CupertinoActionSheetAction(
                isDestructiveAction: true,
                onPressed: _noop,
                child: const Text('Delete'),
              ),
            ],
            cancelButton: CupertinoActionSheetAction(
              onPressed: _noop,
              child: const Text('Cancel'),
            ),
          ),
        ),
        const _CupertinoCaption('CupertinoPopupSurface'),
        SizedBox(
          height: 96,
          child: Center(
            child: CupertinoPopupSurface(
              child: SizedBox(
                width: 220,
                height: 56,
                child: Center(child: Text('Popup surface', style: style)),
              ),
            ),
          ),
        ),
        const _CupertinoCaption('CupertinoSheet · inline'),
        ClipRRect(
          borderRadius: const BorderRadius.vertical(top: Radius.circular(12)),
          child: CupertinoPopupSurface(
            child: SizedBox(
              height: 132,
              child: Column(
                children: <Widget>[
                  const SizedBox(height: 8),
                  Container(
                    width: 36,
                    height: 5,
                    decoration: BoxDecoration(
                      color: CupertinoColors.systemGrey3.resolveFrom(context),
                      borderRadius: BorderRadius.circular(999),
                    ),
                  ),
                  const SizedBox(height: 10),
                  Text(
                    'Sheet title',
                    style: style.copyWith(
                      fontSize: 17,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    'Secondary sheet content',
                    style: style.copyWith(
                      fontSize: 13,
                      color: CupertinoColors.secondaryLabel.resolveFrom(
                        context,
                      ),
                    ),
                  ),
                  const Spacer(),
                  Row(
                    children: <Widget>[
                      Expanded(
                        child: CupertinoButton(
                          onPressed: _noop,
                          child: const Text('Cancel'),
                        ),
                      ),
                      Expanded(
                        child: CupertinoButton(
                          onPressed: _noop,
                          child: const Text('Done'),
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Pickers
// ---------------------------------------------------------------------------

class _CupertinoPickersSection extends StatefulWidget {
  const _CupertinoPickersSection();

  @override
  State<_CupertinoPickersSection> createState() =>
      _CupertinoPickersSectionState();
}

class _CupertinoPickersSectionState extends State<_CupertinoPickersSection> {
  final FixedExtentScrollController _pickerController =
      FixedExtentScrollController();
  final DateTime _date = DateTime(2026, 6, 15);
  int _pickerIndex = 0;
  DateTime _selectedDate = DateTime(2026, 6, 15);
  Duration _timer = Duration.zero;

  @override
  void dispose() {
    _pickerController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Pickers',
      children: <Widget>[
        const _CupertinoCaption('CupertinoPicker · itemExtent 32'),
        SizedBox(
          height: 96,
          child: CupertinoPicker(
            key: const ValueKey<String>('cupertino.picker'),
            scrollController: _pickerController,
            itemExtent: 32,
            onSelectedItemChanged: (index) {
              setState(() => _pickerIndex = index);
            },
            children: const <Widget>[
              Text('Item 1'),
              Text('Item 2'),
              Text('Item 3'),
            ],
          ),
        ),
        Text(
          'Selected: Item ${_pickerIndex + 1}',
          key: const ValueKey<String>('cupertino.pickerValue'),
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
        const _CupertinoCaption('CupertinoDatePicker · date'),
        SizedBox(
          height: 150,
          child: CupertinoDatePicker(
            key: const ValueKey<String>('cupertino.datePicker'),
            mode: CupertinoDatePickerMode.date,
            initialDateTime: _date,
            onDateTimeChanged: (value) {
              setState(() => _selectedDate = value);
            },
          ),
        ),
        Text(
          'Date: ${_selectedDate.year}-'
          '${_selectedDate.month.toString().padLeft(2, '0')}-'
          '${_selectedDate.day.toString().padLeft(2, '0')}',
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
        const _CupertinoCaption('CupertinoTimerPicker'),
        SizedBox(
          height: 216,
          child: CupertinoTimerPicker(
            key: const ValueKey<String>('cupertino.timerPicker'),
            initialTimerDuration: _timer,
            onTimerDurationChanged: (value) {
              setState(() => _timer = value);
            },
          ),
        ),
        Text(
          'Timer: ${_timer.inHours}:'
          '${(_timer.inMinutes % 60).toString().padLeft(2, '0')}:'
          '${(_timer.inSeconds % 60).toString().padLeft(2, '0')}',
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Text inputs
// ---------------------------------------------------------------------------

class _CupertinoTextInputsSection extends StatefulWidget {
  const _CupertinoTextInputsSection();

  @override
  State<_CupertinoTextInputsSection> createState() =>
      _CupertinoTextInputsSectionState();
}

class _CupertinoTextInputsSectionState
    extends State<_CupertinoTextInputsSection> {
  final TextEditingController _nameController = TextEditingController();
  final TextEditingController _searchController = TextEditingController();

  @override
  void dispose() {
    _nameController.dispose();
    _searchController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return _Section(
      title: 'Cupertino Text Inputs',
      children: <Widget>[
        const _CupertinoCaption('CupertinoTextField'),
        CupertinoTextField(
          key: const ValueKey<String>('cupertino.textField'),
          controller: _nameController,
          placeholder: 'Type something',
          prefix: const Icon(CupertinoIcons.person),
          clearButtonMode: OverlayVisibilityMode.editing,
          onChanged: (_) => setState(() {}),
        ),
        Text(
          'Value: ${_nameController.text}',
          key: const ValueKey<String>('cupertino.textFieldValue'),
          style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
        ),
        const _CupertinoCaption('CupertinoTextFormFieldRow'),
        Form(
          child: CupertinoFormSection.insetGrouped(
            children: <Widget>[
              CupertinoTextFormFieldRow(
                prefix: const Text('Nickname'),
                placeholder: 'Nickname',
                onChanged: (_) => setState(() {}),
              ),
            ],
          ),
        ),
        const _CupertinoCaption('CupertinoSearchTextField'),
        CupertinoSearchTextField(
          key: const ValueKey<String>('cupertino.searchField'),
          controller: _searchController,
          placeholder: 'Search',
          onChanged: (_) => setState(() {}),
        ),
        const _CupertinoCaption('CupertinoTextSelectionToolbar'),
        SizedBox(
          height: 120,
          child: CupertinoTextSelectionToolbar(
            anchorAbove: const Offset(300, 100),
            anchorBelow: const Offset(300, 104),
            children: <Widget>[
              CupertinoTextSelectionToolbarButton.text(
                onPressed: _noop,
                text: 'Cut',
              ),
              CupertinoTextSelectionToolbarButton.text(
                onPressed: _noop,
                text: 'Copy',
              ),
              CupertinoTextSelectionToolbarButton.text(
                onPressed: _noop,
                text: 'Paste',
              ),
            ],
          ),
        ),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Feedback
// ---------------------------------------------------------------------------

class _CupertinoFeedbackSection extends StatefulWidget {
  const _CupertinoFeedbackSection();

  @override
  State<_CupertinoFeedbackSection> createState() =>
      _CupertinoFeedbackSectionState();
}

class _CupertinoFeedbackSectionState extends State<_CupertinoFeedbackSection> {
  final ScrollController _scrollController = ScrollController();

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final bool animationsDisabled = MediaQuery.disableAnimationsOf(context);
    return _Section(
      title: 'Cupertino Feedback',
      children: <Widget>[
        const _CupertinoCaption(
          'CupertinoActivityIndicator · animating + determinate',
        ),
        Row(
          spacing: 16,
          children: <Widget>[
            CupertinoActivityIndicator(
              key: const ValueKey<String>('cupertino.activity'),
              animating: !animationsDisabled,
              radius: 10,
            ),
            const CupertinoActivityIndicator.partiallyRevealed(
              progress: 0.6,
              radius: 10,
            ),
            const CupertinoActivityIndicator(animating: false, radius: 10),
          ],
        ),
        const _CupertinoCaption('CupertinoScrollbar'),
        SizedBox(
          height: 120,
          child: CupertinoScrollbar(
            controller: _scrollController,
            thumbVisibility: true,
            child: ListView.builder(
              controller: _scrollController,
              itemExtent: 28,
              itemCount: 20,
              itemBuilder: (context, index) => Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8),
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: Text(
                    'Scroll row ${index + 1}',
                    style: _cupertinoTextStyle(context).copyWith(fontSize: 12),
                  ),
                ),
              ),
            ),
          ),
        ),
        const _CupertinoCaption('CupertinoSliverRefreshControl'),
        SizedBox(
          height: 160,
          child: CustomScrollView(
            physics: const BouncingScrollPhysics(
              parent: AlwaysScrollableScrollPhysics(),
            ),
            slivers: <Widget>[
              CupertinoSliverRefreshControl(onRefresh: () async {}),
              SliverList(
                delegate: SliverChildBuilderDelegate(
                  (context, index) => Container(
                    height: 32,
                    padding: const EdgeInsets.symmetric(horizontal: 16),
                    alignment: Alignment.centerLeft,
                    child: Text(
                      'Refresh row ${index + 1}',
                      style: _cupertinoTextStyle(context)
                          .copyWith(fontSize: 12),
                    ),
                  ),
                  childCount: 8,
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
