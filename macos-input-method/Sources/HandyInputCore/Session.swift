/// The text field a dictation goes into.
public protocol TextClient: AnyObject {
    var bundleID: String { get }
    /// Inserts final text, replacing the marked text if there is any.
    func insert(_ text: String)
    /// Shows `text` as marked (provisional) text, replacing the previous one.
    func mark(_ text: String)
    /// UTF-16 length of the field's marked text, `nil` when it has none.
    var markedLength: Int? { get }
}

/// Why a session stopped accepting text. The caller then falls back to the
/// clipboard, so every doubtful case ends the session instead of guessing.
public enum EndReason: String, Codable {
    /// Another app or field became active.
    case focus
    /// The field did not take the text.
    case rejected
    /// The user typed, clicked or sent the message while words were changing.
    case edited
    /// A password field is active.
    case secure
}

/// One dictation into one field.
public final class Session {
    private let client: TextClient
    private let isSecure: () -> Bool
    private let allowLineBreaks: Bool
    private var marked = ""
    public private(set) var ended: EndReason?

    public init(client: TextClient, allowLineBreaks: Bool = false, isSecure: @escaping () -> Bool) {
        self.client = client
        self.isSecure = isSecure
        self.allowLineBreaks = allowLineBreaks && !Terminals.contains(client.bundleID)
    }

    /// Inserts `settled` for good, then shows `changing` after it as marked text.
    @discardableResult
    public func update(settled: String, changing: String) -> EndReason? {
        guard ended == nil else { return ended }
        if isSecure() { return end(.secure) }
        // Marked text only disappears or changes length by someone else's hand.
        if !marked.isEmpty, client.markedLength != marked.utf16.count { return end(.edited) }

        let settled = clean(settled), changing = clean(changing)
        if !settled.isEmpty {
            // A field that takes marked text is there and listening; nothing
            // reports whether a plain insert arrived.
            if marked.isEmpty, !show(String(settled.prefix(1))) { return end(.rejected) }
            client.insert(settled)
            marked = ""
        }
        if changing != marked {
            guard show(changing) else { return end(.rejected) }
        }
        return nil
    }

    /// Removes the words still changing. Settled words stay.
    public func cancel() {
        if ended == nil, !marked.isEmpty { client.mark("") }
        marked = ""
        ended = ended ?? .focus
    }

    /// The caller went away: keep the words the user can see.
    public func abandon() {
        if ended == nil, !marked.isEmpty, client.markedLength == marked.utf16.count {
            client.insert(marked)
        }
        marked = ""
        ended = ended ?? .focus
    }

    public func focusLost() { ended = ended ?? .focus }

    private func end(_ reason: EndReason) -> EndReason {
        ended = reason
        return reason
    }

    private func show(_ text: String) -> Bool {
        client.mark(text)
        marked = text
        return text.isEmpty || client.markedLength == text.utf16.count
    }

    /// A line break can run a command or send a message, so it becomes a space
    /// unless the caller asked for it. Other control characters are dropped.
    private func clean(_ text: String) -> String {
        var out = String.UnicodeScalarView()
        let breaks = text.replacingOccurrences("\r\n", with: "\n").unicodeScalars
        for scalar in breaks {
            switch scalar {
            case "\n", "\r", "\u{0B}", "\u{0C}", "\u{85}", "\u{2028}", "\u{2029}":
                out.append(allowLineBreaks ? "\n" : " ")
            case "\t": out.append(" ")
            default:
                if scalar.properties.generalCategory != .control { out.append(scalar) }
            }
        }
        return String(out)
    }
}

extension String {
    fileprivate func replacingOccurrences(_ target: Character, with new: Character) -> String {
        String(map { $0 == target ? new : $0 })
    }
}

/// Apps where a line break runs a command, whatever the caller asked for.
public enum Terminals {
    static let bundleIDs: Set<String> = [
        "com.apple.Terminal", "com.googlecode.iterm2", "com.mitchellh.ghostty", "net.kovidgoyal.kitty",
        "org.alacritty", "dev.warp.Warp-Stable", "com.github.wez.wezterm", "co.zeit.hyper",
    ]
    static func contains(_ bundleID: String) -> Bool { bundleIDs.contains(bundleID) }
}
