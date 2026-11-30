import Foundation
import Testing

/// The model, the wire types and the protocol are built on Linux as well (CI's `apple-package`), where no Apple UI or graphics framework exists. A file
/// there that imports one builds on a Mac and fails only on Linux, so the import is found here, where the failure is seen at once.
@Suite("The model builds without an Apple framework")
struct PortableModelGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    static let platformFrameworks = ["CoreGraphics", "SwiftUI", "UIKit", "AppKit"]

    /// The frameworks a file's code imports, as `import X` lines (a line in a comment is not one).
    static func imports(in source: String) -> [String] {
        source.split(separator: "\n").compactMap { line in
            let words = line.trimmingCharacters(in: .whitespaces).split(separator: " ")
            guard words.count >= 2, words[0] == "import" else { return nil }
            return platformFrameworks.first { $0 == words[1] }
        }
    }

    @Test("no file of AgencyModel, AgencyAPI or AgencyProtocol imports CoreGraphics, SwiftUI, UIKit or AppKit")
    func portable() throws {
        var scanned = 0
        for module in ["AgencyModel", "AgencyAPI", "AgencyProtocol"] {
            let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/\(module)")
            for case let url as URL in FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)! where url.pathExtension == "swift" {
                scanned += 1
                let found = Self.imports(in: try String(contentsOf: url, encoding: .utf8))
                #expect(found.isEmpty, Comment(rawValue: "\(module)/\(url.lastPathComponent) imports \(found.joined(separator: ", ")); it does not build on Linux"))
            }
        }
        #expect(scanned > 100, "the scan reads the model's files")
    }

    @Test("the scan sees an import, and not a word in a comment or a longer name")
    func scanSees() {
        #expect(Self.imports(in: "import Foundation\nimport CoreGraphics\n") == ["CoreGraphics"])
        #expect(Self.imports(in: "    import SwiftUI") == ["SwiftUI"])
        #expect(Self.imports(in: "// import UIKit\nlet CoreGraphics = 1\nimport Foundation").isEmpty)
    }
}
