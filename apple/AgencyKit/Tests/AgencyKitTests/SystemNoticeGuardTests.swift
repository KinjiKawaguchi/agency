import Foundation
import Testing

/// What the system lets the app do about notifications is read, said on the page and in the row, and has a way to change it (agency#4714). The app target is not compiled on Linux, so the
/// sources are read, as `SettingsWiringGuardTests` does.
@Suite("The notifications page says what the system lets the app do")
struct SystemNoticeGuardTests {
    private static func code(_ path: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Push/PushCoordinator.swift", "authorization = Self.authorization(of: settings)", "the coordinator keeps what the system said when it read it at launch"),
        ("Shared/Push/PushCoordinator.swift", "func refreshAuthorization() async { authorization = Self.authorization(of: await center.notificationSettings()) }", "and can read it again"),
        ("Shared/Push/PushCoordinator.swift", "if isGranted { platform.registerForRemoteNotifications() } await refreshAuthorization()", "the answer to the system's question is read at once, so the page does not keep saying it has not asked"),
        ("Shared/Shell/ShellChrome.swift", ".onChange(of: scenePhase) { _, phase in if phase == .active { Task { await model.push.refreshAuthorization() } } }", "it is read again when the app comes to the front: the owner changes it in the system's settings"),
        ("Shared/Shell/ShellScreen.swift", "systemNotice: SystemNoticeAccess( authorization: model.push.authorization, onAsk: model.push.acceptPrompt, onOpenSettings: model.push.openSystemSettings)", "the settings are given what the system says and the two ways"),
        ("Shared/Native/SettingsEntry.swift", "noticeAuthorization: systemNotice.authorization", "the row follows it"),
        ("App/Push/UIKitPushPlatform.swift", "URL(string: UIApplication.openNotificationSettingsURLString)", "on the iPhone the way leads to this app's notification settings"),
        ("Mac/Push/AppKitPushPlatform.swift", "x-apple.systempreferences:com.apple.Notifications-Settings.extension", "on the Mac it leads to the notification settings"),
        ("AgencyKit/Sources/AgencyUI/Settings/SystemNoticeBlock.swift", "Text(Ja.NotificationSettings.systemOff).wrapping().notice(Theme.warning)", "denied: a notice that says so"),
        ("AgencyKit/Sources/AgencyUI/Settings/SystemNoticeBlock.swift", "Button(Ja.NotificationSettings.openSettings, action: access.onOpenSettings)", "denied: the way to the system's settings"),
        ("AgencyKit/Sources/AgencyUI/Settings/SystemNoticeBlock.swift", "Button(Ja.NotificationSettings.turnOn, action: access.onAsk)", "not asked: the button asks"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", "SystemNoticeBlock(access: system) NotificationSettingsSections(", "the block is at the top of the page, above the switches"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }
}
