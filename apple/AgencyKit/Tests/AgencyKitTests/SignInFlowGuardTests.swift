import Foundation
import Testing

/// The sign-in flow is app code that no package test runs, and it crashed the 0.3.0 app at launch: the system's session reported one failure twice (its completion
/// handler, and `start()` answering `false`), and the second `resume` of a checked continuation is fatal. What keeps it from happening again is read here: one guarded resume, one
/// sign-in at a time, and a window to present in before the session starts. The behaviour of each piece is tested in `SignInRunOnceTests`.
@Suite("The sign-in flow cannot resume twice or start without a window")
struct SignInFlowGuardTests {
    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8)
        return text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
            .joined(separator: " ")
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let flow = "Shared/Access/AccessSignInFlow.swift"

    @Test("the continuation is resumed only through the one-shot guard, from the completion handler and from the failed start alike")
    func resumesOnce() throws {
        let flow = try Self.code(Self.flow)
        #expect(flow.contains("let once = ResumeOnce(continuation)"))
        #expect(flow.contains("once.resume(returning: url)"))
        #expect(flow.contains("once.resume(throwing: error ?? SignInExchangeError.notTheCallback)"))
        #expect(flow.contains("if !session.start() { once.resume(throwing: SignInExchangeError.notTheCallback) }"))
        #expect(!flow.contains("continuation.resume"), "a resume that does not go through the guard is the crash")
    }

    @Test("a sign-in that is asked for while one runs joins it")
    func oneAtATime() throws {
        let flow = try Self.code(Self.flow)
        #expect(flow.contains("private let flight = OneAtATime<Outcome>()"))
        #expect(flow.contains("func signIn() async -> Outcome { await flight.run { [self] in await runSignIn() } }"))
    }

    @Test("the session starts only when there is a window on screen to open it over")
    func waitsForAWindow() throws {
        let flow = try Self.code(Self.flow)
        let wait = try #require(flow.range(of: "try await WaitUntil.ready(timeout: Self.windowWait) { hasPresentationWindow }"))
        let start = try #require(flow.range(of: "session.start()"))
        #expect(wait.lowerBound < start.lowerBound, "the wait is before the session is made and started")
        let ios = try Self.code("App/Access/AccessSignInFlow+UIKit.swift")
        #expect(ios.contains(".filter { $0.activationState == .foregroundActive }"), "a scene in the background, or not yet active, is not a window to present in")
        #expect(ios.contains("var hasPresentationWindow: Bool { presentationWindow != nil }"))
        #expect(ios.contains("return windows.first(where: \\.isKeyWindow) ?? windows.first(where: { !$0.isHidden })"), "a scene whose key window is another one still has a window to open over")
        let mac = try Self.code("Mac/Access/AccessSignInFlow+AppKit.swift")
        #expect(mac.contains("var hasPresentationWindow: Bool { presentationWindow != nil }"))
    }
}
