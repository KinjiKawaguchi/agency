#if canImport(SwiftUI)
import SwiftUI

/// The screen of a settings row: it scrolls by itself, and its blocks are told apart by a hairline and space, with no grouped form behind them (no card fill, no frame).
public struct SettingsPage<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) { self.content = content() }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 2 * Theme.spacing) { content }
                .padding(Theme.gutter)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// A block of a settings screen: an optional heading, its lines (each with a hairline above it), and an optional sentence under them.
public struct SettingsBlock<Content: View>: View {
    private let heading: String?
    private let footer: String?
    private let content: Content

    public init(heading: String? = nil, footer: String? = nil, @ViewBuilder content: () -> Content) {
        self.heading = heading
        self.footer = footer
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let heading {
                Text(heading).font(.footnote.weight(.bold)).foregroundStyle(.secondary).padding(.leading, Theme.rowInset).accessibilityAddTraits(.isHeader)
            }
            VStack(spacing: 0) { content }
            if let footer {
                Text(footer).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.leading, Theme.rowInset)
            }
        }
    }
}

/// One line of a block: its content, with the hairline above it and the room a row of the list has.
public struct SettingsLine<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) { self.content = content() }

    public var body: some View {
        content.padding(.horizontal, Theme.rowInset).card()
    }
}

/// A switch in a line: its words at the left and the switch at the right, the same on every platform.
public struct SettingsSwitch<Label: View>: View {
    private let isOn: Binding<Bool>
    private let label: Label

    public init(isOn: Binding<Bool>, @ViewBuilder label: () -> Label) {
        self.isOn = isOn
        self.label = label()
    }

    public var body: some View {
        // The words stand at the left and the switch at the right end, on a Mac as on a phone (a switch on a Mac sits beside its words otherwise).
        SettingsLine {
            HStack(spacing: 10) {
                label.frame(maxWidth: .infinity, alignment: .leading)
                Toggle(isOn: isOn) { label }.labelsHidden().toggleStyle(.switch)
            }
            .accessibilityElement(children: .combine)
        }
    }
}

/// A line that does something that cannot be taken back or leaves: its words in the danger color, with no button shape.
public struct SettingsDestructiveLine: View {
    private let title: String
    private let action: () -> Void

    public init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    public var body: some View {
        SettingsLine { Button(title, role: .destructive, action: action).buttonStyle(.plain).foregroundStyle(Theme.danger).wrapping() }
    }
}

extension SettingsSwitch where Label == Text {
    public init(_ title: String, isOn: Binding<Bool>) {
        self.init(isOn: isOn) { Text(title) }
    }
}
#endif
