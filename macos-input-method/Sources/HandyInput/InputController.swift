import Carbon
import HandyInputCore
import InputMethodKit

/// macOS makes one per text input session, and says which one is active.
/// It deliberately handles no key events.
@objc(HandyInputController)
final class InputController: IMKInputController {
    private(set) static weak var active: InputController?
    private(set) static var connected = false

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        InputController.active = self
        InputController.connected = true
    }

    override func deactivateServer(_ sender: Any!) {
        // The next session can be activated before this one is deactivated.
        if InputController.active === self { InputController.active = nil }
        Dictation.current?.focusLeft(self)
        super.deactivateServer(sender)
    }
}

final class Field: TextClient {
    private static let atCursor = NSRange(location: NSNotFound, length: NSNotFound)
    private let input: IMKTextInput
    let bundleID: String

    init?(_ controller: InputController) {
        guard let input: IMKTextInput = controller.client() else { return nil }
        self.input = input
        bundleID = input.bundleIdentifier() ?? ""
    }
    func insert(_ text: String) { input.insertText(text, replacementRange: Field.atCursor) }
    func mark(_ text: String) {
        let end = NSRange(location: text.utf16.count, length: 0)
        input.setMarkedText(text, selectionRange: end, replacementRange: Field.atCursor)
    }
    var markedLength: Int? {
        let range = input.markedRange()
        return range.location == NSNotFound || range.length == 0 ? nil : range.length
    }
}

/// One caller's dictation. Main thread only.
final class Dictation {
    private(set) static weak var current: Dictation?
    private var session: Session?
    private weak var controller: InputController?

    func handle(_ request: Request) -> Response {
        switch request.op {
        case .begin: return begin(allowLineBreaks: request.allowLineBreaks ?? false)
        case .update:
            guard let session else { return Response(.ended, reason: .focus) }
            if let reason = session.update(settled: request.settled ?? "", changing: request.changing ?? "") {
                logger.info("Session ended: \(reason.rawValue, privacy: .public)")
                return Response(.ended, reason: reason)
            }
            return Response(.active)
        case .cancel:
            session?.cancel()
            return close()
        case .end:
            session?.abandon()
            return close()
        }
    }

    private func begin(allowLineBreaks: Bool) -> Response {
        guard Dictation.current == nil || Dictation.current === self else { return Response(.busy) }
        if IsSecureEventInputEnabled() { return Response(.ended, reason: .secure) }
        guard InputController.connected else { return Response(.starting) }
        guard let controller = InputController.active, let field = Field(controller) else { return Response(.noField) }
        self.controller = controller
        session = Session(client: field, allowLineBreaks: allowLineBreaks) { IsSecureEventInputEnabled() }
        Dictation.current = self
        return Response(.active, app: field.bundleID)
    }

    private func close() -> Response {
        session = nil
        if Dictation.current === self { Dictation.current = nil }
        return Response(.ended)
    }

    func abandon() {
        session?.abandon()
        _ = close()
    }

    func focusLeft(_ leaving: InputController) {
        if leaving === controller { session?.focusLost() }
    }
}
