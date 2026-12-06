@testable import AgencyModel
import Testing

/// What each kind of key asks, where it is kept and in what order it is looked for. The app only names the system's flags for these (a source guard
/// pins that), so what is decided is decided, and tested, here.
@Suite("Key kinds")
struct KeyKindTests {
    @Test("a key that takes the passcode and a Mac's key ask for the person's presence, and only an earlier key asks for the current set of faces or fingers")
    func confirmation() {
        #expect(KeyKind.passcode.confirmation == .presence)
        #expect(KeyKind.mac.confirmation == .presence)
        #expect(KeyKind.biometryAlone.confirmation == .currentBiometrySet)
    }

    @Test("only a key that takes the passcode is destroyed with it")
    func destroyedWithPasscode() {
        #expect(KeyKind.passcode.isDestroyedWithPasscode)
        #expect(!KeyKind.biometryAlone.isDestroyedWithPasscode)
        #expect(!KeyKind.mac.isDestroyedWithPasscode)
    }

    @Test("the two kinds of an iPhone are kept under two accounts, so that neither replaces the other, and the Mac's account is as it was")
    func accounts() {
        #expect(KeyKind.passcode.account(host: "node.example") == "passcode-key.node.example")
        #expect(KeyKind.biometryAlone.account(host: "node.example") == "device-key.node.example")
        #expect(KeyKind.mac.account(host: "node.example") == "device-key.node.example")
        #expect(KeyKind.passcode.account(host: "a") != KeyKind.biometryAlone.account(host: "a"))
    }

    @Test("a key that takes the passcode is looked for before one that takes the biometry alone, and a Mac has one kind")
    func lookOrder() {
        #expect(KeyKind.lookOrder(isMac: false) == [.passcode, .biometryAlone])
        #expect(KeyKind.lookOrder(isMac: true) == [.mac])
    }

    @Test("a kind and the device's biometry give the protection whose words name that biometry")
    func protectionOfAKind() {
        #expect(KeyProtection.of(.passcode, biometry: .faceID) == .faceIDOrPasscode)
        #expect(KeyProtection.of(.passcode, biometry: .touchID) == .touchIDOrPasscode)
        #expect(KeyProtection.of(.passcode, biometry: .none) == .passcode)
        #expect(KeyProtection.of(.biometryAlone, biometry: .touchID) == .touchID)
        #expect(KeyProtection.of(.biometryAlone, biometry: .faceID) == .faceID)
        #expect(KeyProtection.of(.mac, biometry: .none) == .touchIDOrPassword)
        for kind in [KeyKind.passcode, .biometryAlone, .mac] {
            for biometry in [Biometry.faceID, .touchID, .none] {
                #expect(KeyProtection.of(kind, biometry: biometry).kind == kind, "\(kind) \(biometry)")
            }
        }
    }
}
