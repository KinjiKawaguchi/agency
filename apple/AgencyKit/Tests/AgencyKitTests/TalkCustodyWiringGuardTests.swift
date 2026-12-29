import Foundation
import Testing

/// Who may write to a team's agents reaches the unit's page through a line of the app, which no test on Linux compiles. The source is read here, as `TicketsScreenGuardTests` does.
@Suite("The unit's page is given who may write to a team")
struct TalkCustodyWiringGuardTests {
    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var root = URL(fileURLWithPath: file)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: root.appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the app makes the store on the home node's client and the kit carries it")
    func made() throws {
        #expect(try Self.code("Shared/Native/NativeSession.swift").contains("talkCustody: TalkCustodyStore(source: client)"))
        #expect(try Self.code("AgencyKit/Sources/AgencyModel/OrgUnits/UnitPageKit.swift").contains("self.talkCustody = talkCustody"))
    }
}
