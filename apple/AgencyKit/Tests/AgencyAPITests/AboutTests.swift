import Foundation
import Testing
@testable import AgencyAPI

@Suite("What a node says of itself")
struct AboutTests {
    private func decode(_ json: String) throws -> About {
        try JSONDecoder().decode(About.self, from: Data(json.utf8))
    }

    @Test("the Client API range and the floor are read beside the capabilities, and what is not known is ignored")
    func range() throws {
        let about = try decode(#"{"node":"0.5.0","contracts":{"federation":[1],"clientApi":{"current":3,"oldest":2}},"capabilities":["pushDevice","newName"],"oldestApp":{"ios":"1.3.0","macos":"1.2.0","android":"0.1.0"},"later":{"x":1}}"#)
        #expect(about.clientApi == ClientApiRange(current: 3, oldest: 2))
        #expect(about.oldestApp == ["ios": "1.3.0", "macos": "1.2.0", "android": "0.1.0"])
        #expect(about.has(.pushDevice) && about.capabilities.contains("newName"))
        #expect(!about.has(.deviceCustody))
        #expect(try decode(#"{"capabilities":["deviceCustody"]}"#).has(.deviceCustody))
        #expect(About.Capability.deviceCustody.rawValue == "deviceCustody")
        #expect(About.Capability.richRequests.rawValue == "richRequests")
        #expect(try decode(#"{"capabilities":["richRequests"]}"#).has(.richRequests))
        #expect(try decode(#"{"capabilities":["heldApprovals"]}"#).has(.heldApprovals))
    }

    @Test("a node that lists more than 64 capabilities is read, and the name past the 64th is found")
    func manyCapabilities() throws {
        for count in [65, 512, 513] {
            let names = (0..<count - 1).map { "c\($0)" } + ["pushDevice"]
            let list = try String(decoding: JSONEncoder().encode(names), as: UTF8.self)
            let about = try decode(#"{"capabilities":"# + list + "}")
            #expect(about.capabilities.count == count, Comment(rawValue: "\(count) names"))
            #expect(about.has(.pushDevice) && about.capabilities.contains("c0"), Comment(rawValue: "\(count) names"))
        }
    }

    @Test("an answer from a node before the range, or without a floor, has none")
    func absent() throws {
        let older = try decode(#"{"capabilities":["webPush"]}"#)
        #expect(older.clientApi == nil && older.oldestApp == nil)
        let noFloor = try decode(#"{"node":"0.3.0","contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":[]}"#)
        #expect(noFloor.clientApi == ClientApiRange(current: 1, oldest: 1) && noFloor.oldestApp == nil)
    }

    @Test("a range or a floor in a form this app does not read costs the comparison, never the capabilities")
    func unreadable() throws {
        for bad in [
            #"{"capabilities":["pushDevice"],"contracts":{"clientApi":{"current":"two","oldest":1}}}"#,
            #"{"capabilities":["pushDevice"],"contracts":{"clientApi":2}}"#,
            #"{"capabilities":["pushDevice"],"contracts":7}"#,
            #"{"capabilities":["pushDevice"],"contracts":{"clientApi":{"current":2}}}"#,
        ] {
            let about = try decode(bad)
            #expect(about.has(.pushDevice) && about.clientApi == nil, Comment(rawValue: bad))
        }
        for bad in [
            #"{"capabilities":["pushDevice"],"oldestApp":["ios"]}"#,
            #"{"capabilities":["pushDevice"],"oldestApp":"1.0.0"}"#,
        ] {
            let about = try decode(bad)
            #expect(about.has(.pushDevice) && about.oldestApp == nil, Comment(rawValue: bad))
        }
    }

    @Test("a floor that is not a text costs that platform's floor and no other")
    func floorPerPlatform() throws {
        let about = try decode(#"{"capabilities":[],"oldestApp":{"ios":"1.2.0","android":3,"macos":null,"other":["1"]}}"#)
        #expect(about.oldestApp == ["ios": "1.2.0"])
        #expect(try decode(#"{"capabilities":[],"oldestApp":{"ios":3}}"#).oldestApp?["ios"] == nil)
    }

    @Test("capabilities stay required: an answer without them is not an About")
    func capabilitiesRequired() {
        #expect(throws: DecodingError.self) { try decode(#"{"node":"0.3.0"}"#) }
    }
}
