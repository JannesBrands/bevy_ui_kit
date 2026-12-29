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
  'cupertino_checkbox_disabled_checked': (_) => const CupertinoCheckbox(
        value: true,
        onChanged: null,
      ),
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
};
