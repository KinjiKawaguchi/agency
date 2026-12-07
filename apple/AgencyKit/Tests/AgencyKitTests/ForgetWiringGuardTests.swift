import Foundation
import Testing

/// Forgetting a home node deletes the decisions and the messages to agents kept for its host, so the owner is told what that is first (agency#1493). The app target is
/// not compiled on Linux, so the source is read here, as `SignatureSheetGuardTests` does: the store forgets only a node whose kept decisions and messages are what the owner was told, the
/// protocol has no forget without that, the confirmation and the alert are worded from what is kept, and a changed count asks again instead of deleting.
@Suite("Forgetting a node tells what is lost first")
struct ForgetWiringGuardTests {
    private static func code(_ path: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    private static func flat(_ text: String) -> String { text.split(whereSeparator: \.isWhitespace).joined(separator: " ") }

    @Test("the store deletes only when what is kept is what the owner was told, and reads what is kept from the host's file")
    func store() throws {
        let code = Self.flat(try Self.code("Shared/HomeNodeStore.swift"))
        #expect(code.contains("func forget(_ node: HomeNodeURL, confirmed: KeptForForget) -> Bool { guard kept(forgetting: node) == confirmed else { return false }"))
        #expect(code.contains("decisions: KeptCount(reading: { try FileOutboxStorage(host: node.host).readWithoutMoving() })"), "counting moves nothing aside")
        #expect(code.contains("messages: KeptCount(reading: { try FileMessageOutboxStorage(host: node.host).readWithoutMoving() })"), "nor the messages' file")
        #expect(code.contains("guard next.forget(node) else { return .none }"))
        #expect(!code.contains("func forget(_ node: HomeNodeURL) {"), "no forget that skips the check")
    }

    @Test("counting reads the file without moving it, a file that cannot be decoded throws, and forgetting removes the file kept aside too")
    func storages() throws {
        let decisions = Self.flat(try Self.code("Shared/Native/FileOutboxStorage.swift"))
        #expect(decisions.contains("func readWithoutMoving() throws -> [PendingDecision] { let data: Data do { data = try Data(contentsOf: url) } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile { return [] } return try JSONDecoder().decode([PendingDecision].self, from: data) }"))
        let aside = "static func forget(host: String) { try? FileManager.default.removeItem(at: url(host: host)) try? FileManager.default.removeItem(at: url(host: host).appendingPathExtension(\"corrupt\")) }"
        #expect(decisions.contains(aside), "the decisions' file and the one kept aside")
        let messages = Self.flat(try Self.code("Shared/Native/FileMessageOutboxStorage.swift"))
        #expect(messages.contains("func readWithoutMoving() throws -> [PendingMessage] { let data: Data do { data = try Data(contentsOf: url) } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile { return [] } return try Self.decoder.decode([PendingMessage].self, from: data) }"))
        #expect(messages.contains(aside), "the messages' file and the one kept aside")
    }

    @Test("the protocol and the Mac's model have no forget without what the owner was told")
    func protocolShape() throws {
        let switching = Self.flat(try Self.code("Shared/Native/HomeNodeSwitching.swift"))
        #expect(switching.contains("func forget(_ node: HomeNodeURL, confirmed: KeptForForget) -> Bool"))
        #expect(!switching.contains("func forget(_ node: HomeNodeURL)\n") && !switching.contains("func forget(_ node: HomeNodeURL) "))
        let mac = Self.flat(try Self.code("Mac/MacAppModel.swift"))
        #expect(mac.contains("func forget(_ node: HomeNodeURL, confirmed: KeptForForget) -> Bool { store.forget(node, confirmed: confirmed) }"))
    }

    @Test("the confirmation and the alert are worded from what is kept, read when they open, and every forget goes through the check")
    func view() throws {
        let code = Self.flat(try Self.code("Shared/Native/HomeNodeSwitcherSections.swift"))
        #expect(code.contains("Ja.HomeNodes.forgetMessage(entry.url.host, kept: told)"))
        #expect(code.contains("Ja.HomeNodes.forgetConfirm(kept: told)"))
        #expect(code.contains("Ja.HomeNodes.stopFailedMessage(entry.url.host, kept: told)"))
        #expect(code.contains("Ja.HomeNodes.forgetAnyway(kept: told)"))
        #expect(code.contains("told = nodes.kept(forgetting: entry.url) forgetting = entry"), "the confirmation opens with what is kept now")
        #expect(code.contains("told = nodes.kept(forgetting: entry.url) cannotStopPush = entry"), "so does the alert")
        #expect(code.contains("guard !nodes.forget(entry.url, confirmed: told) else { return } Task { @MainActor in ask(entry) }"), "a changed count asks again")
        #expect(code.components(separatedBy: "nodes.forget(").count - 1 == 1, "the one forget is the checked one")
        #expect(code.contains("if entry.source == .added { forgetButton(entry).buttonStyle(.plain)"), "a node the owner added has its forget in sight on its line, not behind a swipe that only a list has")
    }
}
