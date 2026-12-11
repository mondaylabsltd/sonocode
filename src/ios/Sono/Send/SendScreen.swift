import SonoCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// The sender (the website's send page): choose a file or type a message; then a stage with the
/// live spectrum of what plays, three numbers and Pause / Stop. Speed, sound and volume stay
/// below in every phase.
struct SendScreen: View {
    @Environment(AppModel.self) private var model
    let view: ViewModel

    var body: some View {
        let s = view.send
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PageHeader(title: model.t("sendTitle"))
                switch s.phase {
                case "ready": OnAir(send: s)
                case "preparing": Preparing()
                default: Source(send: s)
                }
                if let err = s.error {
                    Text(err).font(.subheadline).foregroundStyle(Theme.red).fixedSize(horizontal: false, vertical: true)
                }
                SendSettings(send: s)
                VStack(alignment: .leading, spacing: 8) {
                    Tip(text: model.t("sendTip"))
                    Tip(text: model.t("silentTip"))
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 4)
            .padding(.bottom, 32)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
            .animation(.easeOut(duration: 0.2), value: s.phase)
        }
        .scrollDismissesKeyboard(.interactively)
        .scrollIndicators(.hidden)
    }
}

private struct Tip: View {
    let text: String
    var body: some View {
        Text(text).font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
    }
}

// MARK: - pick

private struct Source: View {
    @Environment(AppModel.self) private var model
    let send: SendVM
    @FocusState private var focused: Bool

    var body: some View {
        @Bindable var model = model
        VStack(alignment: .leading, spacing: 16) {
            Segmented(items: [("file", model.t("tabFile")), ("text", model.t("tabText"))], selected: send.tab) {
                focused = false
                model.dispatch(Ev.sourceTab($0))
            }
            if send.tab == "text" {
                ZStack(alignment: .topLeading) {
                    TextEditor(text: $model.draft)
                        .focused($focused)
                        .scrollContentBackground(.hidden)
                        .font(.body)
                        .foregroundStyle(Theme.text)
                        .padding(9)
                        .frame(minHeight: 160)
                        .accessibilityLabel(model.t("textPh"))
                    if model.draft.isEmpty {
                        Text(model.t("textPh")).font(.body).foregroundStyle(Theme.faint)
                            .padding(.horizontal, 14).padding(.vertical, 17).allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                .background(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).fill(Theme.bg2))
                .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).stroke(focused ? Theme.accent : Theme.line2, lineWidth: focused ? 1.5 : 1))
                .onChange(of: model.draft) { _, t in model.dispatch(Ev.textChanged(t)) }
                .onAppear { model.dispatch(Ev.textChanged(model.draft)) }
                .toolbar {
                    ToolbarItemGroup(placement: .keyboard) {
                        Spacer()
                        Button { focused = false } label: { Image(systemName: "keyboard.chevron.compact.down") }
                    }
                }
                // the paste control or the size on the left, Play on the right; stacked at large text sizes
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 10) {
                        textMeta
                        Spacer(minLength: 0)
                        playButton
                    }
                    VStack(alignment: .leading, spacing: 10) {
                        textMeta
                        playButton
                    }
                }
            } else {
                Button { model.dispatch(Ev.pickFile) } label: {
                    VStack(spacing: 8) {
                        Image(systemName: "doc.badge.plus").font(.largeTitle).foregroundStyle(Theme.accent)
                        Text(model.t("dropTitle")).font(.headline).foregroundStyle(Theme.text)
                        Text(model.t("dropDesc")).font(.subheadline).foregroundStyle(Theme.muted).multilineTextAlignment(.center)
                    }
                    .padding(24)
                    .frame(maxWidth: .infinity, minHeight: 180)
                    .background(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.bg2))
                    .overlay(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous)
                        .strokeBorder(Theme.line2, style: StrokeStyle(lineWidth: 1.5, dash: [6, 5])))
                    .contentShape(RoundedRectangle(cornerRadius: Theme.radius))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(model.t("choose"))
                .accessibilityHint(model.t("dropDesc"))
                Button { model.dispatch(Ev.pickMedia) } label: {
                    Label(model.t("chooseMedia"), systemImage: "photo.on.rectangle")
                }
                .buttonStyle(SonoButtonStyle(fill: true))
            }
        }
    }
}

extension Source {
    @ViewBuilder fileprivate var textMeta: some View {
        if model.draft.isEmpty {
            // the system paste control: reading the pasteboard on its tap needs no prompt
            PasteControl { model.draft = $0 }
        } else {
            Text(send.textInfo).font(.footnote).monospacedDigit().foregroundStyle(Theme.muted)
                .frame(minHeight: 44)
        }
    }

    fileprivate var playButton: some View {
        Button(model.t("sendText")) {
            focused = false
            model.dispatch(Ev.sendText)
        }
        .buttonStyle(SonoButtonStyle(kind: .primary))
        .disabled(!send.canSendText)
    }
}

private struct Preparing: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        VStack(spacing: 12) {
            ProgressView().controlSize(.large).tint(Theme.accent)
            Text(model.t("preparing")).font(.subheadline).foregroundStyle(Theme.muted)
        }
        .frame(maxWidth: .infinity, minHeight: 180)
        .background(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.stageBackground))
        .overlay(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).stroke(Theme.line, lineWidth: 1))
        .accessibilityElement(children: .combine)
    }
}

// MARK: - ready

private struct OnAir: View {
    @Environment(AppModel.self) private var model
    let send: SendVM

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Stage(core: model.core, color: nil, name: send.label, status: model.t(send.playing ? "playing" : "paused"), live: send.playing)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 100), spacing: 10)], spacing: 10) {
                StatTile(label: model.t("onAir"), value: send.payloadText)
                StatTile(label: model.t("onePass"), value: send.estimateText)
                StatTile(label: model.t("played"), value: send.playedText)
            }
            FlowRow(spacing: 10) {
                Button { model.dispatch(Ev.togglePlay) } label: {
                    Label(model.t(send.playing ? "pause" : "play"), systemImage: send.playing ? "pause.fill" : "play.fill")
                }
                .buttonStyle(SonoButtonStyle(kind: .primary))
                Button { model.dispatch(Ev.closeSend) } label: {
                    Label(model.t("close"), systemImage: "stop.fill")
                }
                .buttonStyle(SonoButtonStyle())
            }
        }
    }
}

/// The spectrum stage of both screens: bars, and under them the name and a status pill.
struct Stage: View {
    let core: SonoCore
    let color: Color?
    let name: String
    let status: String
    let live: Bool

    var body: some View {
        SpectrumBars(core: core, color: color)
            .frame(height: 180)
            .overlay(alignment: .bottom) {
                HStack(alignment: .bottom, spacing: 12) {
                    Text(name)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(Theme.text)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Pill(text: status, live: live)
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 14)
            }
            .background(Theme.stageBackground)
            .clipShape(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).stroke(Theme.line, lineWidth: 1))
            .accessibilityElement(children: .combine)
    }
}

// MARK: - settings

/// Speed (five choices with their rates), sound and volume.
private struct SendSettings: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dynamicTypeSize) private var typeSize
    let send: SendVM
    @State private var volume: Float = 0.9
    @State private var editing = false

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            VStack(alignment: .leading, spacing: 8) {
                FieldLabel(text: model.t("speed"))
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: typeSize.isAccessibilitySize ? 2 : 3), spacing: 8) {
                    ForEach(send.speeds, id: \.self) { sp in
                        SpeedButton(option: sp, selected: sp.id == send.speed) { model.dispatch(Ev.speed(sp.id)) }
                    }
                }
            }
            VStack(alignment: .leading, spacing: 8) {
                FieldLabel(text: model.t("sound"))
                Segmented(items: [("signal", model.t("styleSignal")), ("genie", model.t("styleGenie")), ("chimes", model.t("styleChimes")), ("plain", model.t("stylePlain"))],
                          selected: send.style, fill: true) { model.dispatch(Ev.style($0)) }
                Tip(text: model.t("styleTip"))
            }
            VStack(alignment: .leading, spacing: 4) {
                FieldLabel(text: "\(model.t("volume")) · \(editing ? "\(Int((volume * 100).rounded()))%" : send.volumeText)")
                Slider(value: $volume, in: 0.05...1, step: 0.05) { editing = $0 }
                    .tint(Theme.accent)
                    .frame(minHeight: 44)
                    .accessibilityLabel(model.t("volume"))
                    .accessibilityValue(send.volumeText)
            }
        }
        .onAppear { volume = send.volume }
        .onChange(of: send.volume) { _, v in if !editing && abs(v - volume) > 0.001 { volume = v } }
        .onChange(of: volume) { _, v in if abs(v - send.volume) > 0.001 { model.dispatch(Ev.volume(v)) } }
    }
}

private struct SpeedButton: View {
    let option: SpeedVM
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            VStack(alignment: .leading, spacing: 2) {
                Text(option.label).font(.subheadline.weight(.semibold)).foregroundStyle(Theme.text).lineLimit(1).minimumScaleFactor(0.8)
                Text(option.rateText).font(.caption).monospacedDigit().foregroundStyle(Theme.muted).lineLimit(1).minimumScaleFactor(0.7)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).fill(selected ? Theme.accent.opacity(0.1) : Theme.bg2))
            .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).stroke(selected ? Theme.accent : Theme.line, lineWidth: 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The system paste control (UIPasteControl): reading the pasteboard on its tap needs no
/// permission prompt. Unlike SwiftUI's PasteButton it takes its frame, so it gets a 44 pt
/// target, and the app's colours. Its label ("Paste" / "粘贴") follows the system language.
private struct PasteControl: UIViewRepresentable {
    let onPaste: (String) -> Void

    func makeUIView(context: Context) -> Host { Host() }

    func updateUIView(_ host: Host, context: Context) { host.onPaste = onPaste }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView host: Host, context: Context) -> CGSize? {
        let w = host.control.intrinsicContentSize.width
        return CGSize(width: max(44, w.isFinite && w > 0 ? w + 8 : 76), height: 44)
    }

    final class Host: UIView {
        var onPaste: ((String) -> Void)?
        let control: UIPasteControl

        override init(frame: CGRect) {
            let config = UIPasteControl.Configuration()
            config.displayMode = .labelOnly
            config.cornerStyle = .capsule
            config.baseBackgroundColor = UIColor(Theme.panel2)
            config.baseForegroundColor = UIColor(Theme.text)
            control = UIPasteControl(configuration: config)
            super.init(frame: frame)
            pasteConfiguration = UIPasteConfiguration(acceptableTypeIdentifiers: [UTType.text.identifier])
            control.target = self
            control.translatesAutoresizingMaskIntoConstraints = false
            addSubview(control)
            NSLayoutConstraint.activate([
                control.leadingAnchor.constraint(equalTo: leadingAnchor),
                control.trailingAnchor.constraint(equalTo: trailingAnchor),
                control.topAnchor.constraint(equalTo: topAnchor),
                control.bottomAnchor.constraint(equalTo: bottomAnchor),
            ])
        }

        required init?(coder: NSCoder) { fatalError() }

        override func paste(itemProviders: [NSItemProvider]) {
            guard let p = itemProviders.first(where: { $0.canLoadObject(ofClass: NSString.self) }) else { return }
            _ = p.loadObject(ofClass: NSString.self) { [weak self] obj, _ in
                guard let s = obj as? String else { return }
                DispatchQueue.main.async { self?.onPaste?(s) }
            }
        }
    }
}
