import Foundation
import Testing

/// The inbox, the desk and the banners are flat (agency#1625): no pill, no shadow, no material box, no radius of its own over the one small radius, the kinds as underlined tabs, and on
/// an iPhone no title bar over the list. The views are not drawn on Linux, so the source is read here, as `FlatThemeGuardTests` does; `InboxFlatSnapshotTests` reads the pixels on a Mac.
@Suite("The inbox is flat")
struct InboxFlatGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The code of every Swift source of the folders, without comment lines, by path.
    static func sources(of folders: [String]) -> [(path: String, code: String)] {
        folders.flatMap { folder -> [(String, String)] in
            let url = root().appendingPathComponent(folder)
            guard let files = FileManager.default.enumerator(at: url, includingPropertiesForKeys: nil) else { return [] }
            return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }.compactMap { file in
                (try? String(contentsOf: file, encoding: .utf8)).map { (file.path.replacingOccurrences(of: root().path + "/", with: ""), TicketsScreenGuardTests.code($0)) }
            }
        }
    }

    static let folders = ["AgencyKit/Sources/AgencyUI/Inbox", "AgencyKit/Sources/AgencyUI/Desk", "AgencyKit/Sources/AgencyUI/News"]

    /// What these views never say: a shadow, a material box, a radius that is not one of the two, a segmented picker.
    static let forbidden = [".shadow(", ".regularMaterial", ".ultraThinMaterial", "cornerRadius: 6", "cornerRadius: 8", "cornerRadius: 9", "cornerRadius: 10", "cornerRadius: 12", "cornerRadius: 14", ".pickerStyle(.segmented)"]

    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.flatMap { source in forbidden.filter { source.code.contains($0) }.map { "\(source.path): \($0)" } }
    }

    @Test("the inbox, the desk and the banners have no shadow, material box or radius of their own")
    func nothingForbidden() {
        #expect(Self.offenders(in: Self.sources(of: Self.folders)).isEmpty, Comment(rawValue: Self.offenders(in: Self.sources(of: Self.folders)).joined(separator: "\n")))
    }

    @Test("the kinds are underlined tabs, the list has no title bar on an iPhone, and a post of the owner's has its rule")
    func linesAreThere() {
        let files = Dictionary(uniqueKeysWithValues: Self.sources(of: Self.folders).map { ($0.path, $0.code) })
        #expect((files["AgencyKit/Sources/AgencyUI/Inbox/InboxKindChips.swift"] ?? "").contains("UnderlineTabs(items: values, title: title, label: Ja.Inbox.kindsLabel, selection: $filter)"))
        let desk = files["AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift"] ?? ""
        #expect(desk.contains("#if os(iOS) .toolbar(.hidden, for: .navigationBar) #endif .navigationTitle(Ja.Inbox.title)"), "on an iPhone the entry says where the person is and the list has no bar over it, and its title is what the way back of a request says")
        #expect(desk.contains("#if os(iOS) .toolbar(.visible, for: .navigationBar) #endif"), "a request opened over the list keeps its own bar, with the way back")
        #expect((files["AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift"] ?? "").contains(".card() .ownRule(post.isFromViewer)"), "a post of the owner's has a rule in the margin")
    }

    @Test("the scan names a radius of its own, a shadow or a segmented picker, and not a line in a comment")
    func scanSees() {
        #expect(Self.offenders(in: [("A.swift", "x.background(c, in: RoundedRectangle(cornerRadius: 12))")]) == ["A.swift: cornerRadius: 12"])
        #expect(Self.offenders(in: [("B.swift", "x.shadow(radius: 8)")]) == ["B.swift: .shadow("])
        #expect(Self.offenders(in: [("C.swift", "Picker(x).pickerStyle(.segmented)")]) == ["C.swift: .pickerStyle(.segmented)"])
        #expect(Self.offenders(in: [("D.swift", TicketsScreenGuardTests.code("// cornerRadius: 12 and .shadow("))]).isEmpty)
    }
}
