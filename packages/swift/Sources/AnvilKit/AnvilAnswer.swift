import Foundation

/// What a human did to a block.
///
/// The renderer used to hand back a bare `AnvilOption`, which works for
/// `@choice` and is wrong for everything else: a `@scale` has no option, a
/// `@input` has fields, and a `@connect` has a set of granted scopes. Forcing
/// them all through one shape meant a scale either could not report at all --
/// which is the bug this type exists to fix -- or reported itself on the wire
/// as `kind="choice"`, which is a lie.
///
/// An answer is turned into a stamp WITH the block it answers
/// (`stamp(for:)`), because the block knows things the answer must not be
/// trusted to carry: its kind (a `@gallery` stamps as `gallery`), its field
/// order and which of those fields is a secret, its steps and poles.
public enum AnvilAnswer: Sendable, Equatable {
    /// `@choice` / `@gallery`, `select=one`.
    case choice(AnvilOption)
    /// `@choice` / `@gallery`, `select=many`.
    case choices([AnvilOption])
    /// `@scale`: a notch (1-based) per dial name.
    case scale(values: Named<Int>)
    /// `@input`: a value per field name. Secrets are masked by the stamp,
    /// not by the caller.
    case input(fields: Named<String>)
    /// `@connect`. The grant, not the click: written when the provider's
    /// consent screen answers (SPEC 4.18.3). `granted` are scope ids.
    case connect(state: String, granted: [String], account: String?)

    /// The option ids this answer picked, for driving a block's stamped
    /// state. Compared scalar for scalar, as the rows themselves are.
    public var pickedIDs: Set<AnvilKey> {
        switch self {
        case let .choice(option): [AnvilKey(option.id)]
        case let .choices(options): Set(options.map { AnvilKey($0.id) })
        case let .scale(values): Set(values.entries.map { AnvilKey(String($0.value)) })
        case .input: []
        case let .connect(_, granted, _): Set(granted.map { AnvilKey($0) })
        }
    }
}

public extension AnvilAnswer {
    /// Values by name, in the order given, each name exactly as written.
    ///
    /// Not a `[String: Value]`: Swift compares String keys canonically, so a
    /// dictionary, and JSONDecoder, which builds one, kept one of `é` and `e`
    /// plus U+0301 where the reference answers two fields. A dictionary
    /// literal still reads as one (`["legal": "Acme"]`), and a host decoding
    /// JSON hands over pairs (JSONSerialization keeps both names).
    struct Named<Value: Sendable & Hashable>: Sendable, Hashable, ExpressibleByDictionaryLiteral {
        public struct Entry: Sendable, Hashable {
            public let name: String
            public let value: Value

            public init(_ name: String, _ value: Value) {
                self.name = name
                self.value = value
            }

            public static func == (a: Entry, b: Entry) -> Bool {
                a.name.isExactly(b.name) && a.value == b.value
            }

            public func hash(into hasher: inout Hasher) {
                hasher.combine(AnvilKey(name))
                hasher.combine(value)
            }
        }

        public let entries: [Entry]

        public init(_ pairs: some Sequence<(String, Value)>) {
            entries = pairs.map { Entry($0.0, $0.1) }
        }

        public init(dictionaryLiteral elements: (String, Value)...) {
            self.init(elements)
        }
    }
}
