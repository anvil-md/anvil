/// A key the language compares (a block's id, a turn's id, a row's value, a
/// field's or a dial's name, a pick, a `default=` or `recommend=` name),
/// compared as the reference compares it: scalar for scalar.
///
/// Swift's `==`, `Set` and `Dictionary` treat canonically equivalent strings
/// (`é` and `e` + U+0301) as one; JavaScript, and so the reference and every
/// stamp it writes, as two. Keyed on the String, AnvilKit dropped the second
/// spelling's row as a repeat, refused a pick of both as the same row twice,
/// and refused one block's stamp as a repeat of another block's.
///
/// Public because the transcript and the ledger are keyed by it. A literal
/// is a key (`ledger.entries["deploy"]`); a String in hand is `AnvilKey(id)`.
public struct AnvilKey: Hashable, Sendable, ExpressibleByStringLiteral, CustomStringConvertible {
    /// The id as written.
    public let string: String

    public init(_ string: String) {
        self.string = string
    }

    public init(stringLiteral value: String) {
        self.init(value)
    }

    public var description: String { string }

    public static func == (a: AnvilKey, b: AnvilKey) -> Bool {
        a.string.isExactly(b.string)
    }

    public func hash(into hasher: inout Hasher) {
        string.hashScalars(into: &hasher)
    }
}

extension String {
    /// `==` as the reference means it: the same scalars, in the same order.
    func isExactly(_ other: String) -> Bool {
        unicodeScalars.elementsEqual(other.unicodeScalars)
    }

    /// The hash that goes with `isExactly`: every scalar, then how many, so
    /// two strings hashed in a row (`ab`, `c` and `a`, `bc`) differ.
    func hashScalars(into hasher: inout Hasher) {
        var count = 0
        for scalar in unicodeScalars {
            hasher.combine(scalar)
            count += 1
        }
        hasher.combine(count)
    }
}

/// SPEC 11: one row per value, one field per name, one dial per name: the
/// first wins.
///
/// A stamp names a row by its value and a field or a dial by its name, so two
/// that share one are two controls whose answers cannot be told apart. Written
/// rows, a function's rows, fields and dials all go through here, with the
/// reference's wording word for word (`onlyTheFirst` in @anvil-md/parser),
/// said once per repeated key however many times it repeats.
struct AnvilFirstOfEach {
    enum What: String {
        case row = "more than one row answers to"
        case field = "more than one field is named"
        case dial = "more than one dial is named"
    }

    let what: What
    private var seen: Set<AnvilKey> = []
    private var said: Set<AnvilKey> = []

    init(_ what: What) {
        self.what = what
    }

    /// Nil when `key` is new and the item is kept. Otherwise the item is
    /// dropped, with the warning the first time its key repeats and none after.
    mutating func repeated(_ key: String) -> [String]? {
        if seen.insert(AnvilKey(key)).inserted { return nil }
        guard said.insert(AnvilKey(key)).inserted else { return [] }
        return [Self.onlyTheFirst(what, key)]
    }

    /// `items` with every repeat dropped, in their original order, where there
    /// is no one to warn: a host's offered rows, untrusted input (SPEC 8.1)
    /// held to the parser's rule. A pick repeated is refused, not dropped.
    static func kept<T>(_ items: [T], by key: (T) -> String) -> [T] {
        var seen: Set<AnvilKey> = []
        return items.filter { seen.insert(AnvilKey(key($0))).inserted }
    }

    static func onlyTheFirst(_ what: What, _ key: String) -> String {
        "\(what.rawValue) \"\(key)\"; only the first is drawn"
    }
}
