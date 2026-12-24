/// One JSON object per line, in both directions. Mirrored in
/// `src-tauri/live-input/src/protocol.rs`.
public struct Request: Codable {
    public enum Operation: String, Codable { case begin, update, cancel, end }
    public var op: Operation
    public var settled: String?
    public var changing: String?
    public var allowLineBreaks: Bool?
}

public struct Response: Codable, Equatable {
    public enum Status: String, Codable {
        /// The session is accepting text.
        case active
        /// The session is over; `reason` says why.
        case ended
        /// `begin` found no field to write to.
        case noField
        /// Another dictation is running.
        case busy
        /// No field has connected since this process started. After a crash
        /// none does until the input source is switched off and on.
        case starting
    }
    public var status: Status
    public var reason: EndReason?
    public var app: String?

    public init(_ status: Status, reason: EndReason? = nil, app: String? = nil) {
        self.status = status
        self.reason = reason
        self.app = app
    }
}
