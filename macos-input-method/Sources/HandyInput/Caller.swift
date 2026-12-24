import Foundation
import Security

/// Checks that the process on the other end of a socket is Handy, by its code
/// signature. The audit token names that exact process, so unlike a pid it
/// cannot be reused by another one.
enum Caller {
    private static let identifiers = ["com.pais.handy", "com.pais.handy.dev", "com.pais.handy.live-ctl"]

    /// Callers must be signed by the team that signed this input method.
    /// Without a team (an ad-hoc build) nobody can be told apart: refuse all.
    private static let requirement: SecRequirement? = {
        var code: SecCode?, file: SecStaticCode?, info: CFDictionary?
        guard SecCodeCopySelf([], &code) == errSecSuccess, let code,
              SecCodeCopyStaticCode(code, [], &file) == errSecSuccess, let file,
              SecCodeCopySigningInformation(file, SecCSFlags(rawValue: kSecCSSigningInformation), &info) == errSecSuccess,
              let team = (info as? [CFString: Any])?[kSecCodeInfoTeamIdentifier] as? String
        else { return nil }
        let names = identifiers.map { "identifier \"\($0)\"" }.joined(separator: " or ")
        let text = "anchor apple generic and certificate leaf[subject.OU] = \"\(team)\" and (\(names))"
        var requirement: SecRequirement?
        SecRequirementCreateWithString(text as CFString, [], &requirement)
        return requirement
    }()

    static func isHandy(_ socket: Int32) -> Bool {
        guard let requirement else { return false }
        var token = audit_token_t()
        var size = socklen_t(MemoryLayout<audit_token_t>.size)
        guard getsockopt(socket, SOL_LOCAL, LOCAL_PEERTOKEN, &token, &size) == 0 else { return false }
        let data = withUnsafeBytes(of: &token) { Data($0) }
        var code: SecCode?
        guard SecCodeCopyGuestWithAttributes(nil, [kSecGuestAttributeAudit: data] as CFDictionary, [], &code) == errSecSuccess,
              let code else { return false }
        return SecCodeCheckValidity(code, [], requirement) == errSecSuccess
    }
}
