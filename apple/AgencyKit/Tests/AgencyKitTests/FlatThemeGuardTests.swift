import Foundation
import Testing

/// The shared style carries the owner's flat rules (agency#1538): one small radius, no shadow, no pill, a section without a frame or a fill, a notice as a rule. The views are
/// not drawn on Linux, so the source is read here, as `SignatureSheetGuardTests` does; `FlatStyleSnapshotTests` reads the pixels on a Mac. This guard holds the shared style
/// and the views that already say their notice as a rule; a screen of its own is made flat by its own issue, which adds its lines here.
@Suite("The shared style is flat")
struct FlatThemeGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func source(_ path: String) -> String {
        let text = (try? String(contentsOf: root().appendingPathComponent(path), encoding: .utf8)) ?? ""
        return TicketsScreenGuardTests.code(text)
    }

    private static let theme = "AgencyKit/Sources/AgencyUI/Theme.swift"

    /// What the style has to say, each with why.
    static let required: [(code: String, why: String)] = [
        ("static let controlCorner = Capsule()", "what is pressed or typed on one line is fully round"),
        ("static let panelCorner: CGFloat = 20", "what holds more has 20 point corners"),
        ("static let rowCorner: CGFloat = 4", "the selected row keeps its own small rounding"),
        ("static let barCorner: CGFloat = 2", "a bar keeps its own small rounding"),
        ("static let ruleWidth: CGFloat = 3", "a notice and the selected row have a thin rule"),
        ("static let underline: CGFloat = 2", "the tab that is shown has a 2 point underline"),
        ("static let gaugeFrame = Color.primary.opacity(0.45)", "the frame of a gauge's track is darker than a hairline"),
        ("func card() -> some View {", "a section"),
        ("func card(selected: Bool) -> some View {", "a row that can be the open one"),
        ("func notice(_ color: Color) -> some View {", "a notice is a rule"),
        ("in: Theme.controlCorner)", "a tag is round as a control is"),
        ("overlay(alignment: .top) { Theme.hairline.frame(height: 1) }", "a section is told by a hairline above it"),
        ("overlay(alignment: .leading) { color.frame(width: Theme.ruleWidth) }", "a notice has its rule at the left"),
        ("if selected { Color.accentColor.frame(width: Theme.ruleWidth) .clipShape(UnevenRoundedRectangle(topLeadingRadius: Theme.rowCorner, bottomLeadingRadius: Theme.rowCorner)) }", "the selected row has a rule at its left, rounded as its fill is"),
    ]

    /// What the shared style never says: a pill, a shadow, a frame or a fill around a section.
    static let forbidden: [(code: String, why: String)] = [
        ("Theme.tagCorner", "no radius of the old two"),
        (".shadow(", "no shadow"),
        (".stroke(", "no frame"),
        ("Theme.card,", "a section has no fill"),
        ("cornerRadius: 12", "a radius is one of the tokens"),
        ("cornerRadius: 10", "a radius is one of the tokens"),
    ]

    /// The views that say a notice, each of which says it as a rule and draws no box of its own.
    static let notices = [
        "AgencyKit/Sources/AgencyUI/FailedRegion.swift",
        "AgencyKit/Sources/AgencyUI/Desk/RecoveryBanner.swift",
        "AgencyKit/Sources/AgencyUI/Inbox/ExplanationChangedNotice.swift",
    ]

    /// The screens and pages that switch between views, each through `UnderlineTabs`, never a segmented picker or a pill.
    static let switches = [
        "AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift",
        "AgencyKit/Sources/AgencyUI/Results/ResultsScreen.swift",
        "AgencyKit/Sources/AgencyUI/Costs/CostsContent.swift",
        "AgencyKit/Sources/AgencyUI/Outcomes/OutcomesContent.swift",
        "AgencyKit/Sources/AgencyUI/Evaluation/EvaluationContent.swift",
        "AgencyKit/Sources/AgencyUI/Evaluation/NodeSpeedView.swift",
        "AgencyKit/Sources/AgencyUI/Settings/VoiceLanguageTabs.swift",
    ]

    /// The screens whose bars are `GaugeBar`s, each of which draws no capsule track of its own.
    static let bars = [
        "AgencyKit/Sources/AgencyUI/Overview/FundingCard.swift",
        "AgencyKit/Sources/AgencyUI/Evaluation/EffortSection.swift",
    ]

    static func missing(_ code: String, of required: [(code: String, why: String)]) -> [String] {
        required.filter { !code.contains($0.code) }.map(\.why)
    }

    static func present(_ code: String, of forbidden: [(code: String, why: String)]) -> [String] {
        forbidden.filter { code.contains($0.code) }.map(\.why)
    }

    @Test("the shared style says the flat rules")
    func themeSaysThem() {
        let code = Self.source(Self.theme)
        #expect(Self.missing(code, of: Self.required).isEmpty, "\(Self.missing(code, of: Self.required))")
    }

    @Test("the shared style has no pill, shadow, frame or fill")
    func themeHasNone() {
        let code = Self.source(Self.theme)
        #expect(Self.present(code, of: Self.forbidden).isEmpty, "\(Self.present(code, of: Self.forbidden))")
    }

    @Test("each notice is a rule, with no box of its own")
    func noticesAreRules() {
        for path in Self.notices {
            let code = Self.source(path)
            #expect(code.contains(".notice("), "\(path) says its notice as a rule")
            #expect(!code.contains("RoundedRectangle") && !code.contains(".stroke(") && !code.contains(".card()"), "\(path) draws no box")
        }
    }

    @Test("the screens switch between their views by underlined tabs, not by a segmented picker or a pill")
    func switchesAreUnderlined() {
        for path in Self.switches {
            let code = Self.source(path)
            #expect(code.contains("UnderlineTabs("), "\(path) switches by underlined tabs")
            #expect(code.contains("label: Ja."), "\(path) names its tabs for VoiceOver, as the picker it replaced did")
            #expect(!code.contains(".pickerStyle(.segmented)") && !code.contains("PeriodStyle") && !code.contains("Capsule("), "\(path) has no segmented picker and no pill")
        }
        let tabs = Self.source("AgencyKit/Sources/AgencyUI/UnderlineTabs.swift")
        #expect(tabs.contains("Color.primary.frame(height: Theme.underline)") && tabs.contains("Theme.hairline.frame(height: 1)"), "the underline, and the hairline under all")
        #expect(tabs.contains("ViewThatFits(in: .horizontal)") && tabs.contains("ScrollView(.horizontal, showsIndicators: false)"), "tabs that do not fit in equal shares scroll")
        #expect(tabs.contains("proxy.scrollTo(selection, anchor: .center)") && tabs.contains("proxy.scrollTo(shown, anchor: .center)"), "and the shown tab is kept in view")
        #expect(tabs.contains("Text(title(item)).font(.subheadline.weight(.bold)).lineLimit(1).hidden()"), "a tab keeps the room of its word in bold, so that choosing one moves none")
        #expect(tabs.contains("ForEach(items, id: \\.self) { other in Text(title(other)).font(.subheadline.weight(.bold)).lineLimit(1).hidden() }"), "and in equal shares the room of the widest word, so that a row that is too narrow for it scrolls")
        #expect(!tabs.contains("minimumScaleFactor"), "a word is never shrunk to fit: the row scrolls instead")
        #expect(tabs.contains("accessibilityElement(children: .contain).accessibilityLabel(label)"), "the group of tabs has a name")
        #expect(!tabs.contains("Capsule(") && !tabs.contains("RoundedRectangle") && !tabs.contains(".background("), "no pill, tray or fill behind a tab")
    }

    @Test("the bars of the funding card, the allocation rows and the budget meters are gauges that show their whole")
    func barsAreGauges() {
        for path in Self.bars {
            let code = Self.source(path)
            #expect(code.contains("GaugeBar("), "\(path) draws its bars as gauges")
            #expect(!code.contains("Capsule(") && !code.contains("UsageBar"), "\(path) has no capsule track of its own")
        }
        let gauge = Self.source("AgencyKit/Sources/AgencyUI/GaugeBar.swift")
        for (code, why) in [
            ("min(max(value, 0), 1)", "a value past the end fills the frame and no more"),
            ("ForEach([0.25, 0.5, 0.75], id: \\.self)", "a tick at each quarter"),
            ("strokeBorder(Theme.gaugeFrame, lineWidth: 1)", "the track is framed"),
            ("fill.opacity(0.35)", "the pace is a paler fill"),
        ] {
            #expect(gauge.contains(code), "\(why)")
        }
        #expect(!gauge.contains("Capsule("), "a gauge is nearly square")
    }

    @Test("the guard names what is missing and what is present, and nothing else")
    func guardWorks() {
        #expect(Self.missing("static let controlCorner = Capsule()", of: [Self.required[0], Self.required[1]]) == ["what holds more has 20 point corners"])
        #expect(Self.missing("", of: []).isEmpty)
        #expect(Self.present("x.background(color, in: RoundedRectangle(cornerRadius: Theme.tagCorner))", of: Self.forbidden) == ["no radius of the old two"])
        #expect(Self.present("x.padding(8)", of: Self.forbidden).isEmpty)
    }
}
