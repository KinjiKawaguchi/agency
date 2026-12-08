import Foundation
import Testing

/// What the app target does for moving a key (`KeyMover` is tested in the package): where the staged key waits, that the loader never looks there, that its handle is kept
/// under the kind's account before the staged one goes, that the person is offered the move only for a key made to take the biometry alone, and that the session is started
/// again with the new key only when it is the one in use. The app target is not compiled on Linux, so the sources are read here.
@Suite("Moving a key: what the app does")
struct KeyMoveWiringGuardTests {
    private static func collapsed(_ relative: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let signer = "Shared/Native/SecureEnclaveSigner.swift"

    private static let signerLines: [(code: String, why: String)] = [
        ("private static func stagedAccount(host: String) -> String { \"staged-key.\\(host)\" }", "the staged key has an account of its own"),
        ("try service.add(key.dataRepresentation, account: stagedAccount(host: host), accessible: accessible(protection.kind))", "the staged key is kept as a key of the kind made now, so it goes when the passcode does"),
        ("if let handle = try service.read(account: stagedAccount(host: host)) { return try SecureEnclaveSigner(handle: handle, protection: protection) }", "a key staged by an earlier try is the one returned"),
        ("try service.add(handle, account: kind.account(host: host), accessible: accessible(kind)) } try service.delete(account: stagedAccount(host: host))", "the staged handle is kept under the kind's account before the staged one goes"),
        ("guard kept == handle else { throw SecureEnclaveError.otherKeyKept }", "a different key already kept there is never replaced"),
        ("try service.delete(account: KeyKind.biometryAlone.account(host: host))", "only the earlier kind's handle is deleted when the move is done"),
        ("for kind in lookedFor { try service.delete(account: kind.account(host: host)) } try service.delete(account: stagedAccount(host: host))", "making the key again, or forgetting the node, leaves no staged key"),
    ]

    @Test("the signer keeps the staged key apart, promotes it by keeping its handle first, and deletes only the earlier kind")
    func signer() throws {
        let text = try Self.collapsed(Self.signer)
        for line in Self.signerLines { #expect(text.contains(line.code), "\(line.code): \(line.why)") }
        #expect(text.components(separatedBy: "stagedAccount(host: host)").count - 1 == 5, "the staged account is read, added, promoted and deleted, and the loader's list (`lookedFor`) does not name it")
    }

    @Test("the move is offered for a key made to take the biometry alone, and for no other")
    func offered() throws {
        let session = try Self.collapsed("Shared/Native/NativeSession.swift")
        #expect(session.contains("guard let signer, let sender, protection.kind == .biometryAlone else { return nil }"))
        let row = try Self.collapsed("Shared/Shell/DevicesRow.swift")
        #expect(row.contains("if session.keyMover != nil { KeyMoveRow(model: model) } else { resetKey }"), "a working key that takes the biometry alone is moved, never deleted first: the reset is shown only where there is no move")
    }

    @Test("the node's row of the key this app had before is named only while its handle is kept next to a key of the kind made now, and the devices store is told it")
    func earlierRow() throws {
        let session = try Self.collapsed("Shared/Native/NativeSession.swift")
        #expect(session.contains("let earlierKey = signer != nil && protection.kind != .biometryAlone ? SecureEnclaveSigner.earlierPublicKey(host: homeNode.host) : nil"))
        #expect(session.contains("ownKey: signer.publicKey, isKeyInHardware: signer.ownCustody?.word == .hardware, earlierKey: earlierKey, forgetEarlierKey: { try SecureEnclaveSigner.deleteEarlier(host: homeNode.host) }, remover: sender"), "the devices screen deletes the earlier key's handle, and only that handle, once its row is removed")
        let signer = try Self.collapsed(Self.signer)
        #expect(signer.contains("try? service.read(account: KeyKind.biometryAlone.account(host: host))"), "the earlier key is read from the earlier kind's account, which only the move and the devices screen's removal of that row delete")
    }

    @Test("the session starts again with the new key only when the move has made it the one in use, and decisions kept for the earlier key are the mover's to read")
    func restart() throws {
        let model = try Self.collapsed("Shared/Shell/ShellModel.swift")
        #expect(model.contains("guard outcome != .additionNotTaken else { return } restartSessionWithTheKeyInUse()"))
        let session = try Self.collapsed("Shared/Native/NativeSession.swift")
        #expect(session.contains("keptDecisions: { outbox.keptDecisions(signedBy: earlierID) }"))
        #expect(session.contains("let earlierID = signer.publicKey.fingerprint.deviceID"))
    }
}
