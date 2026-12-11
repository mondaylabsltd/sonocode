import Foundation

// Swift mirrors of the core's view model (src/app/core/src/app.rs, `ViewModel`) and of the update
// envelope (src/app/core/src/runtime.rs). Field names are the core's camelCase JSON; the
// contract is src/app/SHELLS.md.

struct UpdateWire: Decodable {
    let view: ViewModel
    let requests: [RequestWire]
}

struct RequestWire: Decodable {
    /// 0 = a notification: perform, never answer.
    let id: UInt64
    let op: OpWire
}

/// Every shell operation, flattened: `type` says which one, the rest are its fields.
struct OpWire: Decodable {
    let type: String
    var json: String?
    var on: Bool?
    var kind: String?
    var name: String?
    var mime: String?
    var pretty: Bool?
    var url: String?
}

enum Screen: String, Decodable { case home, send, receive }

struct ViewModel: Decodable, Equatable {
    var rev: UInt64
    var screen: Screen
    var lang: String // zh | en
    var platform: String
    /// "0.1.0 · 1a2b3c4 · 2026-12-11"
    var build: String
    var send: SendVM
    var recv: RecvVM
    var done: DoneVM?
}

struct SpeedVM: Decodable, Equatable, Hashable {
    var id: String // robust | normal | fast | fastest | max
    var label: String
    var rateText: String
}

struct SendVM: Decodable, Equatable {
    var phase: String // pick | preparing | ready
    var tab: String // file | text
    var textInfo: String
    var canSendText: Bool
    /// The file name, or "Message: …"
    var label: String
    var isText: Bool
    var sizeText: String
    var payloadText: String
    var estimateText: String
    var playedText: String
    var playing: Bool
    var speed: String
    var style: String // signal | genie | chimes | plain
    var volume: Float
    var volumeText: String
    var speeds: [SpeedVM]
    var error: String?
}

struct ProgressVM: Decodable, Equatable {
    var name: String
    var text: String
    var fraction: Double
    var etaText: String
}

struct AdviceVM: Decodable, Equatable {
    var warn: Bool
    var text: String
}

struct RecvVM: Decodable, Equatable {
    var phase: String // start | listening | done
    var micError: String? // denied | unavailable | failed
    var micErrorText: String?
    var micMessage: String?
    var heard: Bool
    var statusText: String
    /// No signal and no progress yet: show the "No signal yet" hint.
    var waiting: Bool
    var qualityText: String
    var senderText: String
    var rateText: String
    var levelText: String
    var clockText: String?
    var progress: ProgressVM?
    var advice: AdviceVM?
    var checksum: Bool
    var refused: String?
}

struct DoneVM: Decodable, Equatable {
    var name: String
    var sizeText: String
    var kind: String // message | json | text | image | file
    var mime: String
    var link: String?
    var chars: UInt64?
    var lines: UInt64?
    var timeText: String
    var pretty: Bool
    var wrap: Bool
    var font: Int
    var copied: Bool

    /// Text the reader shows (message, JSON, text).
    var isText: Bool { chars != nil }
    /// Identifies the received file, for views that load its content once.
    var contentKey: String { "\(name)|\(sizeText)|\(timeText)" }
}

/// Events, as the core's JSON vocabulary (src/app/core/src/app.rs `Event`).
enum Ev {
    static func start(locale: String) -> [String: Any] { ["type": "start", "locale": locale, "platform": "ios"] }
    static func navigate(_ s: Screen) -> [String: Any] { ["type": "navigate", "screen": s.rawValue] }
    static let toggleLang: [String: Any] = ["type": "toggle_lang"]
    static func appActive(_ on: Bool) -> [String: Any] { ["type": "app_active", "active": on] }
    static func sourceTab(_ t: String) -> [String: Any] { ["type": "source_tab", "tab": t] }
    static func textChanged(_ t: String) -> [String: Any] { ["type": "text_changed", "text": t] }
    static let pickFile: [String: Any] = ["type": "pick_file"]
    static let pickMedia: [String: Any] = ["type": "pick_media"]
    static let sendText: [String: Any] = ["type": "send_text"]
    static func speed(_ v: String) -> [String: Any] { ["type": "set_speed", "value": v] }
    static func style(_ v: String) -> [String: Any] { ["type": "set_style", "value": v] }
    static func volume(_ v: Float) -> [String: Any] { ["type": "set_volume", "value": v] }
    static let togglePlay: [String: Any] = ["type": "toggle_play"]
    static let closeSend: [String: Any] = ["type": "close_send"]
    static let startListening: [String: Any] = ["type": "start_listening"]
    static let stopListening: [String: Any] = ["type": "stop_listening"]
    static let receiveAnother: [String: Any] = ["type": "receive_another"]
    static let copy: [String: Any] = ["type": "copy"]
    static let openLink: [String: Any] = ["type": "open_link"]
    static let save: [String: Any] = ["type": "save"]
    static let share: [String: Any] = ["type": "share"]
    static let openFile: [String: Any] = ["type": "open_file"]
    static let openSettings: [String: Any] = ["type": "open_settings"]
    static func jsonView(pretty: Bool) -> [String: Any] { ["type": "set_json_view", "pretty": pretty] }
    static let toggleWrap: [String: Any] = ["type": "toggle_wrap"]
    static func font(_ d: Int) -> [String: Any] { ["type": "set_font", "delta": d] }
}
