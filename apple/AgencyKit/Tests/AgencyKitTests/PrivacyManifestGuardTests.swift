import Foundation
import Testing

/// Apple wants each app and extension to say which "required reason" APIs its code uses (`PrivacyInfo.xcprivacy`, `NSPrivacyAccessedAPITypes`): `UserDefaults`, file
/// times, the boot time, free disk space, the active keyboards. The app targets are not compiled on Linux, so the sources are read here, as `SignatureSheetGuardTests`
/// does: a target whose code uses one of these APIs has the manifest, and it names the API's category with a reason. The real check is the privacy report of an archive.
@Suite("A target that uses a required-reason API declares it")
struct PrivacyManifestGuardTests {
    /// A target: the folder that holds its manifest, and the folders its code is built from (the package is linked into every target).
    private static let targets: [(folder: String, sources: [String])] = [
        ("App", ["App", "Shared", "AgencyKit/Sources"]),
        ("Mac", ["Mac", "Shared", "AgencyKit/Sources"]),
        ("Widgets", ["Widgets", "AgencyKit/Sources"]),
        ("NotificationService", ["NotificationService", "AgencyKit/Sources"]),
    ]

    /// The categories of Apple's list, each with how its APIs are spelled in code.
    static let categories: [(name: String, spelling: String)] = [
        ("NSPrivacyAccessedAPICategoryUserDefaults", #"\bUserDefaults\b"#),
        ("NSPrivacyAccessedAPICategoryFileTimestamp", #"creationDate|contentModificationDate|fileModificationDate|contentAccessDate|\bl?f?stat\(|getattrlist"#),
        ("NSPrivacyAccessedAPICategorySystemBootTime", #"systemUptime|mach_absolute_time"#),
        ("NSPrivacyAccessedAPICategoryDiskSpace", #"volumeAvailableCapacity|volumeTotalCapacity|systemFreeSize|NSFileSystemFreeSize|\bf?statfs\("#),
        ("NSPrivacyAccessedAPICategoryActiveKeyboards", #"activeInputModes"#),
    ]

    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The code of every Swift source under the folder, without the comments' lines.
    private static func code(under folder: String) -> String {
        let url = root().appendingPathComponent(folder)
        guard let files = FileManager.default.enumerator(at: url, includingPropertiesForKeys: nil) else { return "" }
        return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
            .compactMap { try? String(contentsOf: $0, encoding: .utf8) }
            .map(TicketsScreenGuardTests.code).joined(separator: "\n")
    }

    /// The manifest of a folder as a dictionary, nil when there is none or it is not a property list.
    private static func manifest(in folder: String) -> [String: Any]? {
        let url = root().appendingPathComponent(folder).appendingPathComponent("PrivacyInfo.xcprivacy")
        guard let data = try? Data(contentsOf: url) else { return nil }
        return (try? PropertyListSerialization.propertyList(from: data, format: nil)) as? [String: Any]
    }

    /// The categories the manifest names with at least one reason.
    static func declared(_ manifest: [String: Any]?) -> Set<String> {
        let entries = manifest?["NSPrivacyAccessedAPITypes"] as? [[String: Any]] ?? []
        return Set(entries.compactMap { entry in
            guard let reasons = entry["NSPrivacyAccessedAPITypeReasons"] as? [String], !reasons.isEmpty else { return nil }
            return entry["NSPrivacyAccessedAPIType"] as? String
        })
    }

    /// The categories the code uses and the manifest does not declare.
    static func missing(code: String, manifest: [String: Any]?) -> [String] {
        let declared = declared(manifest)
        return categories
            .filter { code.range(of: $0.spelling, options: .regularExpression) != nil }
            .map(\.name)
            .filter { !declared.contains($0) }
    }

    @Test("each target declares the required-reason APIs its code uses")
    func everyUseIsDeclared() {
        for target in Self.targets {
            let code = target.sources.map(Self.code(under:)).joined(separator: "\n")
            #expect(Self.missing(code: code, manifest: Self.manifest(in: target.folder)).isEmpty, "\(target.folder) uses an API that its PrivacyInfo.xcprivacy does not declare")
        }
    }

    @Test("the apps use UserDefaults and say so, with the reason for their own settings, and say they do not track")
    func theAppsDeclareUserDefaults() {
        for folder in ["App", "Mac"] {
            let manifest = Self.manifest(in: folder)
            #expect(Self.declared(manifest).contains("NSPrivacyAccessedAPICategoryUserDefaults"), "\(folder) has no UserDefaults declaration")
            let entries = manifest?["NSPrivacyAccessedAPITypes"] as? [[String: Any]] ?? []
            let reasons = entries.flatMap { $0["NSPrivacyAccessedAPITypeReasons"] as? [String] ?? [] }
            #expect(reasons == ["CA92.1"], "\(folder): the app reads its own defaults only, never a group's")
            #expect(manifest?["NSPrivacyTracking"] as? Bool == false)
        }
        #expect(Self.code(under: "Shared").range(of: Self.categories[0].spelling, options: .regularExpression) != nil, "the guard has a use to hold to")
        for folder in ["App", "Mac", "Shared", "Widgets", "NotificationService", "AgencyKit/Sources"] {
            #expect(!Self.code(under: folder).contains("suiteName"), "\(folder) opens a group's defaults, which need their own reason (1C8F.1)")
        }
    }

    @Test("the guard names a use that is not declared, and none that is")
    func guardWorks() {
        let declaring: [String: Any] = ["NSPrivacyAccessedAPITypes": [["NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategoryUserDefaults", "NSPrivacyAccessedAPITypeReasons": ["CA92.1"]]]]
        let noReason: [String: Any] = ["NSPrivacyAccessedAPITypes": [["NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategoryUserDefaults", "NSPrivacyAccessedAPITypeReasons": [String]()]]]
        let usage = "let value = UserDefaults.standard.string(forKey: key)"
        #expect(Self.missing(code: usage, manifest: nil) == ["NSPrivacyAccessedAPICategoryUserDefaults"])
        #expect(Self.missing(code: usage, manifest: noReason) == ["NSPrivacyAccessedAPICategoryUserDefaults"])
        #expect(Self.missing(code: usage, manifest: declaring).isEmpty)
        #expect(Self.missing(code: "let value = 1", manifest: nil).isEmpty)
        #expect(Self.missing(code: "let up = ProcessInfo.processInfo.systemUptime", manifest: declaring) == ["NSPrivacyAccessedAPICategorySystemBootTime"])
        #expect(Self.missing(code: "let size = attributes[.systemFreeSize]", manifest: declaring) == ["NSPrivacyAccessedAPICategoryDiskSpace"])
        #expect(Self.missing(code: "let when = values.creationDate", manifest: declaring) == ["NSPrivacyAccessedAPICategoryFileTimestamp"])
    }
}
