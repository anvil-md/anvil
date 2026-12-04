import Foundation
import Testing

@testable import AnvilKit

/// The one serializer, held to SPEC 6.2's own literals.
///
/// Each test parses the block the way an agent would write it (SPEC 4's
/// examples), answers it the way a human would, and compares the result to the
/// stamp SPEC 6.2 prints for it, byte for byte. The body is passed explicitly
/// because the SPEC's courtesy sentences are prose; everything else -- kind,
/// attribute order, children, escaping, masking -- is the serializer's.
@Suite("The stamp serializer matches SPEC 6.2")
struct StampSerializerTests {
    static func block(_ fence: String) throws -> AnvilDocument.Parsed {
        try #require(AnvilParser.parse(fence).blocks.first)
    }

    @Test("@choice select=one")
    func choiceOne() throws {
        let block = try Self.block("""
        @choice id=project-kind
        ? What are we actually building?
        - site    | Marketing site     | pages, no login
        - product | Product UI         | accounts, state, real users
        - !scrap  | Start from scratch | we bin the existing brand
        """)
        let stamp = try AnvilAnswer.choice(block.options[1]).stamp(for: block, body: "It is a product UI.")
        #expect(stamp.xml == """
        <stamp block="project-kind" kind="choice" value="product" label="Product UI">
        It is a product UI.
        </stamp>
        """)
    }

    /// Row order, whatever the click order: the same answer is the same stamp,
    /// byte for byte with the reference's (`stampAnswer` in @anvil-md/parser).
    @Test("@gallery select=many stamps as a gallery, in row order whatever the click order")
    func galleryMany() throws {
        let block = try Self.block("""
        @gallery id=mood select=many
        ? Which of these feel right?
        - ed | Editorial
        - br | Brutal
        - so | Soft
        """)
        let stamp = try AnvilAnswer.choices([block.options[1], block.options[0]])
            .stamp(for: block, body: "I picked Editorial and Brutal.")
        #expect(stamp.xml == """
        <stamp block="mood" kind="gallery" values="ed,br" labels="Editorial,Brutal">
        I picked Editorial and Brutal.
        </stamp>
        """)
    }

    @Test("@input: block order, empty fields left out, the secret masked")
    func inputMasksTheSecret() throws {
        let block = try Self.block("""
        @input id=company submit="That's us"
        ? Tell me who you are
        _ legal*  | text     | Legal name      | Acme Ltd
        _ site    | url      | Current website | https://…
        _ token   | secret   | API key
        _ context | longtext | Anything I should know
        """)
        let stamp = try AnvilAnswer.input(fields: ["token": "fake-key-for-tests", "legal": "Acme Ltd", "context": ""])
            .stamp(for: block, body: "I filled in the company details.")
        #expect(stamp.xml == """
        <stamp block="company" kind="input">
          <field name="legal">Acme Ltd</field>
          <field name="token">••••••</field>
        I filled in the company details.
        </stamp>
        """)
        #expect(!stamp.xml.contains("fake-key-for-tests"), "a secret reached the transcript")
    }

    @Test("@scale")
    func scale() throws {
        let block = try Self.block("""
        @scale id=tone steps=5
        ? Set the dials
        % formal | Formal | Playful | 2
        """)
        let stamp = try AnvilAnswer.scale(values: ["formal": 2]).stamp(for: block, body: "")
        #expect(stamp.xml == """
        <stamp block="tone" kind="scale" steps="5">
          <dial name="formal" value="2" norm="0.25" poles="Formal|Playful"/>
        </stamp>
        """)
    }

    @Test("@scale with two dials takes an untouched dial's default")
    func scaleTwoDials() throws {
        let block = try Self.block("""
        @scale id=tone steps=5
        ? Set the dials
        % formal | Formal | Playful | 2
        % dense  | Dense  | Airy    | 3
        """)
        let stamp = try AnvilAnswer.scale(values: ["formal": 5]).stamp(for: block)
        #expect(stamp.children.map { $0.attribute("value") } == ["5", "3"])
        #expect(stamp.children.map { $0.attribute("norm") } == ["1", "0.5"])
    }

    static let gdrive = """
    @connect id=gdrive provider=google-drive submit=Connect
    ? Connect Google Drive
    : So I can read Products and Brand
    - drive.readonly | Read your files       | never write, never delete
    - drive.metadata | See file names
    - !drive.file    | Create and edit files | I can overwrite what I make
    """

    @Test("@connect connected")
    func connectConnected() throws {
        let block = try Self.block(Self.gdrive)
        let at = try Date("2026-09-23T14:02:00Z", strategy: .iso8601)
        let stamp = try AnvilAnswer.connect(state: "connected", granted: ["drive.readonly", "drive.metadata"], account: nil)
            .stamp(for: block, at: at, by: "Jonas", body: "I connected Google Drive.")
        #expect(stamp.xml == """
        <stamp block="gdrive" kind="connect" state="connected" provider="google-drive" \
        values="drive.readonly,drive.metadata" labels="Read your files,See file names" \
        at="2026-09-23T14:02:00Z" by="Jonas">
        I connected Google Drive.
        </stamp>
        """)
    }

    @Test("@connect partial names the refused scope")
    func connectPartial() throws {
        let block = try Self.block(Self.gdrive)
        let stamp = try AnvilAnswer.connect(state: "partial", granted: ["drive.readonly", "drive.metadata"], account: nil)
            .stamp(for: block)
        #expect(stamp.attribute("state") == "partial")
        #expect(stamp.attribute("values") == "drive.readonly,drive.metadata")
        #expect(stamp.attribute("labels") == "Read your files,See file names")
        #expect(stamp.attribute("refused") == "drive.file")
    }

    @Test("@connect declined")
    func connectDeclined() throws {
        let block = try Self.block(Self.gdrive)
        let stamp = try AnvilAnswer.connect(state: "declined", granted: [], account: nil)
            .stamp(for: block, body: "I would rather not connect that.")
        #expect(stamp.xml == """
        <stamp block="gdrive" kind="connect" state="declined" provider="google-drive">
        I would rather not connect that.
        </stamp>
        """)
    }

    /// SPEC 6.5: `.connect` stamped a `@choice` as `kind="choice" state=…`, and
    /// any state at all, `state="sent"` included.
    @Test("@connect is refused off a @connect, and for a state that is none of its three")
    func connectRefusals() throws {
        let choice = try Self.block("@choice id=c\n- a | A")
        let gdrive = try Self.block(Self.gdrive)
        let code = { (answer: AnvilAnswer, block: AnvilDocument.Parsed) -> String in
            do throws(AnvilRefusal) { return try answer.stamp(for: block).xml } catch { return error.code }
        }
        #expect(code(.connect(state: "connected", granted: ["a"], account: nil), choice) == "wrongKind")
        #expect(code(.connect(state: "sent", granted: [], account: nil), gdrive) == "badShape")
        #expect(code(.connect(state: "Connected", granted: [], account: nil), gdrive) == "badShape")
        // badShape before wrongKind, as SPEC 6.5 orders them.
        #expect(code(.connect(state: "sent", granted: [], account: nil), choice) == "badShape")
        // A granted scope the block never asked for is not a grant of it.
        #expect(code(.connect(state: "connected", granted: ["drive.admin"], account: nil), gdrive) == "notOffered")
    }

    @Test("one escaping policy: attributes, field text and body")
    func escapesEverything() throws {
        let block = try Self.block("""
        @input id=x
        _ note | text
        """)
        let stamp = try AnvilAnswer.input(fields: ["note": "a</field><field name=\"y\">b & \"c\""])
            .stamp(for: block, by: "Ana \"the\" <boss>", body: "Tom & <Jerry>")
        #expect(stamp.xml.contains("<field name=\"note\">a&lt;/field&gt;&lt;field name=&quot;y&quot;&gt;b &amp; &quot;c&quot;</field>"))
        #expect(stamp.xml.contains("by=\"Ana &quot;the&quot; &lt;boss&gt;\""))
        #expect(stamp.xml.contains("Tom &amp; &lt;Jerry&gt;"))
    }

    @Test("at= is ISO 8601, by= only when given")
    func atAndBy() throws {
        let block = try Self.block("@choice id=a\n- x | X")
        let at = try Date("2026-09-23T07:02:11Z", strategy: .iso8601)
        let with = try AnvilAnswer.choice(block.options[0]).stamp(for: block, at: at, by: "Marcus")
        #expect(with.at == "2026-09-23T07:02:11Z")
        #expect(with.date == at)
        #expect(with.by == "Marcus")
        let without = try AnvilAnswer.choice(block.options[0]).stamp(for: block)
        #expect(without.at == nil)
        #expect(without.by == nil)
    }

    static let alerts = """
    @choice id=alerts select=many default=email,push
    ? Where should alerts go?
    - email | Email
    - push  | Push
    - sms   | SMS
    """

    @Test("SPEC 4.1.3: the defaults submitted untouched say accepted, and the sentence claims no pick")
    func defaultsAccepted() throws {
        let block = try Self.block(Self.alerts)
        #expect(block.defaulted == ["email", "push"])
        let stamp = try AnvilAnswer.choices([block.options[1], block.options[0]]).stamp(for: block)
        #expect(stamp.xml == """
        <stamp block="alerts" kind="choice" values="email,push" labels="Email,Push" default="accepted">
        I kept the defaults: Email and Push.
        </stamp>
        """)
    }

    @Test("SPEC 4.1.3: a row added or removed says changed; no defaults, no marker")
    func defaultsChanged() throws {
        let block = try Self.block(Self.alerts)
        let fewer = try AnvilAnswer.choices([block.options[0]]).stamp(for: block)
        #expect(fewer.attribute("default") == "changed")
        #expect(fewer.body == "I picked Email.")
        let more = try AnvilAnswer.choices(block.options).stamp(for: block)
        #expect(more.attribute("default") == "changed")
        let plain = try Self.block("@choice id=p select=many\n- a | A\n- b | B")
        #expect(try AnvilAnswer.choices([plain.options[0]]).stamp(for: plain).attribute("default") == nil)
        let single = try Self.block("@choice id=p default=a\n- a | A\n- b | B")
        #expect(single.defaulted.isEmpty)
        #expect(try AnvilAnswer.choice(single.options[0]).stamp(for: single).attribute("default") == nil)
    }

    @Test("SPEC 4.1.3: switches as they arrived say accepted; a left-out default stays on; a flip says changed")
    func defaultSwitches() throws {
        let block = try Self.block("""
        @input id=prefs default=digest
        ? Notifications
        _ digest | bool | Weekly digest
        _ promo  | bool | Product news
        _ name   | text | Name
        """)
        let kept = try AnvilAnswer.input(fields: ["promo": "false", "name": "Ana"]).stamp(for: block)
        #expect(kept.xml == """
        <stamp block="prefs" kind="input" default="accepted">
          <field name="digest">true</field>
          <field name="promo">false</field>
          <field name="name">Ana</field>
        I filled it in.
        </stamp>
        """)
        let off = try AnvilAnswer.input(fields: ["digest": "false"]).stamp(for: block)
        #expect(off.attribute("default") == "changed")
        #expect(off.xml.contains("<field name=\"digest\">false</field>"))
        #expect(try AnvilAnswer.input(fields: ["promo": "true"]).stamp(for: block).attribute("default") == "changed")
    }

    @Test("SPEC 11: a switch named twice is one switch, written once, and its untouched default is accepted")
    func defaultSwitchNamedTwice() throws {
        let block = try Self.block("@input id=p default=x\n_ x | bool | X\n_ x | bool | Again")
        #expect(try AnvilAnswer.input(fields: [:]).stamp(for: block).xml == """
        <stamp block="p" kind="input" default="accepted">
          <field name="x">true</field>
        I filled it in.
        </stamp>
        """)
    }

    @Test("SPEC 11: a dial named twice is one dial, written once with the setting the human made")
    func dialNamedTwice() throws {
        let block = try Self.block("@scale id=s steps=5\n% x | Lo | Hi | 2\n% x | A | B | 4")
        #expect(try AnvilAnswer.scale(values: ["x": 5]).stamp(for: block).xml == """
        <stamp block="s" kind="scale" steps="5">
          <dial name="x" value="5" norm="1" poles="Lo|Hi"/>
        I set x to 5 of 5.
        </stamp>
        """)
    }

    /// An answer is untrusted input (SPEC 8.1). AnvilKit clamped a notch off
    /// the track into range and dropped a dial name the block lacks, then
    /// stamped; the reference refuses both, and a refusal is the contract.
    @Test("SPEC 8.1: a notch off the track and a dial the block lacks are refused")
    func scaleAnswerIsRefused() throws {
        let block = try Self.block("@scale id=s steps=5\n% x | Lo | Hi | 2\n% y | Lo | Hi | 3")
        for (values, code): (AnvilAnswer.Named<Int>, String) in [
            (["x": 9], "notANotch"),
            (["y": 0], "notANotch"),
            (["x": 2, "z": 3], "notADial"),
        ] {
            let refusal = #expect(throws: AnvilRefusal.self) { try AnvilAnswer.scale(values: values).stamp(for: block) }
            #expect(refusal?.code == code, "\(values)")
        }
        #expect(try AnvilAnswer.scale(values: ["x": 5, "y": 1]).stamp(for: block).body == "I set x to 5 of 5 and y to 1 of 5.")
    }

    /// Names are pairs, so `é` and `e` + U+0301 are two (the corpus pins
    /// what each stamps); as a `[String: String]` literal the two were one
    /// key and the literal trapped. One name given twice is no answer the
    /// reference could be handed, an object holding each key once: badShape,
    /// before the kind is looked at.
    @Test("SPEC 6.5: a name answered twice is badShape; two spellings are two names")
    func namedTwice() throws {
        let input = try Self.block("@input id=i\n_ a | text")
        let scale = try Self.block("@scale id=s\n% a | Lo | Hi | 2")
        let spelled = AnvilAnswer.input(fields: ["\u{e9}": "1", "e\u{301}": "2"])
        if case let .input(fields) = spelled { #expect(fields.entries.count == 2) }
        for (answer, block) in [
            (AnvilAnswer.input(fields: ["a": "x", "a": "y"]), input),
            (.input(fields: ["a": "x", "a": "y"]), scale),
            (.scale(values: ["a": 1, "a": 2]), scale),
        ] {
            do throws(AnvilRefusal) {
                _ = try answer.stamp(for: block)
                Issue.record("stamped \(answer)")
            } catch {
                #expect(error.code == "badShape", "\(error)")
            }
        }
    }

    /// SPEC 3.2: two spellings are two strings. Compared as Strings, `é` and
    /// `e` + U+0301 were one, so two stamps that write different bytes were
    /// equal, and a Set kept one of them.
    @Test("SPEC 3.2: stamps, attributes and children are equal scalar for scalar, never canonically")
    func stampsCompareScalars() {
        let (nfc, nfd) = ("\u{e9}", "e\u{301}")
        let stamps = [
            (AnvilStamp(block: nfc, kind: "choice"), AnvilStamp(block: nfd, kind: "choice")),
            (AnvilStamp(block: "b", kind: nfc), AnvilStamp(block: "b", kind: nfd)),
            (AnvilStamp(block: "b", kind: "k", body: nfc), AnvilStamp(block: "b", kind: "k", body: nfd)),
            (AnvilStamp(block: "b", kind: "k", attributes: [.init("label", nfc)]), AnvilStamp(block: "b", kind: "k", attributes: [.init("label", nfd)])),
            (AnvilStamp(block: "b", kind: "k", children: [.init("field", text: nfc)]), AnvilStamp(block: "b", kind: "k", children: [.init("field", text: nfd)])),
        ]
        for (a, b) in stamps {
            #expect(!a.xml.isExactly(b.xml))
            #expect(a != b, "\(a.xml)")
            #expect(Set([a, b]).count == 2, "\(a.xml)")
        }
        #expect(AnvilStamp.Attribute(nfc, "v") != AnvilStamp.Attribute(nfd, "v"))
        #expect(Set([AnvilStamp.Attribute("k", nfc), AnvilStamp.Attribute("k", nfd)]).count == 2)
        #expect(AnvilStamp.Child(nfc) != AnvilStamp.Child(nfd))
        #expect(Set([AnvilStamp.Child("f", text: nfc), AnvilStamp.Child("f", text: nfd)]).count == 2)
        // The same scalars are still one stamp, whatever its local id.
        #expect(AnvilStamp(block: nfc, kind: "k") == AnvilStamp(block: nfc, kind: "k"))
        #expect(Set([AnvilStamp(block: nfd, kind: "k"), AnvilStamp(block: nfd, kind: "k")]).count == 1)
    }

    /// SPEC 6.5. The block decides the stamp's shape and its words: AnvilKit
    /// wrote `.choice` as value= on a select=many block and stamped whatever
    /// title the answer carried, which the reference never does.
    @Test("SPEC 6.5: the block's select= shapes the stamp, and the row's own label is the one written")
    func blockShapesThePick() throws {
        let many = try Self.block("@choice id=m select=many\n- a | Alpha\n- b | Beta")
        let stamp = try AnvilAnswer.choice(AnvilOption(id: "b", title: "Whatever the host said")).stamp(for: many)
        #expect(stamp.attribute("values") == "b")
        #expect(stamp.attribute("labels") == "Beta")
        #expect(stamp.attribute("value") == nil)

        let one = try Self.block("@choice id=o\n- a | Alpha\n- b | Beta")
        let refusal = #expect(throws: AnvilRefusal.self) {
            try AnvilAnswer.choices([one.options[0], one.options[1]]).stamp(for: one)
        }
        #expect(refusal?.code == "wrongCount")
    }

    @Test("every default courtesy sentence is a sentence")
    func defaultBodies() throws {
        let choice = try Self.block("@choice id=a\n- x | Ship it")
        #expect(try AnvilAnswer.choice(choice.options[0]).stamp(for: choice).body == "I picked Ship it.")
        let scale = try Self.block("@scale id=s\n% firm | Loose | Locked | 4")
        #expect(try AnvilAnswer.scale(values: [:]).stamp(for: scale).body == "I set firm to 4 of 5.")
    }
}
