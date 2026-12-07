import Foundation
import Testing

/// What a request says before the tap is drawn in the app's own views, which no test here draws as text, so the lines are read from the source: each of the two
/// sentences of the plan is shown only when its orgs are there, and the one for a first device says the org has no device yet.
@Suite("The request card says which orgs a first device is added to")
struct FirstDevicePlanLinesGuardTests {
    private static func collapsed(_ relative: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    @Test("the sentence of the orgs that lack the key is drawn for those orgs, and the one of the orgs with no device for those")
    func lines() throws {
        let view = try Self.collapsed("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift")
        #expect(view.contains("if !plan.adds.isEmpty { Text(Ja.Devices.Plan.adds(plan.adds))"))
        #expect(view.contains("if !plan.addsFirst.isEmpty { Text(Ja.Devices.Plan.firsts(plan.addsFirst))"))
    }

    @Test("the button is drawn only with a plan that can be approved, and approves the plan it is drawn with, which the list passes on with the request")
    func buttonApprovesWhatIsShown() throws {
        let view = try Self.collapsed("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift")
        #expect(view.contains("} else if let plan, plan.canApprove, held == nil || failure != nil { Button { onConfirm(plan) } label: {"))
        #expect(view.contains(") { shown in onConfirm(request, shown) }"))
        #expect(view.contains("onConfirm: { request, shown in Task { await store.confirm(request, shown: shown) } },"))
    }
}
