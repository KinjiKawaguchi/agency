import Foundation
import Testing

/// The versions each node holds reach the org screen through lines of SwiftUI files and of the app, which no test on Linux compiles: the app makes the store, the page asks the node for it
/// for the org it shows and again while it is shown, and the tree draws it under its rows. The source is read here, as `TicketsScreenGuardTests` does (agency#4288).
@Suite("The org screen draws the versions each node holds")
struct ConvergenceWiringGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func code(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: root().appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the app makes the store on the home node's client and the kit carries it")
    func made() throws {
        #expect(try Self.code("Shared/Native/NativeSession.swift").contains("convergence: ConvergenceStore(source: client)"))
        #expect(try Self.code("AgencyKit/Sources/AgencyModel/OrgUnits/UnitPageKit.swift").contains("self.convergence = convergence"))
    }

    @Test("the page reads the org it shows, again every poll while it is shown, and gives the tree the section for that org")
    func asked() throws {
        let page = try Self.code("AgencyKit/Sources/AgencyUI/OrgUnits/UnitsPage.swift")
        #expect(page.contains(".task(id: org) { while !Task.isCancelled { await unitPage.convergence?.refresh(org: org) try? await Task.sleep(for: .seconds(Ja.Loading.pollSeconds)) } }"))
        #expect(page.contains("footer: unitPage.convergence.map { AnyView(ConvergenceSection(store: $0, org: org)) }"))
    }

    @Test("the tree draws it under its rows, in the scroll and outside the canvas that slides")
    func underTheRows() throws {
        let tree = try Self.code("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTreeView.swift")
        #expect(tree.contains("ScrollView { VStack(alignment: .leading, spacing: 0) { canvas(width: geometry.size.width) footer } }"))
    }

    @Test("a late node is drawn in red, from the node's own word, and the failed read has a button that reads again")
    func drawn() throws {
        let view = try Self.code("AgencyKit/Sources/AgencyUI/OrgUnits/ConvergenceView.swift")
        #expect(view.contains("Rectangle().fill(node.isLate ? Theme.danger : Theme.hairline)"))
        #expect(view.contains(".foregroundStyle(node.isLate ? Theme.danger : Color.primary)"))
        #expect(view.contains("Button(Ja.Loading.tryAgain) { Task { await store.reload(org: org) } }"))
        #expect(view.contains("if body != .hidden {"), "an org the node shows nothing for gets no title")
    }
}
