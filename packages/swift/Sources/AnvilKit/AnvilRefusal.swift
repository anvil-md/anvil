/// Why no stamp was written for an answer, in the reference's words
/// (`stampAnswer`'s `refused` in @anvil-md/parser) and the Rust port's.
public enum AnvilRefusal: Error, Sendable, Hashable, CustomStringConvertible {
    /// SPEC 5, 14.4: the block came from a fence still streaming. One answered
    /// before its last row arrived is a question nobody finished reading.
    case streaming
    /// SPEC 4.1.2: the rows were offered by a function the block's `query=`
    /// does not call. The stamp writes `query=` as the rows' source, so only
    /// the function the agent asked for can have offered them.
    case notQueried(function: String)
    /// SPEC 8.1: a pick is untrusted input, and one row picked twice is an
    /// answer no human could give.
    case pickedTwice

    public var description: String {
        switch self {
        case .streaming: "the fence is still streaming; nothing can be answered yet"
        case let .notQueried(function): "\"\(function)\" is not this block's query="
        case .pickedTwice: "the same row was picked twice"
        }
    }
}
