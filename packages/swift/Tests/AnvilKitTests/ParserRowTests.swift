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

    /// SPEC 4.12: AnvilKit read a card row with no box as an option no card
    /// draws, and the repeat check then dropped the second `- a` row too.
    @Test("SPEC 4.12: a card or board row with no box is a todo task, said once per row")
    func unboxedRowIsATask() throws {
        for kind in ["card", "board"] {
            let document = AnvilParser.parse("@\(kind) id=c\n? Q\n- a | A\n- a | B")
            let block = try #require(document.blocks.first)
            #expect(block.tasks.map(\.label) == ["A", "B"], "\(kind)")
            #expect(block.tasks.map(\.state) == [.todo, .todo], "\(kind)")
            let said = document.warnings.map(\.message).filter { $0.contains("row") }
            #expect(said == Array(repeating: "task row with no [ ] state, using todo", count: 2), "\(kind)")
        }
    }
}
