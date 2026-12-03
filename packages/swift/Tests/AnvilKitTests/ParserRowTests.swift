import Testing

@testable import AnvilKit

/// What a `-` row becomes on each kind, matched against the reference parser.
@Suite("Rows land where the reference puts them")
struct ParserRowTests {
    static func said(_ source: String) -> [String] {
        AnvilParser.parse(source).warnings.map(\.message)
    }

    /// SPEC 11: parsed into options no renderer of these kinds draws, the rows
    /// were dropped without a word, while the repeat check warned about rows
    /// nobody would see.
    @Test("SPEC 11: - rows on a kind that draws none are said, and never warned about as repeats")
    func undrawnRowsAreSaid() {
        for kind in ["note", "input", "scale", "message"] {
            let said = Self.said("@\(kind) id=k\n? Q\n- a | A\n- a | A\n- [x] b | B")
                .filter { $0.hasPrefix("- rows") || $0.contains("answers to") }
            #expect(said == ["- rows are not drawn on @\(kind)"], "\(kind)")
        }
        for kind in ["choice", "gallery"] {
            #expect(Self.said("@\(kind) id=k\n? Q\n- a | A\n- b | B").filter { $0.hasPrefix("- rows") } == [], "\(kind)")
        }
    }
}
