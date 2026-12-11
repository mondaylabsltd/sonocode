import SonoCore
import SwiftUI

/// Design tokens of the website (`src/website/src/app.css`), one to one.
enum Theme {
    static let bg = Color(hex: 0x08090d)
    static let bg2 = Color(hex: 0x0d1017)
    static let panel = Color(hex: 0x11141c)
    static let panel2 = Color(hex: 0x161a24)
    static let line = Color.white.opacity(0.08)
    static let line2 = Color.white.opacity(0.14)
    static let text = Color(hex: 0xeaedf3)
    static let muted = Color(hex: 0x8c94a6)
    static let faint = Color(hex: 0x5c6476)
    static let accent = Color(hex: 0x7c9cff)
    static let accent2 = Color(hex: 0x5ee6c3)
    static let violet = Color(hex: 0x9b7cff)
    static let warm = Color(hex: 0xffb86b)
    static let red = Color(hex: 0xff6b7d)
    /// Text on the primary gradient.
    static let ink = Color(hex: 0x0b0d14)
    /// Bars of a microphone that hears no sender.
    static let idleBar = Color(hex: 0x3a4258)

    static let radius: CGFloat = 18
    static let radiusSm: CGFloat = 11

    static let primary = LinearGradient(colors: [accent, violet], startPoint: .topLeading, endPoint: .bottomTrailing)
    static let barGradient = LinearGradient(colors: [accent2, accent], startPoint: .bottom, endPoint: .top)
    static let heroGradient = LinearGradient(stops: [.init(color: accent2, location: 0), .init(color: accent, location: 0.6), .init(color: Color(hex: 0xb28cff), location: 1)],
                                             startPoint: .leading, endPoint: .trailing)
    static let stageBackground = RadialGradient(colors: [Color(hex: 0x182040), panel], center: .top, startRadius: 0, endRadius: 320)
}

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255, blue: Double(hex & 0xff) / 255, opacity: opacity)
    }
}

/// The brand mark: three rounded sound bars (teal, blue, teal) in a rounded square.
struct BrandMark: View {
    var size: CGFloat = 30
    var body: some View {
        let k = size / 30
        HStack(spacing: 3 * k) {
            bar(8 * k, Theme.accent2)
            bar(15 * k, Theme.accent)
            bar(11 * k, Theme.accent2)
        }
        .frame(width: size, height: size)
        .background(RoundedRectangle(cornerRadius: 9 * k, style: .continuous)
            .fill(LinearGradient(colors: [Color(hex: 0x1a2140), Color(hex: 0x10131c)], startPoint: .topLeading, endPoint: .bottomTrailing)))
        .overlay(RoundedRectangle(cornerRadius: 9 * k, style: .continuous).stroke(Theme.line2, lineWidth: 1))
        .accessibilityHidden(true)
    }

    private func bar(_ h: CGFloat, _ c: Color) -> some View {
        Capsule().fill(c).frame(width: 3.5 * size / 30, height: h)
    }
}

// MARK: - buttons

/// The web's `.btn`: a capsule; `primary` is the blue-violet gradient with dark text.
struct SonoButtonStyle: ButtonStyle {
    enum Kind { case primary, normal, ghost }
    var kind: Kind = .normal
    var big = false
    var fill = false
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(big ? .body.weight(.semibold) : .subheadline.weight(.semibold))
            .multilineTextAlignment(.center)
            .padding(.horizontal, big ? 28 : 20)
            .padding(.vertical, 8)
            .frame(maxWidth: fill ? .infinity : nil, minHeight: big ? 54 : 44)
            .foregroundStyle(kind == .primary ? Theme.ink : Theme.text)
            .background {
                switch kind {
                case .primary: Capsule().fill(Theme.primary).brightness(configuration.isPressed ? 0.08 : 0)
                case .normal: Capsule().fill(configuration.isPressed ? Color(hex: 0x1d2230) : Theme.panel2)
                case .ghost: Capsule().fill(configuration.isPressed ? Theme.panel2 : Color.clear)
                }
            }
            .overlay { if kind != .primary { Capsule().stroke(Theme.line2, lineWidth: 1) } }
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .opacity(enabled ? 1 : 0.45)
            .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
    }
}

/// Small square tool buttons in the reader.
struct ToolButtonStyle: ButtonStyle {
    var pressed = false
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(pressed ? Theme.text : Theme.muted)
            .frame(minWidth: 44, minHeight: 36)
            .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(pressed ? Theme.panel2 : Color.white.opacity(configuration.isPressed ? 0.1 : 0.03)))
            .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).stroke(pressed ? Theme.line2 : Theme.line, lineWidth: 1))
            .contentShape(Rectangle())
    }
}

// MARK: - segmented control

/// The web's `.seg`: pill buttons in a rounded track.
struct Segmented<T: Hashable>: View {
    let items: [(T, String)]
    let selected: T
    var fill = false
    let pick: (T) -> Void

    var body: some View {
        HStack(spacing: 4) {
            ForEach(items, id: \.0) { item in
                let on = item.0 == selected
                Button {
                    if !on { pick(item.0) }
                } label: {
                    Text(item.1)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(on ? Theme.text : Theme.muted)
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                        .padding(.horizontal, 16)
                        .frame(maxWidth: fill ? .infinity : nil, minHeight: 36)
                        .background(Capsule().fill(on ? Theme.panel2 : Color.clear))
                        .overlay(Capsule().stroke(on ? Theme.line2 : Color.clear, lineWidth: 1))
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(4)
        .background(Capsule().fill(Theme.bg2))
        .overlay(Capsule().stroke(Theme.line, lineWidth: 1))
    }
}

// MARK: - panels, pills, stats

extension View {
    /// The web's `.panel`.
    func panel(padding: CGFloat = 22) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).fill(Theme.panel))
            .overlay(RoundedRectangle(cornerRadius: Theme.radius, style: .continuous).stroke(Theme.line, lineWidth: 1))
    }

    /// A small box on the darker background (`.stat`, `.reader`, `.bar`).
    func well(radius: CGFloat = Theme.radiusSm) -> some View {
        self.background(RoundedRectangle(cornerRadius: radius, style: .continuous).fill(Theme.bg2))
            .overlay(RoundedRectangle(cornerRadius: radius, style: .continuous).stroke(Theme.line, lineWidth: 1))
    }
}

/// "Playing", "Signal found": live ones are teal with a blinking dot.
struct Pill: View {
    let text: String
    var live = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var dim = false

    var body: some View {
        HStack(spacing: 6) {
            if live {
                Circle().fill(Theme.accent2).frame(width: 7, height: 7)
                    .opacity(dim ? 0.25 : 1)
                    .onAppear {
                        guard !reduceMotion else { return }
                        withAnimation(.easeInOut(duration: 0.7).repeatForever(autoreverses: true)) { dim = true }
                    }
            }
            Text(text).lineLimit(1)
        }
        .font(.footnote)
        .foregroundStyle(live ? Theme.accent2 : Theme.muted)
        .padding(.horizontal, 10)
        .padding(.vertical, 3)
        .background(Capsule().fill(Color.white.opacity(0.07)))
        .fixedSize()
    }
}

/// One number with its label (the web's `.stat`).
struct StatTile: View {
    let label: String
    let value: String
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label).font(.caption).foregroundStyle(Theme.muted).lineLimit(2).fixedSize(horizontal: false, vertical: true)
            Text(value).font(.headline).monospacedDigit().foregroundStyle(Theme.text).lineLimit(1).minimumScaleFactor(0.6)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .well()
        .accessibilityElement(children: .combine)
    }
}

/// Muted caption above a control (the web's `.field > span`).
struct FieldLabel: View {
    let text: String
    var body: some View {
        Text(text).font(.footnote).foregroundStyle(Theme.muted).accessibilityAddTraits(.isHeader)
    }
}

/// Send and Receive: back to home (chevron and mark) and the page title.
struct PageHeader: View {
    @Environment(AppModel.self) private var model
    let title: String

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Button { model.dispatch(Ev.navigate(.home)) } label: {
                HStack(spacing: 8) {
                    Image(systemName: "chevron.left").font(.body.weight(.semibold))
                    BrandMark(size: 26)
                    Text(model.t("brand")).font(.subheadline.weight(.semibold))
                }
                .foregroundStyle(Theme.text)
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(model.t("home"))
            .accessibilityAddTraits(.isButton)
            Text(title)
                .font(.title2.bold())
                .foregroundStyle(Theme.text)
                .accessibilityAddTraits(.isHeader)
        }
    }
}

// MARK: - spectrum

/// The live bars: `core.spectrum()` polled about 30 times a second (32 bars, 1–8 kHz), lightly
/// smoothed, drawn as rounded bars centred a little above the middle (the stage's caption sits
/// below them).
struct SpectrumBars: View {
    let core: SonoCore
    /// Teal → blue (sending, a heard signal) or a flat colour.
    var color: Color? = nil

    @State private var smooth = SmoothBars()

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30)) { context in
            Canvas { g, size in
                let bars = smooth.next(core.spectrum(), at: context.date)
                let n = max(bars.count, 1)
                let bw = size.width / CGFloat(n)
                let shading: GraphicsContext.Shading = color.map { .color($0) }
                    ?? .linearGradient(Gradient(colors: [Theme.accent2, Theme.accent]), startPoint: CGPoint(x: 0, y: size.height), endPoint: .zero)
                for (i, v) in bars.enumerated() {
                    let h = max(0.02, CGFloat(v)) * size.height * 0.62
                    let rect = CGRect(x: CGFloat(i) * bw + bw * 0.22, y: size.height * 0.42 - h / 2, width: bw * 0.56, height: h)
                    g.fill(Path(roundedRect: rect, cornerRadius: bw * 0.28), with: shading)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// Bars eased toward the core's values (the web's 0.6 / 0.4 smoothing), kept across frames.
final class SmoothBars {
    private var values: [Float] = []
    private var last = Date.distantPast

    func next(_ bars: [Float], at date: Date) -> [Float] {
        // TimelineView may redraw more often than it ticks (layout): ease once per tick
        guard date != last else { return values }
        last = date
        if values.count != bars.count { values = bars.map { _ in 0 } }
        for i in bars.indices {
            values[i] = 0.6 * values[i] + 0.4 * min(max(bars[i], 0), 1)
        }
        return values
    }
}

/// Lays children out in rows that wrap (the web's flex-wrap rows of buttons).
struct FlowRow: Layout {
    var spacing: CGFloat = 10
    var alignCenter = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        let rows = arrange(width: width, subviews: subviews)
        let h = rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(0, rows.count - 1))
        let w = rows.map(\.width).max() ?? 0
        return CGSize(width: proposal.width ?? w, height: h)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(width: bounds.width, subviews: subviews) {
            var x = alignCenter ? bounds.minX + (bounds.width - row.width) / 2 : bounds.minX
            for i in row.items {
                let s = size(subviews[i], bounds.width)
                subviews[i].place(at: CGPoint(x: x, y: y + (row.height - s.height) / 2), proposal: ProposedViewSize(s))
                x += s.width + spacing
            }
            y += row.height + spacing
        }
    }

    private struct Row { var items: [Int] = []; var width: CGFloat = 0; var height: CGFloat = 0 }

    /// Its natural size, but never wider than the row (long labels wrap at large text sizes).
    private func size(_ v: LayoutSubview, _ width: CGFloat) -> CGSize {
        let s = v.sizeThatFits(.unspecified)
        guard s.width > width, width.isFinite else { return s }
        return v.sizeThatFits(ProposedViewSize(width: width, height: nil))
    }

    private func arrange(width: CGFloat, subviews: Subviews) -> [Row] {
        var rows: [Row] = []
        var cur = Row()
        for (i, v) in subviews.enumerated() {
            let s = size(v, width)
            let add = cur.items.isEmpty ? s.width : cur.width + spacing + s.width
            if add > width && !cur.items.isEmpty {
                rows.append(cur)
                cur = Row()
            }
            cur.width = cur.items.isEmpty ? s.width : cur.width + spacing + s.width
            cur.height = max(cur.height, s.height)
            cur.items.append(i)
        }
        if !cur.items.isEmpty { rows.append(cur) }
        return rows
    }
}
