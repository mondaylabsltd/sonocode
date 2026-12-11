import PhotosUI
import SonoCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// The shell's half of the bridge: forwards events to the core, shows its view, and performs
/// the operations it asks for (src/app/SHELLS.md). It decides nothing.
@MainActor
@Observable
final class AppModel {
    private(set) var view: ViewModel?
    private(set) var labels: [String: String] = [:]
    var showFileImporter = false
    // a picture or a video from the photo library, to send
    var showMediaPicker = false
    var mediaItem: PhotosPickerItem?
    /// The Text tab's message. The core keeps its own copy (`text_changed`) but does not send it
    /// back, so the field's text lives here and survives leaving the screen.
    var draft = ""

    @ObservationIgnored let core: SonoCore
    @ObservationIgnored let audio: AudioIO
    @ObservationIgnored private let listener: Listener
    @ObservationIgnored private let decoder = JSONDecoder()
    @ObservationIgnored private var labelsLang = ""
    @ObservationIgnored private var pendingPick: UInt64 = 0
    @ObservationIgnored private var pendingMedia: UInt64 = 0
    @ObservationIgnored private var awake = false

    init() {
        let listener = Listener()
        let core = SonoCore(listener: listener)
        self.listener = listener
        self.core = core
        self.audio = AudioIO(core: core)
        listener.model = self
        let locale = Locale.preferredLanguages.first ?? "en"
        dispatch(Ev.start(locale: locale))
        if let v = try? decoder.decode(ViewModel.self, from: Data(core.view().utf8)) {
            accept(v)
        }
        #if DEBUG
        DebugScript.run(self)
        #endif
    }

    func t(_ key: String) -> String { labels[key] ?? key }

    func dispatch(_ event: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: event), let json = String(data: data, encoding: .utf8) else { return }
        do {
            try core.dispatch(eventJson: json)
        } catch {
            print("[sono] rejected event \(json): \(error)")
        }
    }

    fileprivate func apply(_ json: String) {
        let update: UpdateWire
        do {
            update = try decoder.decode(UpdateWire.self, from: Data(json.utf8))
        } catch {
            print("[sono] undecodable update: \(error)")
            return
        }
        if update.view.rev >= (view?.rev ?? 0) {
            accept(update.view)
        }
        for r in update.requests {
            perform(r)
        }
    }

    private func accept(_ v: ViewModel) {
        if v.lang != labelsLang {
            labelsLang = v.lang
            if let dict = try? JSONSerialization.jsonObject(with: Data(sonoLabels(lang: v.lang).utf8)) as? [String: String] {
                labels = dict
            }
        }
        if v != view { view = v }
    }

    private func answer(_ id: UInt64, _ output: [String: Any]) {
        guard id != 0, let data = try? JSONSerialization.data(withJSONObject: output), let json = String(data: data, encoding: .utf8) else { return }
        do {
            try core.resolve(id: id, outputJson: json)
        } catch {
            print("[sono] rejected answer \(json): \(error)")
        }
    }

    private static func finished(_ ok: Bool, cancelled: Bool = false) -> [String: Any] {
        ["type": "finished", "ok": ok, "cancelled": cancelled]
    }

    // MARK: - operations

    private func perform(_ r: RequestWire) {
        let op = r.op
        switch op.type {
        case "load_prefs":
            if let json = UserDefaults.standard.string(forKey: "sono.prefs") {
                answer(r.id, ["type": "prefs", "json": json])
            } else {
                answer(r.id, ["type": "prefs"])
            }
        case "save_prefs":
            UserDefaults.standard.set(op.json, forKey: "sono.prefs")
        case "keep_awake":
            awake = op.on ?? false
            UIApplication.shared.isIdleTimerDisabled = awake
        case "haptic":
            Haptics.play(op.kind ?? "light")
        case "speaker_start":
            audio.startSpeaker()
        case "speaker_stop":
            audio.stopSpeaker()
        case "mic_start":
            let id = r.id
            audio.startMic { [weak self] result in
                DispatchQueue.main.async {
                    MainActor.assumeIsolated { self?.answer(id, result) }
                }
            }
        case "mic_stop":
            audio.stopMic()
        case "pick_file":
            pendingPick = r.id
            showFileImporter = true
        case "pick_media":
            pendingMedia = r.id
            mediaItem = nil
            showMediaPicker = true
        case "save_file", "share_file", "open_file":
            let id = r.id
            guard let name = op.name, let bytes = core.receivedBytes() else {
                answer(id, Self.finished(false))
                return
            }
            let mime = op.mime ?? "application/octet-stream"
            let done: (Bool, Bool) -> Void = { [weak self] ok, cancelled in self?.answer(id, Self.finished(ok, cancelled: cancelled)) }
            switch op.type {
            case "save_file": Files.save(bytes, name: name, mime: mime, done: done)
            case "share_file": Files.share(bytes, name: name, done: done)
            default: Files.preview(bytes, name: name, done: done)
            }
        case "copy_text":
            if let s = core.copyText(pretty: op.pretty ?? true) {
                UIPasteboard.general.string = s
            }
        case "open_url":
            if let s = op.url, let u = URL(string: s) { UIApplication.shared.open(u) }
        case "open_settings":
            if let u = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(u) }
        default:
            print("[sono] unknown operation \(op.type)")
            answer(r.id, Self.finished(false))
        }
    }

    // MARK: - pickers

    func fileImported(_ result: Result<URL, Error>) {
        let id = pendingPick
        pendingPick = 0
        guard case .success(let url) = result else {
            answer(id, Self.finished(false))
            return
        }
        load(url) { [weak self] ok in self?.answer(id, Self.finished(ok)) }
    }

    func fileImportCancelled() {
        answer(pendingPick, Self.finished(false, cancelled: true))
        pendingPick = 0
    }

    /// The photo library's picker closed: what was chosen is sent as it is stored (no
    /// conversion: a HEIC picture stays the smaller file it is), under a name made from the
    /// time, since the library hands out no file names without access to all of it.
    func mediaPicked() {
        let id = pendingMedia
        pendingMedia = 0
        guard let item = mediaItem else {
            answer(id, Self.finished(false, cancelled: true))
            return
        }
        mediaItem = nil
        let core = self.core
        let type = item.supportedContentTypes.first
        let video = type?.conforms(to: .movie) ?? false
        let ext = type?.preferredFilenameExtension ?? (video ? "mov" : "jpg")
        let stamp = DateFormatter()
        stamp.dateFormat = "yyyyMMdd-HHmmss"
        let name = "\(video ? "video" : "photo")-\(stamp.string(from: Date())).\(ext)"
        Task.detached(priority: .userInitiated) {
            let data = try? await item.loadTransferable(type: Data.self)
            if let data { core.loadFile(name: name, data: data) } else { core.loadFailed(message: "") }
            await MainActor.run { [weak self] in self?.answer(id, Self.finished(data != nil)) }
        }
    }

    /// Files opened with SonoCode from another app ("Open in…", share sheet): sent right away.
    func open(url: URL) {
        if view?.screen != .send { dispatch(Ev.navigate(.send)) }
        load(url) { _ in }
    }

    private func load(_ url: URL, done: @escaping @MainActor (Bool) -> Void) {
        let core = self.core
        Task.detached(priority: .userInitiated) {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let data = try? Data(contentsOf: url, options: .mappedIfSafe)
            if let data { core.loadFile(name: url.lastPathComponent, data: data) } else { core.loadFailed(message: "") }
            await done(data != nil)
        }
    }

    func scenePhase(_ active: Bool) {
        if active { UIApplication.shared.isIdleTimerDisabled = awake }
        dispatch(Ev.appActive(active))
    }
}

/// Receives the core's updates on any thread and applies them on the main thread, in order.
private final class Listener: ShellListener, @unchecked Sendable {
    weak var model: AppModel?

    func onUpdate(updateJson: String) {
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                self?.model?.apply(updateJson)
            }
        }
    }
}
