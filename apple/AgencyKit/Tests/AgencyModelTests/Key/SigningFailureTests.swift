@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Why the device key did not sign")
struct SigningFailureTests {
    private let local = "com.apple.LocalAuthentication"

    private func failure(_ domain: String, _ code: Int, _ biometry: SigningFailure.Biometry = .faceID, _ device: SigningFailure.Device = .iPhone) -> SigningFailure {
        SigningFailure(domain: domain, code: code, biometry: biometry, device: device)
    }

    @Test("a locked biometry says which one and which device, in the words decided with the web's design")
    func locked() {
        let pairs: [(SigningFailure.Biometry, SigningFailure.Device, String)] = [
            (.faceID, .iPhone, "Face ID が使えなくなっています。iPhone のパスコードを入力して使えるようにしてから、もう一度送ってください。"),
            (.faceID, .iPad, "Face ID が使えなくなっています。iPad のパスコードを入力して使えるようにしてから、もう一度送ってください。"),
            (.touchID, .iPhone, "Touch ID が使えなくなっています。iPhone のパスコードを入力して使えるようにしてから、もう一度送ってください。"),
            (.touchID, .iPad, "Touch ID が使えなくなっています。iPad のパスコードを入力して使えるようにしてから、もう一度送ってください。"),
        ]
        for (biometry, device, words) in pairs {
            #expect(failure(local, -8, biometry, device) == .biometryLocked(biometry, device))
            #expect(failure(local, -8, biometry, device).words == words)
        }
        #expect(!pairs.contains { $0.2.contains("端末") }, "the glossary does not use 端末")
    }

    @Test("a change of devices is tried again, a message sent again: the same lock ends in the words of what the person does")
    func retryWords() {
        let locked = SigningFailure.biometryLocked(.faceID, .iPhone)
        #expect(locked.words(retry: .tryAgain) == "Face ID が使えなくなっています。iPhone のパスコードを入力して使えるようにしてから、もう一度試してください。")
        #expect(locked.words(retry: .send) == locked.words && locked.words?.hasSuffix("もう一度送ってください。") == true, "a message is the default")
        #expect(SigningFailure.cancelled.words(retry: .tryAgain) == nil && SigningFailure.other.words(retry: .tryAgain) == Ja.Failure.couldNotSign)
    }

    @Test("the three cancels, and a dismissed prompt, are no failure and say nothing")
    func cancels() {
        // userCancel, systemCancel, appCancel of LAError, and errSecUserCanceled.
        for (domain, code) in [(local, -2), (local, -4), (local, -9), (NSOSStatusErrorDomain, -128)] {
            let cancelled = failure(domain, code)
            #expect(cancelled == .cancelled && cancelled.words == nil && SigningFailure.isCancelled(cancelled), "\(domain) \(code)")
        }
    }

    @Test("anything else is the app's own words, never the system's, and the same code of another domain is not a lock or a cancel")
    func other() {
        for (domain, code) in [(local, -1), (local, -6), (local, -1004), (NSCocoaErrorDomain, -8), (NSOSStatusErrorDomain, -8), ("com.example", -2)] {
            let other = failure(domain, code)
            #expect(other == .other && other.words == Ja.Failure.couldNotSign && !SigningFailure.isCancelled(other), "\(domain) \(code)")
        }
        #expect(Ja.Failure.couldNotSign == "署名できませんでした。何も送っていません。もう一度試してください。")
        #expect(!Ja.Failure.couldNotSign.contains("Face ID") && !Ja.Failure.couldNotSign.contains("Touch ID"), "no biometry is named in it")
        #expect(!SigningFailure.isCancelled(NodeError.sessionExpired), "an error that is not the signer's is not a cancel")
    }
}
