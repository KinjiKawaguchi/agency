import Foundation
import Testing

/// A push about a reply opens the right conversation and never shows the reply's text (agency#837). The extension that words alerts and the
/// lines that register for replies are in the app target, where no test reaches them: an extension that read a text field of the payload into
/// the alert, or a registration that names `reply` toward every node, passes every other test, so the source is read here.
@Suite("The reply push stays out of the reply's text, and is asked for only where the node sends it")
struct ReplyPushGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The source without its comment lines.
    static func code(of text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }.joined(separator: "\n")
    }

    private func source(_ path: String) throws -> String {
        Self.code(of: try String(contentsOf: Self.root().appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the extension words an alert only from PushNotice, and reads no key of the payload itself")
    func extensionReadsNoText() throws {
        let code = try source("NotificationService/NotificationService.swift")
        #expect(code.contains("PushNotice.body("), "the alert's words come from PushNotice")
        #expect(!code.contains("userInfo[\""), "no key of the payload is read here")
        #expect(!code.contains("\"text\"") && !code.contains("\"body\""), "no text field is named here")
        #expect(code.components(separatedBy: "content.body =").count - 1 == 1, "the alert's body is set in one place, from PushNotice")
    }

    @Test("the push is registered with the kinds the node sends, and the settings offer those")
    func registersOnlyWhereSent() throws {
        let session = try source("Shared/Native/NativeSession.swift")
        #expect(session.contains("pushEventNames(offeredBy: nodeAbout)"), "the events are those the node lists")
        #expect(session.contains("PushKind.offered(by: nodeAbout)"))
        let shell = try source("Shared/Shell/ShellScreen.swift")
        #expect(shell.contains("pushKinds: session.offeredPushKinds"), "the settings entry is given what the node sends")
        let entry = try source("Shared/Native/SettingsEntry.swift")
        #expect(entry.contains("NoticeSettingsPage(notifications: notifications, widgets: widgets, nodeSendsPushKinds: nodeSendsPushKinds, pushKinds: pushKinds, system: systemNotice)"))
        let page = try source("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift")
        #expect(page.contains("NotificationSettingsSections(store: notifications, nodeSendsKinds: nodeSendsPushKinds, pushKinds: pushKinds)"))
        let sections = try source("AgencyKit/Sources/AgencyUI/News/NotificationSettingsSections.swift")
        #expect(sections.contains("ForEach(pushKinds, id: \\.self)"), "the switches are the kinds the node sends")
        #expect(!sections.contains("PushKind.allCases"), "no kind is drawn that the node does not send")
    }

    @Test("the scan sees an extension that reads a text field, and a comment is not one")
    func scanSees() {
        #expect(Self.code(of: "content.body = userInfo[\"text\"]").contains("userInfo[\""))
        #expect(!Self.code(of: "// userInfo[\"text\"]").contains("userInfo[\""))
    }
}
