import XCTest
@testable import HandyInputCore

/// A field like a real one: inserting replaces the marked text.
final class Field: TextClient {
    var bundleID = "com.example.app"
    var text = "", marked = "", accepts = true
    func insert(_ s: String) { if accepts { text += s; marked = "" } }
    func mark(_ s: String) { if accepts { marked = s } }
    var markedLength: Int? { marked.isEmpty ? nil : marked.utf16.count }
    var shown: String { text + marked }
}

final class SessionTests: XCTestCase {
    let field = Field()
    var secure = false
    func session(lineBreaks: Bool = false) -> Session {
        Session(client: field, allowLineBreaks: lineBreaks) { self.secure }
    }

    func testRevisesChangingWordsAndKeepsSettledOnes() {
        let s = session()
        XCTAssertNil(s.update(settled: "", changing: "the quick fax"))
        XCTAssertNil(s.update(settled: "the quick fox ", changing: "jumps ovr"))
        XCTAssertEqual(field.shown, "the quick fox jumps ovr")
        XCTAssertNil(s.update(settled: "jumps over 🦊", changing: ""))
        XCTAssertEqual(field.text, "the quick fox jumps over 🦊")
    }
    func testInsertsAWholeTranscriptOnce() {
        XCTAssertNil(session().update(settled: "Whole text.", changing: ""))
        XCTAssertEqual(field.text, "Whole text.")
    }
    func testFieldThatTakesNothingIsRejected() {
        field.accepts = false
        XCTAssertEqual(session().update(settled: "", changing: "hi"), .rejected)
        XCTAssertEqual(session().update(settled: "hi", changing: ""), .rejected)
    }
    func testStopsWhenTheUserChangesTheField() {
        let s = session()
        s.update(settled: "", changing: "send this")
        field.text += field.marked; field.marked = "" // Return in a chat app
        XCTAssertEqual(s.update(settled: "send this now", changing: ""), .edited)
        XCTAssertEqual(field.text, "send this")
    }
    func testNothingIsInsertedAfterFocusIsLost() {
        let s = session()
        s.update(settled: "one ", changing: "")
        s.focusLost()
        XCTAssertEqual(s.update(settled: "two", changing: "three"), .focus)
        XCTAssertEqual(field.shown, "one ")
    }
    func testPasswordFieldStopsInsertion() {
        let s = session()
        secure = true
        XCTAssertEqual(s.update(settled: "secret", changing: ""), .secure)
        XCTAssertEqual(field.shown, "")
    }
    func testLineBreaksBecomeSpacesUnlessAllowed() {
        session().update(settled: "a\nb\r\nc\td\u{1B}[A", changing: "")
        XCTAssertEqual(field.text, "a b c d[A")
        field.text = ""
        session(lineBreaks: true).update(settled: "a\nb", changing: "")
        XCTAssertEqual(field.text, "a\nb")
    }
    func testTerminalsNeverGetLineBreaks() {
        field.bundleID = "com.apple.Terminal"
        session(lineBreaks: true).update(settled: "rm x\ny", changing: "")
        XCTAssertEqual(field.text, "rm x y")
    }
    func testCancelRemovesOnlyChangingWords() {
        let s = session()
        s.update(settled: "keep ", changing: "drop")
        s.cancel()
        XCTAssertEqual(field.shown, "keep ")
        XCTAssertNotNil(s.update(settled: "more", changing: ""))
    }
    func testAbandonKeepsVisibleWords() {
        let s = session()
        s.update(settled: "a ", changing: "b")
        s.abandon()
        XCTAssertEqual(field.text, "a b")
    }
}
