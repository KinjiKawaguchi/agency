import Foundation
import Testing

/// What a device key asks of the person, and what destroys it, is fixed when the key is made and cannot be changed afterwards, so the lines that make it are pinned: a key
/// made now takes Face ID or the passcode (`.userPresence`), a key that takes the passcode is destroyed when the passcode is removed, and `.biometryCurrentSet` is
/// only for a key that was made to take Face ID alone and is still in use. The key does not say who may use it; the custody claim is of where it is kept.
@Suite("The device key's access control")
struct KeyAccessControlGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The code of the source (a comment is not code) with each run of white space as one space, so that a line may be wrapped.
    private static func collapsed(_ relative: String) throws -> String {
        let text = try String(contentsOf: root().appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let signer = "Shared/Native/SecureEnclaveSigner.swift"

    /// Each line that must be in the signer, and what it keeps.
    private static let required: [(code: String, why: String)] = [
        ("switch kind.confirmation { case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet] case .presence: [.privateKeyUsage, .userPresence] }", "the flags follow what the kind asks (`KeyKind.confirmation`, tested in the package)"),
        ("kind.isDestroyedWithPasscode ? kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly : kSecAttrAccessibleWhenUnlockedThisDeviceOnly", "a key that takes the passcode is destroyed when the passcode is removed"),
        ("nil, accessible(kind), confirmation(of: kind), &error", "the key's access control is made with the kind's flags and its accessibility"),
        ("try service.add(key.dataRepresentation, account: kind.account(host: host), accessible: accessible(kind))", "the handle is kept under the kind's account and with the same accessibility"),
        ("static var made: KeyProtection { .platform }", "a key is made as the platform says"),
        ("KeyKind.lookOrder(isMac: false)", "an iPhone looks for the kinds in the package's order"),
        ("for kind in lookedFor { try service.delete(account: kind.account(host: host)) }", "making the key again deletes a key of either kind, so that the old one does not come back"),
        ("if let handle = try service.read(account: kind.account(host: host)) { return (handle, .of(kind, biometry: .device)) }", "a stored key is of the kind of the account it is under, and its words name the device's biometry"),
        ("let kind = protection.kind", "a key is made as the kind of the protection that is made now"),
    ]

    @Test("the lines that fix the key's access control are there")
    func required() throws {
        let text = try Self.collapsed(Self.signer)
        for line in Self.required { #expect(text.contains(line.code), "\(line.code): \(line.why)") }
    }

    @Test("the devices screen says, for a key that takes the passcode, that a lost device is removed at once")
    func lostDeviceIsSaid() throws {
        let text = try Self.collapsed("AgencyKit/Sources/AgencyUI/Devices/DevicesContent.swift")
        #expect(text.contains("if protection.kind == .passcode { Text(Ja.Devices.ifLost)"))
    }

    @Test("`.biometryCurrentSet` is only the flag of a key made to take Face ID alone")
    func faceIDAloneIsOnlyForTheOldKey() throws {
        let text = try Self.collapsed(Self.signer)
        #expect(Self.count(of: ".biometryCurrentSet", in: text) == 1)
        #expect(text.contains("case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet]"))
    }

    @Test("an iPhone or iPad makes a key that takes the passcode")
    func platformMakesPasscode() throws {
        let text = try Self.collapsed("Shared/Native/KeyProtection+Platform.swift")
        #expect(text.contains("#else .of(.passcode, biometry: .device) #endif"))
    }

    @Test("the scan counts a flag once for each time it is written, and sees a wrapped line")
    func scanCounts() {
        #expect(Self.count(of: ".a", in: "x .a y .a") == 2)
        #expect(Self.count(of: ".a", in: "x y") == 0)
    }

    private static func count(of needle: String, in text: String) -> Int {
        text.components(separatedBy: needle).count - 1
    }
}
