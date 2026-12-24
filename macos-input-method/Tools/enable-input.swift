// Asks macOS to enable the installed input method, standing in for Handy.
import Carbon
import Foundation

let id = "com.pais.handy.dev.inputmethod.live"
let app = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Input Methods/HandyInput.app")

func source() -> TISInputSource? {
    let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
    return (TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource])?.first
}
func isEnabled() -> Bool {
    guard let source = source(), let value = TISGetInputSourceProperty(source, kTISPropertyInputSourceIsEnabled) else { return false }
    return CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(value).takeUnretainedValue())
}
if !isEnabled() {
    guard TISRegisterInputSource(app as CFURL) == noErr, let source = source() else {
        print("Not installed: \(app.path)")
        exit(1)
    }
    TISEnableInputSource(source)
    TISSelectInputSource(source)
    RunLoop.current.run(until: Date(timeIntervalSinceNow: 2))
}
if isEnabled(), let source = source() {
    print(TISSelectInputSource(source) == noErr ? "Ready: enabled and switched on" : "Enabled, but could not switch it on")
} else {
    print("Waiting for your approval. Click Allow if macOS asks, then run this again.")
}
