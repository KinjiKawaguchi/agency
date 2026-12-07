import Foundation

/// The call stacks MetricKit gives with a crash, a hang, a CPU exception or a disk-write exception (`MXCallStackTree.jsonRepresentation()`), read for the frames that say where
/// the failure was: the build layout (a binary's file name and UUID, an offset and an address) and nothing else. The shape is Apple's: a list of stacks, each a tree of frames whose
/// `subFrames` lead from the thread's start toward the innermost call.
enum CallStackTree {
    /// The frames of the stack the failure was in, innermost first. In a tree that branches (a hang's samples) the branch with the most samples is followed. An empty list for what
    /// is not a call stack tree, and for one that is nested deeper than the JSON parser of the system reads (512 levels, a frame being two of them: about 250 frames); the
    /// report then has the failure's kind, span, signal and reason without frames.
    static func frames(from json: Data) -> [DiagnosticInput.Frame] {
        guard let tree = try? JSONDecoder().decode(Tree.self, from: json) else { return [] }
        let stack = tree.callStacks.first { $0.threadAttributed == true } ?? tree.callStacks.first
        var path: [Node] = []
        var next = stack?.callStackRootFrames.flatMap(heaviest)
        while let node = next {
            path.append(node)
            next = node.subFrames.flatMap(heaviest)
        }
        return path.reversed().compactMap(frame)
    }

    /// The node with the most samples, the first of them when they are equal.
    private static func heaviest(_ nodes: [Node]) -> Node? {
        nodes.reduce(nil as Node?) { best, node in
            guard let best else { return node }
            return (node.sampleCount ?? 0) > (best.sampleCount ?? 0) ? node : best
        }
    }

    private static func frame(_ node: Node) -> DiagnosticInput.Frame? {
        guard let binary = node.binaryName, let uuid = node.binaryUUID, let offset = node.offsetIntoBinaryTextSegment, let address = node.address else { return nil }
        return DiagnosticInput.Frame(binary: binary, uuid: uuid, offset: offset, address: address)
    }

    private struct Tree: Decodable {
        let callStacks: [Stack]

        init(from decoder: any Decoder) throws {
            callStacks = try decoder.container(keyedBy: Key.self).decodeIfPresent([Stack].self, forKey: .callStacks) ?? []
        }

        private enum Key: String, CodingKey { case callStacks }
    }

    private struct Stack: Decodable {
        let threadAttributed: Bool?
        let callStackRootFrames: [Node]?

        init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Key.self)
            threadAttributed = try? container.decodeIfPresent(Bool.self, forKey: .threadAttributed)
            callStackRootFrames = try? container.decodeIfPresent([Node].self, forKey: .callStackRootFrames)
        }

        private enum Key: String, CodingKey { case threadAttributed, callStackRootFrames }
    }

    /// A field that is not what it should be is a field that is not there: one frame that cannot be read does not make the whole tree unreadable.
    private struct Node: Decodable {
        let binaryUUID: String?
        let binaryName: String?
        let offsetIntoBinaryTextSegment: Int?
        let address: Int?
        let sampleCount: Int?
        let subFrames: [Node]?

        init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Key.self)
            binaryUUID = try? container.decodeIfPresent(String.self, forKey: .binaryUUID)
            binaryName = try? container.decodeIfPresent(String.self, forKey: .binaryName)
            offsetIntoBinaryTextSegment = try? container.decodeIfPresent(Int.self, forKey: .offsetIntoBinaryTextSegment)
            address = try? container.decodeIfPresent(Int.self, forKey: .address)
            sampleCount = try? container.decodeIfPresent(Int.self, forKey: .sampleCount)
            subFrames = try? container.decodeIfPresent([Node].self, forKey: .subFrames)
        }

        private enum Key: String, CodingKey {
            case binaryUUID, binaryName, offsetIntoBinaryTextSegment, address, sampleCount, subFrames
        }
    }
}
