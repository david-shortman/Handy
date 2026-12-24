import Carbon
import Cocoa
import InputMethodKit

/// Installing and switching, run by Handy as `HandyInput --enable` and so on.
/// Enabling makes macOS ask the user once.
enum Setup {
    static func source() -> TISInputSource? {
        let filter = [kTISPropertyInputSourceID as String: Bundle.main.bundleIdentifier!] as CFDictionary
        return (TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource])?.first
    }
    static func flag(_ source: TISInputSource, _ key: CFString) -> Bool {
        guard let value = TISGetInputSourceProperty(source, key) else { return false }
        return CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(value).takeUnretainedValue())
    }
    /// Prints `missing`, `disabled`, `enabled` or `selected`.
    static func run(_ command: String) -> Int32 {
        var status: OSStatus = noErr
        switch command {
        case "--enable":
            status = TISRegisterInputSource(Bundle.main.bundleURL as CFURL)
            if status == noErr, let source = source() { status = TISEnableInputSource(source) }
        case "--select": if let source = source() { status = TISSelectInputSource(source) }
        case "--deselect": if let source = source() { status = TISDeselectInputSource(source) }
        case "--restart":
            // Makes macOS relaunch this if needed and reconnect the active field.
            // Switching off and on within one process has no effect, so each
            // half runs in its own.
            guard let source = source(), flag(source, kTISPropertyInputSourceIsEnabled) else { break }
            TISDeselectInputSource(source)
            guard let select = try? Process.run(Bundle.main.executableURL!, arguments: ["--select"]) else { return 1 }
            select.waitUntilExit()
            return select.terminationStatus
        case "--disable":
            if let source = source() { TISDeselectInputSource(source); status = TISDisableInputSource(source) }
        case "--status": break
        default:
            print("usage: HandyInput --status | --enable | --select | --deselect | --restart | --disable")
            return 64
        }
        if let source = source() {
            print(flag(source, kTISPropertyInputSourceIsSelected) ? "selected"
                : flag(source, kTISPropertyInputSourceIsEnabled) ? "enabled" : "disabled")
        } else {
            print("missing")
        }
        return status == noErr ? 0 : 1
    }
}

if let command = CommandLine.arguments.dropFirst().first(where: { $0.hasPrefix("--") }) {
    exit(Setup.run(command))
}
guard let name = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String,
      let inputServer = IMKServer(name: name, bundleIdentifier: Bundle.main.bundleIdentifier),
      let server = Server()
else {
    logger.fault("Could not start")
    exit(1)
}
withExtendedLifetime((inputServer, server)) { NSApplication.shared.run() }
