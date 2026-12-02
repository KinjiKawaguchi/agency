import Foundation
import Testing

/// The unit tree screen draws the model's rows and nothing the node has not given (agency#1577): a state dot only for a state the teams' views gave, never idle in place of one,
/// a placeholder while they are read, the model's slide, stack and level words, and the page of a unit with no tab until a tab slice makes it available. The views are SwiftUI,
/// which no test here compiles, so the source is read, as `UnitPageGuardTests` does.
@Suite("The unit tree screen draws the model's rows")
struct UnitTreeGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/OrgUnits/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("UnitsPage.swift", "let rows = UnitLayout.rows(", "the rows are the model's: the slide, the stack and the 20 at a time are tested there"),
        ("UnitsPage.swift", "of: tree, folded: folded[org, default: []], limits: limits[org, default: [:]],", "the rows are of what the viewer folded and asked to see more of, kept by org"),
        ("UnitsPage.swift", "if !now.insert(unit).inserted { now.remove(unit) }", "a unit that is folded is opened by the same tap"),
        ("UnitsPage.swift", "now[unit, default: UnitLayout.page] += UnitLayout.page", "each ask for more adds one page of children"),
        ("UnitsPage.swift", "let states = store.memberStates(of: org)", "a member's state is what the teams of the org say"),
        ("UnitsPage.swift", "isReadingStates: store.isReadingStates(of: org)", "a dot not there yet is a placeholder while the teams are read"),
        ("UnitsPage.swift", "access: { _ in .none }", "the page of a unit offers no tab until the slice of that tab makes it available (agency#1578)"),
        ("UnitsPage.swift", "case .loading, nil: UnitsLoadingView()", "the tree is loading until the node answers, never empty"),
        ("UnitsPage.swift", "case .failed(let reason): FailedRegion(what: Ja.OrgUnits.what,", "a failed read says so in its own region"),
        ("UnitsPage.swift", "static let splitFrom: CGFloat = 720", "the page stands beside the tree from 720 points"),
        ("UnitsPage.swift", "tree.navigationDestination(isPresented:", "on a phone the page is pushed over the tree"),
        ("UnitTreeView.swift", "shift = CGFloat(UnitLayout.shift(depth: row.depth, indent: Double(Self.indent)))", "the tree slides left by the model's shift for the row being read"),
        ("UnitTreeView.swift", "UnitLayout.stack(of: path(of: reading.unit, isOnItsUnitsWay: reading.isOnItsUnitsWay))", "the units above the row at the top are the model's stack"),
        ("UnitTreeView.swift", "let first = UnitLayout.firstVisible(", "the row at the top is the model's first visible one"),
        ("UnitTreeView.swift", "Ja.OrgUnits.moreAbove(above.hidden)", "the levels above the stack are counted"),
        ("UnitTreeRows.swift", "if let state = member.state { MarkedIcon(name: name, state: state.mark)", "a dot is drawn only for a state the teams gave"),
        ("UnitTreeRows.swift", "} else if isReadingStates {", "a state that is not there yet is a placeholder only while the teams are read"),
        ("UnitTreeRows.swift", "if member.isLead { Tag(text: Ja.OrgUnits.head) }", "the head of a place is told"),
        ("UnitTreeRows.swift", "if member.isCopy { Tag(text: Ja.OrgUnits.also,", "a member drawn here only because they head it is told"),
        ("UnitTreeRows.swift", "if let agent = member.talk { IconButton(name: .chat)", "the talk bubble is only for an agent the node lists a conversation for"),
        ("UnitTreeRows.swift", "if depth >= UnitLayout.saysLevelFrom {", "a deep row says its level, since the steps no longer do"),
        ("UnitTreeRows.swift", "case .unknown: Color.clear.frame(width: 20, height: 20)", "a member of a kind this app does not know is not taken for a person"),
    ]

    @Test("every line that draws the tree from the model's rows is there")
    func linesAreThere() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("no state stands in for one the node did not give, and no zero for a count the node did not")
    func noStandIns() throws {
        for file in ["UnitsPage.swift", "UnitTreeView.swift", "UnitTreeRows.swift"] {
            let code = try Self.code(file)
            // The geometry of the tree's scrolling is not a value of the node, so `UnitTreeView` may default a measure to 0.
            let banned = ["?? .idle", "?? .working", "?? .away"] + (file == "UnitTreeView.swift" ? [] : ["?? 0", "|| 0"])
            for forbidden in banned {
                #expect(!code.contains(forbidden), "\(file) has \(forbidden)")
            }
        }
    }
}
