import SwiftUI

/// The home screen: the mark and name, the hero, Send / Receive, the language and the version.
struct HomeView: View {
    @Environment(AppModel.self) private var model
    let view: ViewModel

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 10) {
                    BrandMark()
                    Text(model.t("brand")).font(.headline).foregroundStyle(Theme.text)
                    Spacer()
                    Button { model.dispatch(Ev.toggleLang) } label: {
                        Text(model.t("language"))
                            .font(.subheadline)
                            .foregroundStyle(Theme.muted)
                            .padding(.horizontal, 12).padding(.vertical, 6)
                            .overlay(Capsule().stroke(Theme.line2, lineWidth: 1))
                            .frame(minWidth: 44, minHeight: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("中文 / English")
                }
                .padding(.top, 8)

                Wave()
                    .frame(height: 132)
                    .padding(.top, 24)

                Text(model.t("heroTitle"))
                    .font(.largeTitle.bold())
                    .foregroundStyle(Theme.heroGradient)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 28)
                    .accessibilityAddTraits(.isHeader)
                Text(model.t("heroSub"))
                    .font(.body)
                    .foregroundStyle(Theme.muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 12)

                VStack(spacing: 12) {
                    ChoiceButton(symbol: "waveform", title: model.t("send"), primary: true) {
                        model.dispatch(Ev.navigate(.send))
                    }
                    ChoiceButton(symbol: "mic", title: model.t("receive"), primary: false) {
                        model.dispatch(Ev.navigate(.receive))
                    }
                }
                .padding(.top, 28)

                Text(model.t("heroNote"))
                    .font(.footnote)
                    .foregroundStyle(Theme.faint)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 16)

                Rectangle().fill(Theme.line).frame(height: 1).padding(.top, 28)
                HStack(spacing: 18) {
                    Link(model.t("privacy"), destination: legal("privacy"))
                    Link(model.t("terms"), destination: legal("terms"))
                }
                .font(.footnote)
                .foregroundStyle(Theme.muted)
                .frame(minHeight: 44)
                .padding(.top, 8)
                // the version, for reports: the core's version, commit and date
                Text("\(model.t("version")) \(view.build)")
                    .font(.caption.monospaced())
                    .foregroundStyle(Theme.faint)
                    .textSelection(.enabled)
                    .padding(.bottom, 16)
            }
            .padding(.horizontal, 20)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
    }

    private func legal(_ page: String) -> URL {
        URL(string: view.lang == "zh" ? "https://sonocode.link/zh/\(page)" : "https://sonocode.link/\(page)")!
    }
}

private struct ChoiceButton: View {
    let symbol: String
    let title: String
    let primary: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol).font(.title3.weight(.semibold))
                Text(title).font(.title3.weight(.semibold))
                Spacer(minLength: 0)
                Image(systemName: "arrow.right").font(.body.weight(.semibold)).opacity(0.7)
            }
            .padding(.horizontal, 22)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, minHeight: 64)
            .foregroundStyle(primary ? Theme.ink : Theme.text)
            .background {
                if primary {
                    RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.primary)
                } else {
                    RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.panel2)
                }
            }
            .overlay { if !primary { RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).stroke(Theme.line2, lineWidth: 1) } }
            .contentShape(RoundedRectangle(cornerRadius: Theme.radius))
        }
        .buttonStyle(Press())
    }
}

private struct Press: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .animation(.spring(duration: 0.2), value: configuration.isPressed)
    }
}

/// The hero picture: a still spectrum that breathes (the web's `.wave`).
private struct Wave: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let n = 28
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: reduceMotion)) { context in
            let t = reduceMotion ? 0.4 : context.date.timeIntervalSinceReferenceDate
            Canvas { g, size in
                let gap: CGFloat = 5
                let bw: CGFloat = 6
                let total = CGFloat(n) * bw + CGFloat(n - 1) * gap
                let x0 = (size.width - total) / 2
                let shading = GraphicsContext.Shading.linearGradient(Gradient(colors: [Theme.accent2, Theme.accent]), startPoint: CGPoint(x: 0, y: 0), endPoint: CGPoint(x: 0, y: size.height))
                for i in 0..<n {
                    let x = Double(i) / Double(n - 1)
                    let base = 0.35 + 0.65 * sin(.pi * x) * (0.75 + 0.25 * sin(Double(i) * 1.7))
                    let phase = (Double(i) * 0.137).truncatingRemainder(dividingBy: 1.6)
                    let s = 0.35 + 0.65 * (0.5 - 0.5 * cos(2 * .pi * (t + phase) / 1.6))
                    let h = CGFloat(base * s) * (size.height - 24)
                    let rect = CGRect(x: x0 + CGFloat(i) * (bw + gap), y: (size.height - h) / 2, width: bw, height: max(h, bw))
                    g.opacity = 0.9
                    g.fill(Path(roundedRect: rect, cornerRadius: bw / 2), with: shading)
                }
            }
        }
        .background(RoundedRectangle(cornerRadius: 28, style: .continuous)
            .fill(RadialGradient(colors: [Color(hex: 0x1a2346), Color(hex: 0x0e111a)], center: .center, startRadius: 0, endRadius: 220)))
        .overlay(RoundedRectangle(cornerRadius: 28, style: .continuous).stroke(Theme.line, lineWidth: 1))
        .accessibilityHidden(true)
    }
}
