import AgencyAPI
import AgencyModel
import Foundation
#if canImport(UIKit)
import UIKit
#endif

/// Where the crash and hang reports wait for one home node, by its host, in Application Support: one file for each node, left out of backups. Forgetting the node removes it.
enum DiagnosticFiles {
    static func storage(host: String) -> FileDiagnosticStorage {
        FileDiagnosticStorage(url: url(host: host))
    }

    private static func url(host: String) -> URL {
        let directory = (try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true))
            ?? FileManager.default.temporaryDirectory
        let safe = host.map { $0.isLetter || $0.isNumber || $0 == "." || $0 == "-" ? String($0) : "_" }.joined()
        return directory.appendingPathComponent("agency", isDirectory: true).appendingPathComponent("diagnostics-\(safe).json")
    }

    /// Removes what waits for the home node at `host` (it is forgotten): reports of this app's failures that the node never took.
    static func forget(host: String) {
        try? FileManager.default.removeItem(at: url(host: host))
    }
}

/// What the report says of the device: the app that made it, and the coarse kind of device, never a model.
enum DiagnosticDevice {
    static var client: DiagnosticClient {
        #if os(macOS)
        .mac
        #else
        .ios
        #endif
    }

    @MainActor
    static var deviceClass: DeviceClass {
        #if os(macOS)
        .Mac
        #else
        UIDevice.current.userInterfaceIdiom == .pad ? .iPad : .iPhone
        #endif
    }
}
