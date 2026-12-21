#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A rule of a plugin and the field of its limit in the settings sheet (the owner's mock, 「守る決まり」): the rule's name, what it measures and which side keeps it, the figure with its
/// unit (and for a duration the unit to type it in), what stands when none is typed, why a figure is not taken, and the button that decides or removes the limit.
struct RuleLimitRow: View {
    @Binding var field: RuleLimitField
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(field.label).font(.body.weight(.semibold)).wrapping()
            Text(Ja.PluginLimits.caption(measure: field.measure, kind: field.kind)).font(.footnote).foregroundStyle(.secondary).wrapping()
            entry
            if let problem = field.problem {
                Text(Ja.PluginLimits.problem(problem)).font(.footnote).wrapping().notice(Theme.warning)
            } else if let standing = field.standing, !field.hasEntry {
                Text(Ja.PluginLimits.standing(PanelRules.figureText(unit: field.measure.rawValue, value: standing))).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            action
        }
        .padding(.vertical, 6)
    }

    private var entry: some View {
        HStack(spacing: 8) {
            TextField(Ja.PluginLimits.none, text: $field.entry)
                .focused($isFocused)
                .roundField(focused: $isFocused, minHeight: 44)
                .frame(maxWidth: 220)
                .autocorrectionDisabled()
                #if os(iOS)
                .keyboardType(.decimalPad)
                #endif
                .accessibilityLabel(field.label)
            if field.measure == .seconds {
                Picker(Ja.PluginLimits.durationLabel, selection: $field.duration) {
                    ForEach(LimitEntry.Unit.allCases, id: \.self) { unit in Text(Ja.PluginLimits.unit(unit)).tag(unit) }
                }
                .labelsHidden()
                .pickerStyle(.menu)
                .frame(minHeight: 44)
            } else if let suffix = Ja.PluginLimits.suffix(of: field.measure) {
                Text(suffix).font(.body).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
    }

    @ViewBuilder
    private var action: some View {
        if field.hasEntry {
            Button(Ja.PluginLimits.remove) { field.entry = "" }
                .buttonStyle(.bordered)
                .frame(minHeight: 44)
        } else {
            Button(Ja.PluginLimits.decide) { isFocused = true }
                .buttonStyle(.bordered)
                .frame(minHeight: 44)
        }
    }
}
#endif
