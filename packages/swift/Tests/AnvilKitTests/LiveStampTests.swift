import Foundation
import Testing

@testable import AnvilKit

/// SPEC 4.1.2: a live block's stamp carries every row it offered, and a
/// stamped block reads them back instead of calling the function again.
@Suite("Live rows in the stamp")
struct LiveStampTests {
    static let fence = """
    @choice id=slot query="calendar.free date=2026-11-20 minutes=30"
    ? When on Friday?
    : Both calendars are free at these times.
    - morning   | Friday morning
    - afternoon | Friday afternoon
    """

    static func rows(_ json: String) throws -> AnvilLiveRows {
        try AnvilLiveRows(JSONDecoder().decode(AnvilJSON.self, from: Data(json.utf8)))
    }

    static let slots = """
    [{"value": "1000", "label": "10:00"},
     {"value": "1030", "label": "10:30"},
     {"value": 1400, "label": "14:00", "hint": "after lunch"}]
    """

    @Test("the stamp carries the offer, byte for byte as SPEC 6.2 prints it")
    func stampMatchesSpec() throws {
        let block = try #require(AnvilParser.parse(Self.fence).blocks.first)
        let source = try #require(block.liveSource)
        let rows = try Self.rows(Self.slots).options
        let stamp = try AnvilAnswer.choice(rows[1])
            .stamp(for: block, offered: AnvilLiveOffer(fn: source.fn, rows: rows), body: "I picked 10:30.")
        #expect(stamp.xml == """
        <stamp block="slot" kind="choice" value="1030" label="10:30" query="calendar.free">
          <offered value="1000" label="10:00"/>
          <offered value="1030" label="10:30"/>
          <offered value="1400" label="14:00" hint="after lunch"/>
        I picked 10:30.
        </stamp>
        """)
    }

    @Test("SPEC 4.1.3: a default the live rows do not hold arrived unchecked, so the stamp claims no defaults")
    func defaultsMatchTheRowsShown() throws {
        let block = try #require(AnvilParser.parse("""
        @choice id=slot select=many default=morning query="calendar.free"
        - morning | Morning
        - noon    | Noon
        """).blocks.first)
        #expect(block.defaulted == ["morning"])
        let rows = try Self.rows(Self.slots).options
        let stamp = try AnvilAnswer.choices([rows[0]]).stamp(for: block, offered: AnvilLiveOffer(fn: "calendar.free", rows: rows))
        #expect(stamp.attribute("default") == nil)
        #expect(stamp.body == "I picked 10:00.")
        let written = try AnvilAnswer.choices([block.options[0]]).stamp(for: block, offered: nil)
        #expect(written.attribute("default") == "accepted")
    }

    /// Offered rows come from the host and are untrusted (SPEC 8.1). Two rows
    /// answering to `a` stamped `values="a,a" labels="A,A again"` and wrote two
    /// `<offered value="a">`: a record that cannot say which row was shown.
    @Test("SPEC 8.1: offered rows are held to one row per value, the first winning")
    func offeredRowsKeepOnePerValue() throws {
        let block = try #require(AnvilParser.parse("""
        @choice id=c select=many default=a query="x.y"
        - a | A
        - b | B
        """).blocks.first)
        let rows = [AnvilOption(id: "a", title: "A"), AnvilOption(id: "a", title: "A again"), AnvilOption(id: "b", title: "B")]
        let stamp = try AnvilAnswer.choices([rows[0]]).stamp(for: block, offered: AnvilLiveOffer(fn: "x.y", rows: rows))
        #expect(stamp.attribute("values") == "a")
        #expect(stamp.attribute("labels") == "A")
        #expect(stamp.attribute("default") == "accepted")
        #expect(stamp.xml.components(separatedBy: "<offered value=\"a\"").count - 1 == 1)
        #expect(!stamp.xml.contains("A again"))
    }

    /// A pick is untrusted input (SPEC 8.1), and the reference refuses the
    /// same row picked twice: no human gave that answer. AnvilKit kept one
    /// and stamped it.
    @Test("SPEC 8.1: the same row picked twice is refused, written rows or offered")
    func samePickTwiceIsRefused() throws {
        let block = try #require(AnvilParser.parse("@choice id=c select=many query=\"x.y\"\n- a | A\n- b | B").blocks.first)
        let written = #expect(throws: AnvilRefusal.self) {
            try AnvilAnswer.choices([block.options[0], block.options[0]]).stamp(for: block)
        }
        #expect(written?.description == "the same row was picked twice")
        let rows = [AnvilOption(id: "a", title: "A"), AnvilOption(id: "a", title: "A again")]
        let offered = #expect(throws: AnvilRefusal.self) {
            try AnvilAnswer.choices(rows).stamp(for: block, offered: AnvilLiveOffer(fn: "x.y", rows: rows))
        }
        #expect(offered?.description == "the same row was picked twice")
    }

    /// The stamp writes `query=` as the rows' source: only the function the
    /// agent asked for can have offered them. Any function's rows were
    /// stamped, on a block with no `query=` too.
    @Test("SPEC 4.1.2: rows offered by a function the block does not call are refused")
    func offeredByAnotherFunctionIsRefused() throws {
        let block = try #require(AnvilParser.parse(Self.fence).blocks.first)
        let rows = try Self.rows(Self.slots).options
        #expect(throws: AnvilRefusal.notQueried(function: "mail.send")) {
            try AnvilAnswer.choice(rows[0]).stamp(for: block, offered: AnvilLiveOffer(fn: "mail.send", rows: rows))
        }
        #expect(AnvilRefusal.notQueried(function: "mail.send").description == "\"mail.send\" is not this block's query=")
        let plain = try #require(AnvilParser.parse("@choice id=p\n- a | A").blocks.first)
        #expect(throws: AnvilRefusal.notQueried(function: "calendar.free")) {
            try AnvilAnswer.choice(rows[0]).stamp(for: plain, offered: AnvilLiveOffer(fn: "calendar.free", rows: rows))
        }
        _ = try AnvilAnswer.choice(rows[0]).stamp(for: block, offered: AnvilLiveOffer(fn: "calendar.free", rows: rows))
    }

    /// Every block renders inert until the fence closes: one answered before
    /// its last row arrived is a question nobody finished reading.
    @Test("SPEC 5, 14.4: a block from a fence still streaming is refused, nested ones included")
    func streamingIsRefused() throws {
        let fence = "@choice id=c\n? Q\n- a | A\n- b | B"
        let open = try #require(AnvilParser.parse(fence, partial: true).blocks.first)
        #expect(open.isPartial)
        #expect(throws: AnvilRefusal.streaming) { try AnvilAnswer.choice(open.options[0]).stamp(for: open) }
        #expect(AnvilRefusal.streaming.description == "the fence is still streaming; nothing can be answered yet")
        let nested = try #require(AnvilParser.parse("@grid\n\(fence)", partial: true).blocks.first?.children.first)
        #expect(throws: AnvilRefusal.streaming) { try AnvilAnswer.choice(nested.options[0]).stamp(for: nested) }
        let closed = try #require(AnvilParser.parse(fence).blocks.first)
        #expect(!closed.isPartial)
        _ = try AnvilAnswer.choice(closed.options[0]).stamp(for: closed)
    }

    @Test("a stamped live block reads back exactly the rows it was shown, face included")
    func offeredRoundTrips() throws {
        // The block's own function: rows from any other are refused.
        let block = try #require(AnvilParser.parse("@gallery id=mood query=\"fonts.mood\"\n? Which feels right?").blocks.first)
        let rows = try Self.rows("""
        [{"value": "ed", "label": "Editorial", "img": "https://example.com/ed.jpg", "alt": "a serif page"},
         {"value": "br", "label": "Brutal", "swatch": ["#111", "#fff"], "danger": true},
         {"value": "q", "label": "say \\"hi\\"\\"/><offered value=\\"x"}]
        """).options
        let at = Date(timeIntervalSince1970: 1_800_000_000)
        let written = try AnvilAnswer.choice(rows[0]).stamp(for: block, offered: AnvilLiveOffer(fn: "fonts.mood", rows: rows), at: at)
        let read = try #require(AnvilStamp.read(written.xml).stamps.first)

        #expect(read.query == "fonts.mood")
        #expect(read.at == written.at)
        let back = try #require(read.offered)
        #expect(back == rows)
        #expect(read.picked == ["ed"])
    }

    @Test("a stamp with no offer says the written rows were shown")
    func noOfferMeansWrittenRows() throws {
        let block = try #require(AnvilParser.parse(Self.fence).blocks.first)
        let plain = try AnvilAnswer.choice(block.options[0]).stamp(for: block, offered: nil)
        #expect(try plain == AnvilAnswer.choice(block.options[0]).stamp(for: block))
        #expect(AnvilStamp.read(plain.xml).stamps.first?.offered == nil)
    }

    @Test("a function's 1 is a number and its true is a bool")
    func jsonIsReadStrictly() throws {
        let json = try JSONDecoder().decode(AnvilJSON.self, from: Data(#"[1, true, "1", null, 2.5]"#.utf8))
        #expect(json == .array([.number(1), .bool(true), .string("1"), .null, .number(2.5)]))
    }

    /// One rule, so one sentence, the reference's word for word: a function's
    /// rows said "the second was skipped" once per repeat while written rows
    /// said "only the first is drawn" once per value.
    @Test("a repeated value is said one way, written or returned by a function, once per value")
    func repeatedValueIsSaidOneWay() throws {
        let live = try Self.rows(#"[{"value": "a"}, {"value": "a"}, {"value": "a"}]"#).warnings
        #expect(live == ["more than one row answers to \"a\"; only the first is drawn"])
        let written = AnvilParser.parse("@choice id=c\n? Q\n- a | A\n- a | Again\n- a | Third").warnings.map(\.message)
        #expect(written == live)
    }

    @Test("the rows a function returns are warned about, never dropped in silence")
    func rowProblemsAreSaid() throws {
        let rows = try Self.rows(#"[{"label": "no value"}, {"value": "a"}, {"value": "a"}, 7]"#)
        #expect(rows.options.map(\.id) == ["a"])
        #expect(rows.warnings.count == 3)
        #expect(try Self.rows(#"{"rows": []}"#).warnings.count == 1)
    }
}
