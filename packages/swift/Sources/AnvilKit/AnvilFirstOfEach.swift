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
        /// AnvilTranscript's own: a fold is found by its human turn's id.
        case turn = "more than one turn has the id"
    }

    let what: What
    private var seen: Set<String> = []
    private var said: Set<String> = []

    init(_ what: What) {
        self.what = what
    }

    /// Nil when `key` is new and the item is kept. Otherwise the item is
    /// dropped, with the warning the first time its key repeats and none after.
    mutating func repeated(_ key: String) -> [String]? {
        if seen.insert(key).inserted { return nil }
        guard said.insert(key).inserted else { return [] }
        return [Self.onlyTheFirst(what, key)]
    }

    /// `items` with every repeat dropped, in their original order, where there
    /// is no one to warn: a host's offered rows, untrusted input (SPEC 8.1)
    /// held to the parser's rule. A pick repeated is refused, not dropped.
    static func kept<T>(_ items: [T], by key: (T) -> String) -> [T] {
        var seen: Set<String> = []
        return items.filter { seen.insert(key($0)).inserted }
    }

    static func onlyTheFirst(_ what: What, _ key: String) -> String {
        "\(what.rawValue) \"\(key)\"; only the first is drawn"
    }
}
