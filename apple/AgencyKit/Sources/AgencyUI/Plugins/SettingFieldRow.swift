#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// A setting of the plugin in the settings sheet (the owner's mock, 「プラグインの設定」): its name and the field for its kind (a line, a URL, a whole number, lines with their count, or a
/// menu of the words the plugin lists), what stands when nothing is typed, and why a value is not taken.
struct SettingFieldRow: View {
    @Binding var field: SettingField
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(field.label).font(.body.weight(.semibold)).wrapping()
            control
            if let problem = field.problem {
                Text(Ja.PluginSettings.problem(problem)).font(.footnote).wrapping().notice(Theme.warning)
            } else if field.kind != .choice, let standing = field.standing, field.entry.isEmpty {
                Text(Ja.PluginSettings.standing(standing)).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
        .padding(.vertical, 6)
    }

    @ViewBuilder
    private var control: some View {
        switch field.kind {
        case .lines: lines
        case .choice: choice
        case .text, .url, .integer: line
        }
    }

    private var line: some View {
        TextField(Ja.PluginSettings.none, text: $field.entry)
            .focused($isFocused)
            .roundField(focused: $isFocused, minHeight: 44)
            .autocorrectionDisabled()
            #if os(iOS)
            .keyboardType(field.kind == .integer ? .numbersAndPunctuation : field.kind == .url ? .URL : .default)
            .textInputAutocapitalization(.never)
            #endif
            .accessibilityLabel(field.label)
    }

    private var lines: some View {
        VStack(alignment: .leading, spacing: 4) {
            TextEditor(text: $field.entry)
                .focused($isFocused)
                .scrollContentBackground(.hidden)
                .font(.body)
                .frame(minHeight: 88)
                .padding(.horizontal, Theme.gutter - 5)
                .padding(.vertical, 6)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
                .accessibilityLabel(field.label)
            Text(Ja.PluginSettings.linesHint + " · " + Ja.PluginSettings.lineCount(field.lineCount)).font(.footnote).foregroundStyle(.secondary)
        }
    }

    private var choice: some View {
        Picker(field.label, selection: $field.entry) {
            Text(field.standing.map(Ja.PluginSettings.standing) ?? Ja.PluginSettings.none).tag("")
            ForEach(field.choices, id: \.self) { word in Text(word).tag(word) }
        }
        .labelsHidden()
        .pickerStyle(.menu)
        .frame(minHeight: 44, alignment: .leading)
    }
}
#endif
