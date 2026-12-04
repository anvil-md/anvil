import Testing

@testable import AnvilKit

/// What a `-` row becomes on each kind, matched against the reference parser.
@Suite("Rows land where the reference puts them")
struct ParserRowTests {
    static func said(_ source: String) -> [String] {
        AnvilParser.parse(source).warnings.map(\.message)
    }

    /// 0.6.0's `parse(_:)` is still there as a function a host can pass along:
    /// with only `parse(_:partial:)`, `.map(AnvilParser.parse)` stopped
    /// compiling.
    @Test("parse can be passed as a one-argument function, as in 0.6.0")
    func parseIsAFunctionOfOneArgument() {
        let documents = ["@note\n> a", "@note\n> b"].map(AnvilParser.parse)
        #expect(documents.map(\.blocks.count) == [1, 1])
        #expect(documents.allSatisfy { !$0.blocks[0].isPartial })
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

    /// SPEC 11: AnvilKit clamped `steps=` only when stamping, so a dial was
    /// held to 1...20 while its stamp said 11 steps, and nothing was said.
    @Test("SPEC 11: steps= resolves once, clamped and said, and the dials are held to it")
    func stepsResolveOnce() throws {
        let cases: [(String, String?, [String])] = [
            ("steps=20", "11", ["steps=\"20\" is out of range 2..11, using 11"]),
            ("steps=1", "2", ["steps=\"1\" is out of range 2..11, using 2"]),
            ("steps=0", "2", ["steps=\"0\" is out of range 2..11, using 2"]),
            ("steps=lots", "5", ["steps=\"lots\" is not a whole number, using 5"]),
            ("steps", "5", ["steps=\"true\" is not a whole number, using 5"]),
            ("steps=7", "7", []),
            ("", nil, []),
        ]
        for (header, steps, said) in cases {
            let document = AnvilParser.parse("@scale id=s \(header)\n% a | Lo | Hi | 2")
            let block = try #require(document.blocks.first)
            #expect(block.attributes["steps"]?.text == steps, "\(header)")
            #expect(document.warnings.map(\.message).filter { $0.hasPrefix("steps") } == said, "\(header)")
        }
        // 4.5, not 3.5: a lenient read of 3.5 is 3, the middle notch anyway,
        // so the case could not tell the two parsers apart.
        let document = AnvilParser.parse("@scale id=t steps=5\n% a | Lo | Hi | 99\n% b | Lo | Hi | -4\n% c | Lo | Hi | 4.5\n% d | Lo | Hi\n% e | Lo | Hi | 4")
        #expect(try #require(document.blocks.first).scales.map(\.value) == [5, 1, 3, 3, 4])
        #expect(document.warnings.map(\.message).filter { $0.hasPrefix("dial") } == [
            "dial \"a\" default 99 is out of range 1..5, using 5",
            "dial \"b\" default -4 is out of range 1..5, using 1",
            "dial \"c\" default \"4.5\" is not a whole number, using 3",
        ])
    }

    /// SPEC 11's third case of a line with no block open, beside the corpus's
    /// two: the top-level tree the corpus pins cannot reach this deep.
    @Test("SPEC 11: a line under a flattened container is a note where the next block lands")
    func lineUnderAFlattenedContainerIsANote() throws {
        let grid = try #require(AnvilParser.parse("@grid\n@stack\n@grid\n? Deep\n@end\n@end\n@end").blocks.first)
        let stack = try #require(grid.children.first)
        #expect(stack.children.map { [$0.kind, $0.prompt] } == [["note", "Deep"]])
    }

    /// SPEC 4.12: a box with a character that is no state was read as todo
    /// without a word. The reference warns, on a card and on a flow node; and
    /// a box is one UTF-16 unit at most there, so `[😀]` is no box at all.
    @Test("SPEC 4.12: an unknown box character is todo and says so, as the reference reads it")
    func unknownBoxStateIsSaid() throws {
        for source in ["@card id=c\n- [?] a | A", "@flow id=f\n- [?] a | A\n- a -> b"] {
            let document = AnvilParser.parse(source)
            #expect(try #require(document.blocks.first).tasks.map(\.state) == [.todo], "\(source)")
            #expect(document.warnings.map(\.message).filter { $0.contains("state") } == ["unknown task state \"[?]\", using todo"], "\(source)")
        }
        let emoji = AnvilParser.parse("@card id=c\n- [😀] a | A")
        #expect(try #require(emoji.blocks.first).tasks.map(\.ref) == ["[😀] a"])
        #expect(emoji.warnings.map(\.message).filter { $0.contains("state") } == ["task row with no [ ] state, using todo"])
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
