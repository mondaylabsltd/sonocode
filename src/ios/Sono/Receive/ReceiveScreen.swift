import SwiftUI

/// The receiver (the website's receive page): a start panel (or the microphone's error), the
/// listening dashboard, or the received file.
struct ReceiveScreen: View {
    @Environment(AppModel.self) private var model
    let view: ViewModel

    var body: some View {
        let r = view.recv
        Group {
            if let done = view.done {
                DoneScreen(done: done)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        PageHeader(title: model.t("recvTitle"))
                        if r.phase == "listening" && r.micError == nil {
                            Listening(recv: r)
                        } else {
                            StartPanel(recv: r)
                        }
                    }
                    .padding(.horizontal, 16)
                    .padding(.top, 4)
                    .padding(.bottom, 32)
                    .frame(maxWidth: 640)
                    .frame(maxWidth: .infinity)
                }
                .scrollIndicators(.hidden)
            }
        }
        .animation(.easeOut(duration: 0.2), value: r.phase)
        .animation(.easeOut(duration: 0.2), value: view.done == nil)
    }
}

private struct StartPanel: View {
    @Environment(AppModel.self) private var model
    let recv: RecvVM

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Image(systemName: "mic.fill")
                .font(.title2)
                .foregroundStyle(Theme.accent2)
                .frame(width: 52, height: 52)
                .background(Circle().fill(Theme.accent2.opacity(0.12)))
                .accessibilityHidden(true)
                .padding(.bottom, 14)
            Text(model.t("recvStartTitle"))
                .font(.title3.weight(.semibold))
                .foregroundStyle(Theme.text)
                .accessibilityAddTraits(.isHeader)
            Text(model.t("recvStartDesc"))
                .font(.subheadline)
                .foregroundStyle(Theme.muted)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 6)
            if let err = recv.micErrorText {
                VStack(alignment: .leading, spacing: 4) {
                    Text(err)
                    if let m = recv.micMessage, !m.isEmpty { Text(m).font(.footnote).opacity(0.8) }
                }
                .font(.subheadline)
                .foregroundStyle(Theme.red)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 14)
            }
            Group {
                if recv.micError == "denied" {
                    FlowRow(spacing: 10) {
                        Button(model.t("openSettings")) { model.dispatch(Ev.openSettings) }
                            .buttonStyle(SonoButtonStyle(kind: .primary, big: true))
                        Button(model.t("tryAgain")) { model.dispatch(Ev.startListening) }
                            .buttonStyle(SonoButtonStyle(big: true))
                    }
                } else {
                    Button {
                        model.dispatch(Ev.startListening)
                    } label: {
                        Label(model.t(recv.micError == nil ? "recvStart" : "tryAgain"), systemImage: "mic")
                    }
                    .buttonStyle(SonoButtonStyle(kind: .primary, big: true))
                }
            }
            .padding(.top, 18)
        }
        .panel()
    }
}

private struct Listening: View {
    @Environment(AppModel.self) private var model
    let recv: RecvVM

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Stage(core: model.core, color: recv.heard ? Theme.accent2 : Theme.idleBar,
                  name: recv.progress.map { $0.name.isEmpty ? recv.statusText : $0.name } ?? recv.statusText,
                  status: recv.statusText, live: recv.heard)

            if let p = recv.progress {
                VStack(alignment: .leading, spacing: 8) {
                    ViewThatFits(in: .horizontal) {
                        HStack {
                            Text(p.text).foregroundStyle(Theme.text)
                            Spacer(minLength: 8)
                            Text(p.etaText).foregroundStyle(Theme.muted)
                        }
                        VStack(alignment: .leading, spacing: 2) {
                            Text(p.text).foregroundStyle(Theme.text)
                            Text(p.etaText).foregroundStyle(Theme.muted)
                        }
                    }
                    .font(.subheadline)
                    .monospacedDigit()
                    ProgressBar(fraction: p.fraction)
                }
                .accessibilityElement(children: .combine)
                .accessibilityValue("\(Int((p.fraction * 100).rounded()))%")
            } else if recv.waiting {
                Text(model.t("waiting")).font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            }
            if let refused = recv.refused {
                Text(refused).font(.subheadline).foregroundStyle(Theme.red).fixedSize(horizontal: false, vertical: true)
            }

            LazyVGrid(columns: [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], spacing: 10) {
                StatTile(label: model.t("quality"), value: recv.qualityText)
                StatTile(label: model.t("senderSpeed"), value: recv.senderText)
                StatTile(label: model.t("rateNow"), value: recv.rateText)
                StatTile(label: model.t("level"), value: recv.levelText)
            }

            if let a = recv.advice {
                let tint = a.warn ? Theme.warm : Theme.accent
                Label {
                    Text(a.text).fixedSize(horizontal: false, vertical: true)
                } icon: {
                    Image(systemName: a.warn ? "exclamationmark.triangle" : "hare").foregroundStyle(tint)
                }
                .font(.subheadline)
                .foregroundStyle(Theme.text)
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).fill(tint.opacity(0.08)))
                .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous).stroke(tint.opacity(0.3), lineWidth: 1))
            }
            if recv.checksum {
                Text(model.t("checksum")).font(.subheadline).foregroundStyle(Theme.red).fixedSize(horizontal: false, vertical: true)
            }

            FlowRow(spacing: 14) {
                Button { model.dispatch(Ev.stopListening) } label: {
                    Label(model.t("recvStop"), systemImage: "stop.fill")
                }
                .buttonStyle(SonoButtonStyle())
                if let clock = recv.clockText {
                    Text("\(model.t("clock")): \(clock)").font(.footnote).monospacedDigit().foregroundStyle(Theme.muted)
                }
            }
        }
    }
}

/// The web's `.bar`: teal → blue on the dark well.
private struct ProgressBar: View {
    let fraction: Double
    var body: some View {
        GeometryReader { g in
            Capsule()
                .fill(LinearGradient(colors: [Theme.accent2, Theme.accent], startPoint: .leading, endPoint: .trailing))
                .frame(width: max(0, min(1, fraction)) * g.size.width)
                .animation(.easeOut(duration: 0.3), value: fraction)
        }
        .frame(height: 10)
        .clipShape(Capsule())
        .well(radius: 5)
        .accessibilityHidden(true)
    }
}
