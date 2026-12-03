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
    /// SPEC 8.1: a dial name the block does not have. Dropping it and stamping
    /// the rest would record an answer the human did not give.
    case notADial(name: String)
    /// SPEC 4.8, 8.1: a notch off the track, refused rather than clamped into
    /// one the human never chose.
    case notANotch(dial: String, value: Int, steps: Int)

    public var description: String {
        switch self {
        case .streaming: "the fence is still streaming; nothing can be answered yet"
        case let .notQueried(function): "\"\(function)\" is not this block's query="
        case .pickedTwice: "the same row was picked twice"
        case let .notADial(name): "\"\(name)\" is not a dial of this block"
        case let .notANotch(dial, value, steps): "\(dial): \(value) is not a notch from 1 to \(steps)"
        }
    }
}
