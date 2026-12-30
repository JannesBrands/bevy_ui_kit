import 'package:cupertino_ui/cupertino_ui.dart';

/// The widget of every Cupertino case in `cases.json` (the cases whose
/// `system` is `cupertino`).
///
/// Only stock widgets with their defaults belong here, like
/// `cases.dart`: a widget styled until it looks like the kit hides the
/// difference that this test has to find.
final Map<String, WidgetBuilder> cupertinoCases = <String, WidgetBuilder>{
  'control_cupertino_text': (BuildContext context) => Text(
    'Hamburgefonstiv 123',
    style: CupertinoTheme.of(context).textTheme.textStyle,
  ),
  'cupertino_button_plain': (_) =>
      CupertinoButton(onPressed: () {}, child: const Text('Save')),
  'cupertino_button_filled': (_) =>
      CupertinoButton.filled(onPressed: () {}, child: const Text('Save')),
  'cupertino_button_tinted': (_) =>
      CupertinoButton.tinted(onPressed: () {}, child: const Text('Save')),
  'cupertino_button_disabled': (_) =>
      CupertinoButton.filled(onPressed: null, child: const Text('Save')),
  'cupertino_switch': (_) {
    bool value = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => CupertinoSwitch(
        value: value,
        onChanged: (bool newValue) => setState(() => value = newValue),
      ),
    );
  },
  'cupertino_checkbox': (_) {
    bool value = false;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoCheckbox(
            value: value,
            onChanged: (bool? newValue) =>
                setState(() => value = newValue ?? false),
          ),
    );
  },
  'cupertino_checkbox_disabled_checked': (_) =>
      const CupertinoCheckbox(value: true, onChanged: null),
  'cupertino_radio': (_) {
    int? selected;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => RadioGroup<int>(
        groupValue: selected,
        onChanged: (int? newValue) => setState(() => selected = newValue),
        child: const CupertinoRadio<int>(value: 0),
      ),
    );
  },
  'cupertino_activity_indicator': (_) => const CupertinoActivityIndicator(),
  'cupertino_list_base': (_) => CupertinoListSection(
    header: const Text('Connectivity'),
    children: <Widget>[
      CupertinoListTile(
        title: const Text('Wi-Fi'),
        subtitle: const Text('Home network'),
        leading: const Icon(CupertinoIcons.wifi),
        additionalInfo: const Text('On'),
        trailing: const CupertinoListTileChevron(),
        onTap: () {},
      ),
      CupertinoListTile(
        title: const Text('Bluetooth'),
        leading: const Icon(CupertinoIcons.bluetooth),
        additionalInfo: const Text('Off'),
        trailing: const CupertinoListTileChevron(),
        onTap: () {},
      ),
    ],
  ),
  'cupertino_list_inset_grouped': (_) => CupertinoListSection.insetGrouped(
    footer: const Text('Changes apply immediately'),
    children: <Widget>[
      CupertinoListTile.notched(
        title: const Text('General'),
        subtitle: const Text('Software Update'),
        leading: const Icon(CupertinoIcons.settings),
        additionalInfo: const Text('On'),
        trailing: const CupertinoListTileChevron(),
        onTap: () {},
      ),
      CupertinoListTile.notched(
        title: const Text('Privacy & Security'),
        subtitle: const Text('Location, Tracking'),
        leading: const Icon(CupertinoIcons.lock),
        trailing: const CupertinoListTileChevron(),
        onTap: () {},
      ),
    ],
  ),
  // The implied back button only appears on a route that can pop
  // (`cupertino/nav_bar.dart` route checks), so the bar sits on a
  // second, initially pushed route over a dummy first route.
  'cupertino_navigation_bar': (_) => Navigator(
    onGenerateInitialRoutes: (NavigatorState state, String initialRoute) =>
        <Route<dynamic>>[
          CupertinoPageRoute<void>(
            builder: (BuildContext context) =>
                const CupertinoPageScaffold(child: SizedBox.shrink()),
          ),
          CupertinoPageRoute<void>(
            builder: (BuildContext context) => const CupertinoPageScaffold(
              navigationBar: CupertinoNavigationBar(
                middle: Text('Settings'),
                previousPageTitle: 'Home',
                trailing: Icon(CupertinoIcons.plus),
              ),
              child: SizedBox.shrink(),
            ),
          ),
        ],
  ),
  // A plain button that presents the alert as a dialog route, like a
  // host app would: the entry shots time the route's spring.
  'cupertino_alert_dialog': (_) => Builder(
    builder: (BuildContext context) => CupertinoButton(
      onPressed: () => showCupertinoDialog<void>(
        context: context,
        builder: (BuildContext dialogContext) => CupertinoAlertDialog(
          title: const Text('Delete this file?'),
          content: const Text('This action cannot be undone.'),
          actions: <Widget>[
            CupertinoDialogAction(
              onPressed: () => Navigator.of(dialogContext).pop(),
              isDefaultAction: true,
              child: const Text('Cancel'),
            ),
            CupertinoDialogAction(
              onPressed: () => Navigator.of(dialogContext).pop(),
              isDestructiveAction: true,
              child: const Text('Delete'),
            ),
          ],
        ),
      ),
      child: const Text('Show dialog'),
    ),
  ),
  'cupertino_alert_dialog_stacked': (_) => Builder(
    builder: (BuildContext context) => CupertinoButton(
      onPressed: () => showCupertinoDialog<void>(
        context: context,
        builder: (BuildContext dialogContext) => CupertinoAlertDialog(
          title: const Text('Discard this draft?'),
          content: const Text('Your changes will be lost.'),
          actions: <Widget>[
            CupertinoDialogAction(
              onPressed: () => Navigator.of(dialogContext).pop(),
              isDestructiveAction: true,
              child: const Text('Discard Draft'),
            ),
            CupertinoDialogAction(
              onPressed: () => Navigator.of(dialogContext).pop(),
              isDefaultAction: true,
              child: const Text('Keep Draft'),
            ),
            CupertinoDialogAction(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: const Text('Cancel'),
            ),
          ],
        ),
      ),
      child: const Text('Show dialog'),
    ),
  ),
  'cupertino_action_sheet': (_) => Builder(
    builder: (BuildContext context) => CupertinoButton(
      onPressed: () => showCupertinoModalPopup<void>(
        context: context,
        builder: (BuildContext sheetContext) => CupertinoActionSheet(
          title: const Text('Share this file'),
          message: const Text('Choose how to send it.'),
          actions: <Widget>[
            CupertinoActionSheetAction(
              onPressed: () => Navigator.of(sheetContext).pop(),
              child: const Text('AirDrop'),
            ),
            CupertinoActionSheetAction(
              onPressed: () => Navigator.of(sheetContext).pop(),
              child: const Text('Messages'),
            ),
          ],
          cancelButton: CupertinoActionSheetAction(
            onPressed: () => Navigator.of(sheetContext).pop(),
            child: const Text('Cancel'),
          ),
        ),
      ),
      child: const Text('Show sheet'),
    ),
  ),
  // The clear button is opt-in on a stock text field
  // (`clearButtonMode` defaults to never), so the case turns it on
  // while editing; everything else stays at the defaults.
  'cupertino_text_field': (_) => const CupertinoTextField(
    placeholder: 'Email address',
    clearButtonMode: OverlayVisibilityMode.editing,
  ),
  'cupertino_text_field_disabled': (_) => CupertinoTextField(
    controller: TextEditingController(text: 'ada@example.com'),
    placeholder: 'Email address',
    enabled: false,
  ),
  'cupertino_search_text_field': (_) => const CupertinoSearchTextField(),
  'cupertino_tab_bar': (_) {
    int current = 0;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => CupertinoTabBar(
        currentIndex: current,
        onTap: (int index) => setState(() => current = index),
        items: const <BottomNavigationBarItem>[
          BottomNavigationBarItem(
            icon: Icon(CupertinoIcons.home),
            activeIcon: Icon(CupertinoIcons.house_fill),
            label: 'Home',
          ),
          BottomNavigationBarItem(
            icon: Icon(CupertinoIcons.map),
            activeIcon: Icon(CupertinoIcons.map_fill),
            label: 'Map',
          ),
          BottomNavigationBarItem(
            icon: Icon(CupertinoIcons.bell),
            activeIcon: Icon(CupertinoIcons.bell_fill),
            label: 'Alerts',
          ),
        ],
      ),
    );
  },
  'cupertino_slider': (_) {
    double value = 0.5;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) => CupertinoSlider(
        value: value,
        onChanged: (double newValue) => setState(() => value = newValue),
      ),
    );
  },
  'cupertino_slider_disabled': (_) =>
      const CupertinoSlider(value: 0.5, onChanged: null),
  'cupertino_segmented': (_) {
    int groupValue = 0;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoSegmentedControl<int>(
            children: const <int, Widget>{
              0: Text('One'),
              1: Text('Two'),
              2: Text('Three'),
            },
            groupValue: groupValue,
            onValueChanged: (int newValue) =>
                setState(() => groupValue = newValue),
          ),
    );
  },
  'cupertino_segmented_disabled': (_) => CupertinoSegmentedControl<int>(
    children: const <int, Widget>{
      0: Text('One'),
      1: Text('Two'),
      2: Text('Three'),
    },
    groupValue: 0,
    onValueChanged: (_) {},
    disabledChildren: const <int>{0, 1, 2},
  ),
  'cupertino_sliding_segmented': (_) {
    int? groupValue = 0;
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoSlidingSegmentedControl<int>(
            children: const <int, Widget>{
              0: Text('One'),
              1: Text('Two'),
              2: Text('Three'),
            },
            groupValue: groupValue,
            onValueChanged: (int? newValue) =>
                setState(() => groupValue = newValue),
          ),
    );
  },
  'cupertino_sliding_segmented_disabled': (_) =>
      CupertinoSlidingSegmentedControl<int>(
        children: const <int, Widget>{
          0: Text('One'),
          1: Text('Two'),
          2: Text('Three'),
        },
        groupValue: 0,
        onValueChanged: (_) {},
        disabledChildren: const <int>{0, 1, 2},
      ),
  'cupertino_picker': (_) {
    final FixedExtentScrollController controller = FixedExtentScrollController(
      initialItem: 4,
    );
    return CupertinoPicker(
      scrollController: controller,
      itemExtent: 32,
      onSelectedItemChanged: (int _) {},
      children: const <Widget>[
        Text('Apple'),
        Text('Banana'),
        Text('Cherry'),
        Text('Date'),
        Text('Elderberry'),
        Text('Fig'),
        Text('Grape'),
        Text('Honeydew'),
        Text('Kiwi'),
        Text('Lemon'),
        Text('Mango'),
        Text('Nectarine'),
      ],
    );
  },
  'cupertino_picker_magnifier': (_) {
    final FixedExtentScrollController controller = FixedExtentScrollController(
      initialItem: 4,
    );
    return CupertinoPicker(
      scrollController: controller,
      itemExtent: 32,
      useMagnifier: true,
      magnification: 1.1,
      onSelectedItemChanged: (int _) {},
      children: const <Widget>[
        Text('Apple'),
        Text('Banana'),
        Text('Cherry'),
        Text('Date'),
        Text('Elderberry'),
        Text('Fig'),
        Text('Grape'),
        Text('Honeydew'),
        Text('Kiwi'),
        Text('Lemon'),
        Text('Mango'),
        Text('Nectarine'),
      ],
    );
  },
  'cupertino_picker_magnifier_rest': (_) {
    final FixedExtentScrollController controller = FixedExtentScrollController(
      initialItem: 1,
    );
    return CupertinoPicker(
      scrollController: controller,
      itemExtent: 32,
      useMagnifier: true,
      magnification: 1.5,
      onSelectedItemChanged: (int _) {},
      children: const <Widget>[Text('May'), Text('June'), Text('July')],
    );
  },
  'cupertino_date_picker': (_) {
    DateTime value = DateTime(2024, 6, 15, 12, 30);
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoDatePicker(
            mode: CupertinoDatePickerMode.date,
            initialDateTime: value,
            onDateTimeChanged: (DateTime newValue) =>
                setState(() => value = newValue),
          ),
    );
  },
  'cupertino_date_picker_time': (_) {
    DateTime value = DateTime(2024, 6, 15, 14, 30);
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoDatePicker(
            mode: CupertinoDatePickerMode.time,
            initialDateTime: value,
            onDateTimeChanged: (DateTime newValue) =>
                setState(() => value = newValue),
          ),
    );
  },
  'cupertino_date_picker_datetime': (_) {
    DateTime value = DateTime(2024, 6, 15, 14, 30);
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoDatePicker(
            mode: CupertinoDatePickerMode.dateAndTime,
            initialDateTime: value,
            onDateTimeChanged: (DateTime newValue) =>
                setState(() => value = newValue),
          ),
    );
  },
  'cupertino_timer_picker': (_) {
    Duration value = const Duration(hours: 1, minutes: 23, seconds: 45);
    return StatefulBuilder(
      builder: (BuildContext context, StateSetter setState) =>
          CupertinoTimerPicker(
            mode: CupertinoTimerPickerMode.hms,
            initialTimerDuration: value,
            onTimerDurationChanged: (Duration newValue) =>
                setState(() => value = newValue),
          ),
    );
  },
};
