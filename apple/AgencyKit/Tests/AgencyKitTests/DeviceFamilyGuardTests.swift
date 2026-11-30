import Foundation
import Testing

/// The app and its two extensions are made for the iPhone and the iPad (`TARGETED_DEVICE_FAMILY` `1,2`): an extension left at `1` would be refused
/// in an app that says `1,2`, and an app left at `1` would run on an iPad as an enlarged iPhone. The project is generated from `project.yml`, which no
/// other test reads, so it is read here.
@Suite("The app is made for the iPhone and the iPad")
struct DeviceFamilyGuardTests {
    private static func project(from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return try String(contentsOf: url.appendingPathComponent("project.yml"), encoding: .utf8)
    }

    /// The device family of each target that has one, by its place in the file.
    static func families(in text: String) -> [String] {
        text.split(separator: "\n").compactMap { line in
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            return trimmed.hasPrefix("TARGETED_DEVICE_FAMILY:") ? String(trimmed.dropFirst("TARGETED_DEVICE_FAMILY:".count)).trimmingCharacters(in: .whitespaces) : nil
        }
    }

    @Test("the project, the notification extension and the widgets are all for the iPhone and the iPad, and none is left for the iPhone alone")
    func all() throws {
        #expect(Self.families(in: try Self.project()) == ["'1,2'", "'1,2'", "'1,2'"])
    }

    @Test("the scan sees a target left at the iPhone, and a missing one")
    func scanSees() {
        #expect(Self.families(in: "a:\n  TARGETED_DEVICE_FAMILY: '1'\n  b: 1\n  TARGETED_DEVICE_FAMILY: '1,2'\n") == ["'1'", "'1,2'"])
        #expect(Self.families(in: "nothing here\n").isEmpty)
    }
}
