import AVFoundation
import SonoCore

/// The two audio paths the core asks for: the speaker (`speaker_start` / `speaker_stop`) and the
/// microphone (`mic_start` / `mic_stop`). The core never needs both at once.
///
/// Engines are built, started and torn down on one serial queue (session activation can block);
/// the samples themselves never touch the main thread: the speaker's render block pulls them from
/// `audioOut` on the audio thread, the microphone's tap pushes them to `audioIn` on AVAudioEngine's
/// own tap thread.
final class AudioIO: @unchecked Sendable {
    typealias Answer = @Sendable ([String: Any]) -> Void

    private let core: SonoCore
    private let queue = DispatchQueue(label: "sono.audio", qos: .userInitiated)
    // state below: only on `queue`
    private var wantSpeaker = false
    private var wantMic = false
    private var micGeneration = 0
    /// The microphone was granted and opened: worth reopening after an interruption.
    private var micLive = false
    private var speaker: AVAudioEngine?
    private var mic: AVAudioEngine?
    private var observers: [NSObjectProtocol] = []

    /// Debug builds: the speaker's samples still go through the core (the spectrum moves) but the
    /// output is silence (`SONO_MUTE=1`); the microphone is simulated without opening the
    /// hardware (`SONO_FAKE_MIC=1`) and fed by `debugFeed` or faint noise.
    #if DEBUG
    static let muted = ProcessInfo.processInfo.environment["SONO_MUTE"] == "1"
    static let fakeMic = ProcessInfo.processInfo.environment["SONO_FAKE_MIC"] == "1"
    private var fakeTimer: DispatchSourceTimer?
    /// Samples (48 kHz) for the simulated microphone, e.g. a second core's sender.
    var debugFeed: (@Sendable (Int) -> [Float])?
    #else
    static let muted = false
    #endif

    init(core: SonoCore) {
        self.core = core
        let nc = NotificationCenter.default
        let session = AVAudioSession.sharedInstance()
        observers.append(nc.addObserver(forName: AVAudioSession.interruptionNotification, object: session, queue: nil) { [weak self] note in
            let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            if raw == AVAudioSession.InterruptionType.ended.rawValue { self?.queue.async { self?.revive(rebuild: false) } }
        })
        observers.append(nc.addObserver(forName: AVAudioSession.routeChangeNotification, object: session, queue: nil) { [weak self] _ in
            self?.queue.async { self?.revive(rebuild: false) }
        })
        observers.append(nc.addObserver(forName: AVAudioSession.mediaServicesWereResetNotification, object: session, queue: nil) { [weak self] _ in
            self?.queue.async { self?.revive(rebuild: true) }
        })
        // a new output or input (headphones, another sample rate) stops the engine: build it again
        observers.append(nc.addObserver(forName: .AVAudioEngineConfigurationChange, object: nil, queue: nil) { [weak self] note in
            guard let self, let engine = note.object as? AVAudioEngine else { return }
            self.queue.async {
                if engine === self.speaker || engine === self.mic { self.revive(rebuild: true) }
            }
        })
    }

    deinit {
        observers.forEach(NotificationCenter.default.removeObserver)
    }

    // MARK: - speaker

    func startSpeaker() {
        queue.async {
            self.wantSpeaker = true
            self.buildSpeaker()
        }
    }

    func stopSpeaker() {
        queue.async {
            self.wantSpeaker = false
            self.teardownSpeaker()
            self.deactivateIfIdle()
        }
    }

    private func buildSpeaker() {
        teardownSpeaker()
        let session = AVAudioSession.sharedInstance()
        do {
            // the media path: plays with the ring switch on silent, never the earpiece
            try session.setCategory(.playback, mode: .default, options: [])
            try session.setActive(true)
        } catch {
            print("[sono] speaker session: \(error)")
        }
        let engine = AVAudioEngine()
        let hw = engine.outputNode.outputFormat(forBus: 0)
        let rate = hw.sampleRate > 0 ? hw.sampleRate : (session.sampleRate > 0 ? session.sampleRate : 48000)
        let channels = AVAudioChannelCount(min(max(hw.channelCount, 1), 2))
        guard let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: channels) else { return }
        let core = self.core
        let muted = Self.muted
        let hz = UInt32(rate.rounded())
        // the core's callback, on the audio thread: it never blocks and returns silence when
        // nothing plays; the same mono sample goes to every channel
        let source = AVAudioSourceNode(format: format) { _, _, frameCount, abl -> OSStatus in
            let n = Int(frameCount)
            let samples = core.audioOut(frames: frameCount, rate: hz)
            let count = min(n, samples.count)
            for buffer in UnsafeMutableAudioBufferListPointer(abl) {
                guard let out = buffer.mData?.assumingMemoryBound(to: Float.self) else { continue }
                if muted || count == 0 {
                    out.update(repeating: 0, count: n)
                    continue
                }
                samples.withUnsafeBufferPointer { out.update(from: $0.baseAddress!, count: count) }
                if count < n { (out + count).update(repeating: 0, count: n - count) }
            }
            return noErr
        }
        engine.attach(source)
        engine.connect(source, to: engine.mainMixerNode, format: format)
        engine.mainMixerNode.outputVolume = 1
        do {
            engine.prepare()
            try engine.start()
            speaker = engine
        } catch {
            print("[sono] speaker start: \(error)")
        }
    }

    private func teardownSpeaker() {
        speaker?.stop()
        speaker = nil
    }

    // MARK: - microphone

    /// Opens the microphone with no voice processing (mode `.measurement`: no echo cancellation,
    /// noise suppression or automatic gain) and answers `{"type":"mic","ok":…}`.
    func startMic(answer: @escaping Answer) {
        queue.async {
            self.wantMic = true
            self.micGeneration += 1
            let generation = self.micGeneration
            #if DEBUG
            if Self.fakeMic {
                self.startFakeMic()
                answer(["type": "mic", "ok": true])
                return
            }
            #endif
            AVAudioApplication.requestRecordPermission { granted in
                self.queue.async {
                    guard granted else {
                        answer(["type": "mic", "ok": false, "error": "denied"])
                        return
                    }
                    guard self.wantMic, generation == self.micGeneration else {
                        answer(["type": "mic", "ok": false, "error": "failed", "message": "stopped"])
                        return
                    }
                    let result = self.buildMic()
                    self.micLive = result["ok"] as? Bool == true
                    answer(result)
                }
            }
        }
    }

    func stopMic() {
        queue.async {
            self.wantMic = false
            self.micLive = false
            self.micGeneration += 1
            #if DEBUG
            self.fakeTimer?.cancel()
            self.fakeTimer = nil
            #endif
            self.teardownMic()
            self.deactivateIfIdle()
        }
    }

    private func buildMic() -> [String: Any] {
        teardownMic()
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.record, mode: .measurement, options: [])
            try session.setActive(true)
        } catch {
            return ["type": "mic", "ok": false, "error": "failed", "message": error.localizedDescription]
        }
        guard session.isInputAvailable else {
            return ["type": "mic", "ok": false, "error": "unavailable"]
        }
        let engine = AVAudioEngine()
        let input = engine.inputNode
        let hw = input.outputFormat(forBus: 0)
        guard hw.sampleRate > 0, hw.channelCount > 0 else {
            return ["type": "mic", "ok": false, "error": "unavailable"]
        }
        let core = self.core
        // the hardware's own format (a different one would need a converter); channel 0 is the mono signal
        input.installTap(onBus: 0, bufferSize: 4096, format: nil) { buffer, _ in
            guard let ch = buffer.floatChannelData, buffer.frameLength > 0 else { return }
            let samples = Array(UnsafeBufferPointer(start: ch[0], count: Int(buffer.frameLength)))
            core.audioIn(samples: samples, rate: UInt32(buffer.format.sampleRate.rounded()))
        }
        do {
            engine.prepare()
            try engine.start()
            mic = engine
            return ["type": "mic", "ok": true]
        } catch {
            input.removeTap(onBus: 0)
            return ["type": "mic", "ok": false, "error": "failed", "message": error.localizedDescription]
        }
    }

    private func teardownMic() {
        if let engine = mic {
            engine.inputNode.removeTap(onBus: 0)
            engine.stop()
        }
        mic = nil
    }

    #if DEBUG
    private func startFakeMic() {
        fakeTimer?.cancel()
        let timer = DispatchSource.makeTimerSource(queue: DispatchQueue.global(qos: .userInitiated))
        let core = self.core
        var seed: UInt32 = 0x9e3779b9
        timer.schedule(deadline: .now() + 0.1, repeating: 0.1)
        timer.setEventHandler { [weak self] in
            let block = 4800
            var samples = self?.debugFeed?(block) ?? []
            if samples.isEmpty {
                samples = (0..<block).map { _ in
                    seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5
                    return (Float(seed) / Float(UInt32.max) - 0.5) * 0.004
                }
            }
            core.audioIn(samples: samples, rate: 48000)
        }
        fakeTimer = timer
        timer.resume()
    }
    #endif

    // MARK: - session

    /// After an interruption, a route change or a reset: start again what is needed and stopped.
    private func revive(rebuild: Bool) {
        if wantSpeaker && (rebuild || !(speaker?.isRunning ?? false)) {
            buildSpeaker()
        }
        #if DEBUG
        if Self.fakeMic { return }
        #endif
        if wantMic && micLive && (rebuild || !(mic?.isRunning ?? false)) {
            let result = buildMic()
            if result["ok"] as? Bool != true { print("[sono] microphone restart: \(result)") }
        }
    }

    private func deactivateIfIdle() {
        guard !wantSpeaker && !wantMic else { return }
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
