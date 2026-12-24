import Foundation
import HandyInputCore
import os

let logger = Logger(subsystem: Bundle.main.bundleIdentifier ?? "HandyInput", category: "input")

/// Takes requests from Handy over a socket only this user can open. Text is
/// never logged.
final class Server {
    static var socketURL: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/\(Bundle.main.bundleIdentifier!)/input.sock")
    }
    private let listener: Int32

    init?() {
        let url = Server.socketURL
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true,
                                                 attributes: [.posixPermissions: 0o700])
        unlink(url.path)
        listener = socket(AF_UNIX, SOCK_STREAM, 0)
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let fits = url.path.utf8CString.count <= MemoryLayout.size(ofValue: address.sun_path)
        guard listener >= 0, fits else { return nil }
        withUnsafeMutableBytes(of: &address.sun_path) { path in
            url.path.utf8CString.withUnsafeBytes { path.copyMemory(from: $0) }
        }
        let bound = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(listener, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard bound == 0, chmod(url.path, 0o600) == 0, listen(listener, 4) == 0 else { return nil }
        Thread.detachNewThread { [self] in accept() }
    }

    private func accept() {
        while true {
            let connection = Darwin.accept(listener, nil, nil)
            guard connection >= 0 else { continue }
            var on: Int32 = 1
            setsockopt(connection, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
            guard Caller.isHandy(connection) else {
                logger.error("Refused a caller that is not Handy")
                close(connection)
                continue
            }
            Thread.detachNewThread { [self] in serve(connection) }
        }
    }

    private func serve(_ connection: Int32) {
        let handle = FileHandle(fileDescriptor: connection, closeOnDealloc: true)
        let dictation = Dictation()
        var buffer = Data()
        // `availableData` is empty once the caller hangs up or dies.
        while case let data = handle.availableData, !data.isEmpty {
            buffer.append(data)
            while let newline = buffer.firstIndex(of: 0x0A) {
                let line = buffer[buffer.startIndex..<newline]
                buffer = Data(buffer[(newline + 1)...])
                guard let request = try? JSONDecoder().decode(Request.self, from: line) else {
                    logger.error("Unreadable request")
                    return DispatchQueue.main.sync { dictation.abandon() }
                }
                let response = DispatchQueue.main.sync { dictation.handle(request) }
                guard var reply = try? JSONEncoder().encode(response) else { break }
                reply.append(0x0A)
                _ = reply.withUnsafeBytes { write(connection, $0.baseAddress, $0.count) }
            }
        }
        DispatchQueue.main.sync { dictation.abandon() }
    }
}
