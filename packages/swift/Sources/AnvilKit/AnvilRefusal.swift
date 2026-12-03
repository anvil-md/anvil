/// Why no stamp was written for an answer (SPEC 6.5), in the reference's
/// words (`stampAnswer`'s `refused` in @anvil-md/parser).
///
/// The cases are in the order the checks run. Match a refusal by its ``code``,
/// which every port shares; the ``description`` is for people and may change.
public enum AnvilRefusal: Error, Sendable, Hashable, CustomStringConvertible {
    /// SPEC 5, 14.4: the block came from a fence still streaming. One answered
    /// before its last row arrived is a question nobody finished reading.
    case streaming
    /// A `@grid`, a `@stack` or the note a stray `@end` becomes: the stamp's
    /// `block=` would name nothing.
    case noId
    /// SPEC 6.5, 8.1: the answer or its options are not shaped as an answer
    /// at all. A typed Swift answer reaches it only where a value is a string
    /// the type cannot narrow: a `.connect` state other than `connected`,
    /// `partial` or `declined`.
    case badShape(reason: String)
    /// The answer is for another kind of block: rows picked on a block with
    /// none to pick, fields on anything but an `@input`, dials on anything but
    /// a `@scale`. `lacks` says which.
    case wrongKind(kind: String, lacks: String)
    /// SPEC 4.1.2: the rows were offered by a function the block's `query=`
    /// does not call, or the block has no `query=`. The stamp writes `query=`
    /// as the rows' source, so only the function the agent asked for can have
    /// offered them.
    case notQueried(function: String)
    /// SPEC 8.1: a pick is untrusted input, and one row picked twice is an
    /// answer no human could give.
    case pickedTwice
    /// A picked value is not one of the rows shown: the written ones, or the
    /// offered ones when rows were offered.
    case notOffered(value: String)
    /// `select=one` got other than exactly one pick.
    case wrongCount
    /// `select=many` got fewer picks than `min=` (default 1) or more than
    /// `max=` (default: every row).
    case outOfRange(picked: Int, min: Int, max: Int)
    /// A field the `@input` does not have.
    case notAField(name: String)
    /// SPEC 4.3.1: a field's value, or the empty value of one left out, fails
    /// its own check. `reason` is the author's `error=`, else the check's name.
    case failsCheck(field: String, reason: String)
    /// SPEC 8.1: a dial name the block does not have. Dropping it and stamping
    /// the rest would record an answer the human did not give.
    case notADial(name: String)
    /// SPEC 4.8, 8.1: a notch off the track, refused rather than clamped into
    /// one the human never chose.
    case notANotch(dial: String, value: Int, steps: Int)

    /// The SPEC 6.5 code: the same in every port, and what the corpus matches.
    public var code: String {
        switch self {
        case .streaming: "streaming"
        case .noId: "noId"
        case .badShape: "badShape"
        case .wrongKind: "wrongKind"
        case .notQueried: "notQueried"
        case .pickedTwice: "pickedTwice"
        case .notOffered: "notOffered"
        case .wrongCount: "wrongCount"
        case .outOfRange: "outOfRange"
        case .notAField: "notAField"
        case .failsCheck: "failsCheck"
        case .notADial: "notADial"
        case .notANotch: "notANotch"
        }
    }

    public var description: String {
        switch self {
        case .streaming: "the fence is still streaming; nothing can be answered yet"
        case .noId: "a block with no id cannot stamp"
        case let .badShape(reason): reason
        case let .wrongKind(kind, lacks): "@\(kind) has no \(lacks)"
        case let .notQueried(function): "\"\(function)\" is not this block's query="
        case .pickedTwice: "the same row was picked twice"
        case let .notOffered(value): "\"\(value)\" was not one of the rows offered"
        case .wrongCount: "select=one takes exactly one row"
        case let .outOfRange(picked, min, max):
            picked < min ? "at least \(min) rows must be picked" : "at most \(max) rows can be picked"
        case let .notAField(name): "\"\(name)\" is not a field of this block"
        case let .failsCheck(field, reason): "\(field): \(reason)"
        case let .notADial(name): "\"\(name)\" is not a dial of this block"
        case let .notANotch(dial, value, steps): "\(dial): \(value) is not a notch from 1 to \(steps)"
        }
    }
}
