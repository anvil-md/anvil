import Foundation
import Testing

@testable import AnvilKit

/// A conversation read for its ANVIL state: SPEC 7.1's laws over a real
/// sequence of turns.
@Suite("State from the transcript")
struct TranscriptTests {
    static let ask = """
    @choice id=deploy
    ? Where?
    - prod  | Production
    - stage | Staging
    """

    static func stamp(_ value: String, at: String? = nil, by: String? = nil) -> String {
        var attributes = "block=\"deploy\" kind=\"choice\" value=\"\(value)\" label=\"\(value)\""
        if let at { attributes += " at=\"\(at)\"" }
        if let by { attributes += " by=\"\(by)\"" }
        return "<stamp \(attributes)>I picked \(value).</stamp>"
    }

    @Test("the first stamp in history order decides the block")
    func firstWins() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "2", text: Self.stamp("stage")),
            .human(id: "3", text: Self.stamp("prod")),
        ])
        let entry = try #require(transcript.ledger["deploy"])
        #expect(entry.stamp?.picked == ["stage"])
    }

    @Test("a later stamp for the same block is kept, in order, and decides nothing")
    func laterIsKeptButInert() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "2", text: Self.stamp("stage")),
            .human(id: "3", text: Self.stamp("prod", by: "Marcus")),
            .human(id: "4", text: Self.stamp("stage", by: "Lisa")),
        ])
        let entry = try #require(transcript.ledger["deploy"])
        #expect(entry.stamp?.picked == ["stage"])
        #expect(entry.refused.map(\.picked) == [["prod"], ["stage"]])
        #expect(entry.refused.map(\.by) == ["Marcus", "Lisa"])
    }

    @Test("by= and at= are carried; a stamp without them takes its turn's author and time")
    func byAndAt() throws {
        let first = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "2", text: Self.stamp("prod", at: "2026-09-23T07:02:11Z", by: "Ana"), by: "relay-bot"),
        ])
        let stamp = try #require(first.ledger["deploy"]?.stamp)
        #expect(stamp.by == "Ana", "the stamp's own by= was overwritten by the turn's author")
        #expect(stamp.at == "2026-09-23T07:02:11Z")
        #expect(stamp.date != nil)

        let delivered = try Date("2026-09-23T09:30:00Z", strategy: .iso8601)
        let second = AnvilTranscript([.human(id: "2", text: Self.stamp("prod"), by: "Marcus", at: delivered)])
        #expect(second.ledger["deploy"]?.stamp?.by == "Marcus")
        #expect(second.ledger["deploy"]?.stamp?.date == delivered)

        let own = AnvilTranscript([
            .human(id: "2", text: Self.stamp("prod", at: "2026-09-23T07:02:11Z"), at: delivered),
        ])
        #expect(own.ledger["deploy"]?.stamp?.at == "2026-09-23T07:02:11Z", "delivery time overwrote the answer's")
    }

    @Test("a stamp in an AGENT turn stamps nothing: the client writes stamps, never the agent")
    func agentCannotStamp() {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask + "\n> " + Self.stamp("prod")]),
        ])
        #expect(transcript.ledger["deploy"] == nil)
    }

    @Test("a turn that is only stamps folds away; prose around a stamp stays")
    func folding() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "only", text: Self.stamp("prod")),
            .human(id: "mixed", text: "Staging first.\n" + Self.stamp("stage")),
            .human(id: "plain", text: "no stamps here"),
        ])
        #expect(try #require(transcript.folds["only"]).isHidden)
        #expect(try #require(transcript.folds["mixed"]).prose == "Staging first.")
        #expect(transcript.folds["plain"] == nil)
    }

    /// A host that reused a turn id took the whole transcript down:
    /// `Dictionary(uniqueKeysWithValues:)` traps on a repeated key. Keeping
    /// the first fold then drew every later turn with that id in the FIRST
    /// turn's words, since a host finds a fold by its turn's id, a turn with
    /// no stamp of its own included. Both turns are drawn either way, so the
    /// warning cannot say "only the first is drawn".
    @Test("human turns sharing an id: none is folded, so none is drawn in another's words, and it says so")
    func repeatedTurnIdIsSaid() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "h", text: "First.\n" + Self.stamp("stage")),
            .human(id: "h", text: "Second.\n" + Self.stamp("prod")),
            .human(id: "h", text: "Third.\n" + Self.stamp("prod")),
            .human(id: "q", text: "Plain words, no stamp."),
            .human(id: "q", text: "Then a pick.\n" + Self.stamp("prod")),
        ])
        #expect(transcript.folds["h"] == nil)
        #expect(transcript.folds["q"] == nil)
        #expect(transcript.warnings.map(\.message) == [
            "more than one turn has the id \"h\"; none of them is folded, each is drawn as sent",
            "more than one turn has the id \"q\"; none of them is folded, each is drawn as sent",
        ])
        // Every stamp is still history: the ledger is keyed by block, not turn.
        #expect(transcript.ledger["deploy"]?.stamp?.picked == ["stage"])
        #expect(transcript.ledger["deploy"]?.refused.count == 3)
    }

    @Test("a stamp whose block is not in the transcript is not folded away")
    func orphanStays() throws {
        let transcript = AnvilTranscript([.human(id: "h", text: Self.stamp("prod"))])
        let fold = try #require(transcript.folds["h"])
        #expect(!fold.isHidden)
        #expect(fold.orphans.map(\.block) == ["deploy"])
    }

    @Test("@void withdraws an open block, and a stamp after it is refused")
    func voidIsAbsorbing() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .agent(id: "2", fences: ["@void id=deploy reason=\"you said it in words\""]),
            .human(id: "3", text: Self.stamp("prod")),
        ])
        let entry = try #require(transcript.ledger["deploy"])
        #expect(entry.resolution == .void(reason: "you said it in words"))
        #expect(entry.refused.count == 1)
    }

    @Test("@void after a stamp changes nothing")
    func voidAfterStamp() throws {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: [Self.ask]),
            .human(id: "2", text: Self.stamp("prod")),
            .agent(id: "3", fences: ["@void id=deploy reason=late"]),
        ])
        #expect(transcript.ledger["deploy"]?.stamp?.picked == ["prod"])
    }

    /// Ids are compared as the reference compares them, scalar for scalar:
    /// `é` written as one scalar and as `e` plus a combining accent are two
    /// ids. Keyed by `String`, which compares canonically, they were one: the
    /// second block's own stamp was refused as a repeat of the first's, its
    /// turn and the first were "a shared id" and neither was folded, and a
    /// stamp for a block nobody asked counted as asked and was folded away.
    /// Literals throughout, so this reads the same against either key type.
    @Test("canonically equivalent ids are two blocks and two turns, as in the reference")
    func idsAreComparedScalarForScalar() throws {
        func stamp(_ block: String) -> String {
            "<stamp block=\"\(block)\" kind=\"choice\" value=\"a\" label=\"A\">A</stamp>"
        }
        #expect("caf\u{E9}" == "cafe\u{301}", "Swift's String says these are one; the reference says two")
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: ["@choice id=caf\u{E9}\n? Q\n- a | A"]),
            .human(id: "caf\u{E9}", text: "One.\n" + stamp("caf\u{E9}")),
            .human(id: "cafe\u{301}", text: "Two.\n" + stamp("cafe\u{301}")),
        ])
        #expect(transcript.ledger["caf\u{E9}"]?.refused.isEmpty == true, "another block's stamp was refused here")
        #expect(transcript.ledger["cafe\u{301}"]?.stamp?.block.isExactly("cafe\u{301}") == true)
        #expect(transcript.asked.contains("caf\u{E9}"))
        #expect(!transcript.asked.contains("cafe\u{301}"), "a block nobody asked counted as asked")
        #expect(transcript.folds["caf\u{E9}"]?.prose == "One.")
        #expect(transcript.folds["caf\u{E9}"]?.orphans.isEmpty == true)
        #expect(transcript.folds["cafe\u{301}"]?.prose == "Two.")
        #expect(transcript.folds["cafe\u{301}"]?.orphans.count == 1, "its block is not on screen, so its stamp stays")
        #expect(transcript.warnings.isEmpty)
    }

    /// The same rule for the rows a stamp picked. A block can hold both
    /// spellings as two rows (S1); a `Set<String>` of picked ids held one, and
    /// `role(of:)` drew the row nobody picked as picked.
    @Test("a picked row is the row with that exact id, not one canonically equal to it")
    func pickedRowsAreExact() {
        let one = AnvilOption(id: "caf\u{E9}", title: "One")
        let two = AnvilOption(id: "cafe\u{301}", title: "Two")
        #expect(AnvilAnswer.choices([one, two]).pickedIDs.count == 2, "two picked rows became one")
        let state = AnvilState.stamped(picked: AnvilAnswer.choice(one).pickedIDs, time: "2026-12-03T10:00:00Z")
        #expect(state.role(of: one) == .picked)
        #expect(state.role(of: two) == .rejected, "the row nobody picked was drawn as picked")
    }

    @Test("blocks inside a layout are asked too")
    func nestedBlocksAreAsked() {
        let transcript = AnvilTranscript([
            .agent(id: "1", fences: ["@grid cols=2\n" + Self.ask + "\n@end"]),
        ])
        #expect(transcript.asked.contains("deploy"))
    }
}
