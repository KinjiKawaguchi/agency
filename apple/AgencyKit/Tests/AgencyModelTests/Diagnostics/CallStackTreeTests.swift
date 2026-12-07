import Foundation
import Testing
@testable import AgencyModel

@Suite("The call stacks MetricKit gives")
struct CallStackTreeTests {
    private static let uuid = "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D"

    private func node(_ name: String, offset: Int = 100, address: Int = 4_295_000_000, samples: Int = 1, sub: String? = nil) -> String {
        let children = sub.map { #","subFrames":[\#($0)]"# } ?? ""
        return #"{"binaryUUID":"\#(Self.uuid)","offsetIntoBinaryTextSegment":\#(offset),"sampleCount":\#(samples),"binaryName":"\#(name)","address":\#(address)\#(children)}"#
    }

    private func tree(_ stacks: [(attributed: Bool, roots: [String])]) -> Data {
        let list = stacks.map { #"{"threadAttributed":\#($0.attributed),"callStackRootFrames":[\#($0.roots.joined(separator: ","))]}"# }.joined(separator: ",")
        return Data(#"{"callStackPerThread":true,"callStacks":[\#(list)]}"#.utf8)
    }

    @Test("the frames of the stack the failure was in are read, innermost first")
    func innermostFirst() {
        let chain = node("dyld", offset: 1, sub: node("AgencyKit", offset: 2, sub: node("libswiftCore.dylib", offset: 3)))
        let frames = CallStackTree.frames(from: tree([(true, [chain])]))
        #expect(frames.map(\.binary) == ["libswiftCore.dylib", "AgencyKit", "dyld"])
        #expect(frames.map(\.offset) == [3, 2, 1])
        #expect(frames.first == DiagnosticInput.Frame(binary: "libswiftCore.dylib", uuid: Self.uuid, offset: 3, address: 4_295_000_000))
    }

    @Test("the stack of the thread that is marked is the one read, and the first stack when none is marked")
    func attributed() {
        let other = node("Other")
        let marked = node("Marked")
        #expect(CallStackTree.frames(from: tree([(false, [other]), (true, [marked])])).map(\.binary) == ["Marked"])
        #expect(CallStackTree.frames(from: tree([(false, [other]), (false, [marked])])).map(\.binary) == ["Other"])
    }

    @Test("where a tree branches, the branch with the most samples is followed, and the first when they are equal")
    func heaviest() {
        let light = node("Light", samples: 2)
        let heavy = node("Heavy", samples: 9)
        let root = #"{"binaryUUID":"\#(Self.uuid)","offsetIntoBinaryTextSegment":0,"sampleCount":11,"binaryName":"Root","address":1,"subFrames":[\#(light),\#(heavy)]}"#
        #expect(CallStackTree.frames(from: tree([(true, [root])])).map(\.binary) == ["Heavy", "Root"])
        let first = node("First", samples: 5)
        let second = node("Second", samples: 5)
        let tie = #"{"binaryUUID":"\#(Self.uuid)","offsetIntoBinaryTextSegment":0,"sampleCount":10,"binaryName":"Root","address":1,"subFrames":[\#(first),\#(second)]}"#
        #expect(CallStackTree.frames(from: tree([(true, [tie])])).map(\.binary) == ["First", "Root"])
    }

    @Test("a frame that lacks a field is left out, and the others are read")
    func incomplete() {
        let broken = #"{"binaryName":"NoUUID","offsetIntoBinaryTextSegment":1,"address":2,"subFrames":[\#(node("Inner"))]}"#
        #expect(CallStackTree.frames(from: tree([(true, [broken])])).map(\.binary) == ["Inner"])
    }

    @Test("a frame that lacks any one of its binary's name, UUID, offset or address is left out", arguments: ["binaryName", "binaryUUID", "offsetIntoBinaryTextSegment", "address"])
    func lacksOne(field: String) {
        let fields: [(String, String)] = [
            ("binaryName", #""Lacking""#), ("binaryUUID", #""\#(Self.uuid)""#), ("offsetIntoBinaryTextSegment", "5"), ("address", "6"),
        ]
        let kept = fields.filter { $0.0 != field }.map { #""\#($0.0)":\#($0.1)"# }.joined(separator: ",")
        let lacking = "{\(kept),\"subFrames\":[\(node("Inner"))]}"
        #expect(CallStackTree.frames(from: tree([(true, [lacking])])).map(\.binary) == ["Inner"], Comment(rawValue: field))
    }

    @Test("a field that is not what it should be is a field that is not there")
    func wrongTypes() {
        let odd = #"{"binaryUUID":7,"binaryName":"A","offsetIntoBinaryTextSegment":"x","address":2.5}"#
        #expect(CallStackTree.frames(from: tree([(true, [odd])])).isEmpty)
        #expect(CallStackTree.frames(from: tree([(true, [odd, node("Good")])])).map(\.binary) == ["Good"], "the frame that is not readable has no samples, the other is heavier")
    }

    @Test("what is not a call stack tree has no frames", arguments: ["", "not json", "[]", "{}", #"{"callStacks":"x"}"#, #"{"callStacks":[]}"#, #"{"callStacks":[{}]}"#, #"{"callStacks":[{"callStackRootFrames":[]}]}"#])
    func notATree(text: String) {
        #expect(CallStackTree.frames(from: Data(text.utf8)).isEmpty)
    }

    @Test("a chain that is deep is read to the end, and one deeper than the parser reads is no frames and no crash")
    func deep() {
        func chain(_ count: Int) -> String { (0..<count).reversed().reduce(nil as String?) { inner, index in node("B\(index)", offset: index, sub: inner) } ?? "" }
        #expect(CallStackTree.frames(from: tree([(true, [chain(200)])])).count == 200)
        #expect(CallStackTree.frames(from: tree([(true, [chain(3_000)])])).isEmpty)
    }
}
