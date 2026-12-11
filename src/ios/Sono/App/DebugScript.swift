#if DEBUG
import SonoCore
import SwiftUI
import UIKit

/// Debug builds only: drive the app from a launch environment variable, for tests without
/// touching the screen (and without sound: see `SONO_MUTE` and `SONO_FAKE_MIC` in AudioIO).
///
///     SONO_SCRIPT="nav:send;tab:text;text:hello;sendtext;wait:2;snap:send"
///
/// Commands: nav:<home|send|receive>, lang, tab:<file|text>, text:<s>, sendtext, demo:<bytes>,
/// file:<name>:<bytes>, json (a sample JSON message), image (a generated PNG), play, close,
/// speed:<robust|normal|fast|fastest|max>, style:<signal|genie|chimes|plain>, volume:<0.05–1>,
/// listen, stop, again, loop:<text> (a second core sends <text> into the simulated microphone:
/// needs SONO_FAKE_MIC=1; then `listen`), loopjson, loopfile:<bytes>, loopimage, wait:<seconds>, snap:<name> (PNG in
/// Documents), dump[:<name>] (the view as JSON in Documents), keep (the received file to Documents), event:<json>.
@MainActor
enum DebugScript {
    /// The second core of `loop`: a sender whose sound goes straight into the microphone path.
    private static var loopSender: SonoCore?

    static func run(_ model: AppModel) {
        guard let script = ProcessInfo.processInfo.environment["SONO_SCRIPT"], !script.isEmpty else { return }
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(600))
            for raw in script.split(separator: ";") {
                let cmd = raw.split(separator: ":", maxSplits: 1).map(String.init)
                let arg = cmd.count > 1 ? cmd[1] : ""
                print("[sono-script] \(raw)")
                switch cmd[0] {
                case "nav": model.dispatch(Ev.navigate(Screen(rawValue: arg) ?? .home))
                case "lang": model.dispatch(Ev.toggleLang)
                case "tab": model.dispatch(Ev.sourceTab(arg))
                case "text": model.draft = arg
                case "sendtext": model.dispatch(Ev.sendText)
                case "demo":
                    let n = max(1, Int(arg) ?? 20000)
                    model.core.loadFile(name: "demo-\(n).bin", data: noise(n))
                case "file":
                    let parts = arg.split(separator: ":").map(String.init)
                    let n = max(1, Int(parts.count > 1 ? parts[1] : "") ?? 20000)
                    model.core.loadFile(name: parts.first ?? "demo.bin", data: noise(n))
                case "json":
                    model.draft = sampleJson
                    model.dispatch(Ev.textChanged(sampleJson))
                    model.dispatch(Ev.sendText)
                case "image":
                    model.core.loadFile(name: "circles.png", data: circles())
                case "play": model.dispatch(Ev.togglePlay)
                case "close": model.dispatch(Ev.closeSend)
                case "speed": model.dispatch(Ev.speed(arg))
                case "style": model.dispatch(Ev.style(arg))
                case "volume": model.dispatch(Ev.volume(Float(arg) ?? 0.9))
                case "listen": model.dispatch(Ev.startListening)
                case "stop": model.dispatch(Ev.stopListening)
                case "again": model.dispatch(Ev.receiveAnother)
                case "loop": loop(model, text: arg.isEmpty ? "Hello from SonoCode https://sonocode.link" : arg)
                case "loopjson": loop(model, text: sampleJson)
                case "loopfile": loop(model, file: ("demo-\(arg).bin", noise(max(1, Int(arg) ?? 6000))))
                case "loopimage": loop(model, file: ("circles.png", circles()))
                case "wait": try? await Task.sleep(for: .milliseconds(Int((Double(arg) ?? 1) * 1000)))
                case "snap": snap(arg.isEmpty ? "snap" : arg)
                case "dump":
                    try? model.core.view().write(to: documents.appendingPathComponent("view-\(arg.isEmpty ? "dump" : arg).json"), atomically: true, encoding: .utf8)
                case "keep":
                    // the received file, as received, to Documents/received-<name>
                    if let data = model.core.receivedBytes() {
                        try? data.write(to: documents.appendingPathComponent("received-\(model.core.receivedName() ?? "file")"))
                    }
                case "event":
                    if let o = try? JSONSerialization.jsonObject(with: Data(arg.utf8)) as? [String: Any] { model.dispatch(o) }
                default: print("[sono-script] unknown command \(raw)")
                }
            }
        }
    }

    /// A second core plays `text`; its samples (48 kHz) feed the simulated microphone, so the
    /// whole receive path runs with no sound in the room.
    private static func loop(_ model: AppModel, text: String? = nil, file: (String, Data)? = nil) {
        let sender = SonoCore(listener: Silent())
        func send(_ e: [String: Any]) {
            if let d = try? JSONSerialization.data(withJSONObject: e), let s = String(data: d, encoding: .utf8) { try? sender.dispatch(eventJson: s) }
        }
        send(Ev.start(locale: "en"))
        send(Ev.navigate(.send))
        if let (name, data) = file {
            sender.loadFile(name: name, data: data)
        } else {
            send(Ev.textChanged(text ?? ""))
            send(Ev.sendText)
        }
        loopSender = sender
        model.audio.debugFeed = { n in sender.audioOut(frames: UInt32(n), rate: 48000) }
    }

    private final class Silent: ShellListener, @unchecked Sendable {
        func onUpdate(updateJson: String) {}
    }

    private static let sampleJson: String = {
        let obj: [String: Any] = ["name": "SonoCode", "version": 1, "list": [1, 2, 3, ["deep": true]],
                                  "url": "https://sonocode.link", "note": "用声音传文件", "nothing": NSNull()]
        let data = try! JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys, .withoutEscapingSlashes])
        return String(data: data, encoding: .utf8)!
    }()

    private static var documents: URL { FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0] }

    private static func noise(_ n: Int) -> Data {
        var arr = [UInt8](repeating: 0, count: n)
        var x: UInt32 = 0x9e3779b9
        for i in 0..<n {
            x ^= x << 13; x ^= x >> 17; x ^= x << 5
            arr[i] = UInt8(truncatingIfNeeded: x)
        }
        return Data(arr)
    }

    private static func circles() -> Data {
        let img = UIGraphicsImageRenderer(size: CGSize(width: 240, height: 160)).image { ctx in
            UIColor(red: 0.04, green: 0.05, blue: 0.08, alpha: 1).setFill()
            ctx.fill(CGRect(x: 0, y: 0, width: 240, height: 160))
            let colors: [UIColor] = [.systemTeal, .systemBlue, .systemPurple, .systemTeal]
            for i in 0..<4 {
                colors[i].setFill()
                ctx.cgContext.fillEllipse(in: CGRect(x: 20 + i * 52, y: 50, width: 44, height: 44))
            }
        }
        return img.pngData()!
    }

    static func snap(_ name: String) {
        guard let window = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let image = UIGraphicsImageRenderer(bounds: window.bounds).image { _ in
            window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
        }
        try? image.pngData()?.write(to: documents.appendingPathComponent("snap-\(name).png"))
    }
}
#endif
