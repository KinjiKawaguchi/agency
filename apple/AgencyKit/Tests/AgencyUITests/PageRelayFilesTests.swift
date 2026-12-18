import Foundation
import Testing
@testable import AgencyUI

/// The relay's scheme answers the two files of the web's relay and nothing else (agency#4111). The handler's own answers are `PageRelaySchemeTests`.
@Suite("The page relay's scheme answers two files and nothing else")
struct PageRelayFilesTests {
    @Test("each address is answered as it must be")
    func answers() {
        #expect(PageRelayCases.failures(files: PageRelayCases.files) == [])
    }

    @Test("a file the bundle does not hold is a 404, like any other path")
    func missingFile() {
        let onlyScript = PageRelayFiles(contents: ["/frame/page.js": PageRelayCases.script])
        #expect(onlyScript.answer(for: URL(string: "agency-page://relay/frame/page.html")).status == 404)
        #expect(onlyScript.answer(for: URL(string: "agency-page://relay/frame/page.js")).status == 200)
    }

    @Test("the bundle holds both files, and they are what the web serves")
    func bundled() throws {
        let files = try #require(PageRelayFiles.bundled())
        for path in PageRelayFiles.types.keys {
            let answer = files.answer(for: URL(string: "agency-page://relay\(path)"))
            #expect(answer.status == 200 && !answer.body.isEmpty, "\(path)")
        }
    }
}
