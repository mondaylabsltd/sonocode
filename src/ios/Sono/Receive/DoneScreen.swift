import SonoCore
import SwiftUI
import UIKit

/// The received file: how long it took and its size, the content (a text reader with links and
/// highlighted JSON, an image, or a file card) and what to do with it.
struct DoneScreen: View {
    @Environment(AppModel.self) private var model
    let done: DoneVM
    @State private var content: ReaderContent?
    @State private var loadedKey = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            PageHeader(title: model.t("recvTitle"))
            summary
            switch done.kind {
            case "image":
                ZoomImage(core: model.core, key: done.contentKey)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous))
                    .well()
                    .accessibilityLabel(done.name)
                    .accessibilityAddTraits(.isImage)
            case "file":
                FileCard(done: done)
                Spacer(minLength: 0)
            default:
                toolbar
                ReaderText(content: content, done: done, onLink: { UIApplication.shared.open($0) })
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.radiusSm, style: .continuous))
                    .well()
                if let c = content, c.truncated {
                    Text(model.t("truncated").replacingOccurrences(of: "{n}", with: "\(Self.shown(c))"))
                        .font(.footnote).foregroundStyle(Theme.faint).fixedSize(horizontal: false, vertical: true)
                }
            }
            actions
        }
        .padding(.horizontal, 16)
        .padding(.top, 4)
        .padding(.bottom, 8)
        .frame(maxWidth: 640, maxHeight: .infinity, alignment: .top)
        .frame(maxWidth: .infinity)
        .onAppear(perform: load)
        .onChange(of: done.pretty) { _, _ in load() }
        .onChange(of: done.contentKey) { _, _ in load() }
    }

    private func load() {
        guard done.isText else { return }
        let key = "\(done.contentKey)|\(done.pretty)"
        guard key != loadedKey else { return }
        loadedKey = key
        content = model.core.reader(pretty: done.pretty)
    }

    private static func shown(_ c: ReaderContent) -> Int {
        c.text?.count ?? c.lines.reduce(0) { $0 + $1.spans.reduce(0) { $0 + $1.text.count } }
    }

    private var summary: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                Pill(text: done.timeText, live: true)
                Text(done.sizeText).font(.subheadline).monospacedDigit().foregroundStyle(Theme.muted)
                if let info = info {
                    Text("· \(info)").font(.subheadline).monospacedDigit().foregroundStyle(Theme.faint).lineLimit(1)
                }
            }
            // a typed message arrives as "message.txt": no name to show (the website does the same)
            if done.kind != "message" && done.kind != "file" && done.name != "message.txt" {
                Text(done.name).font(.subheadline.weight(.semibold)).foregroundStyle(Theme.text).lineLimit(2).truncationMode(.middle)
            }
        }
        .accessibilityElement(children: .combine)
    }

    /// "1234 characters · 12 lines" for text.
    private var info: String? {
        guard let chars = done.chars else { return nil }
        var s = "\(chars) \(model.t("chars"))"
        if let lines = done.lines, lines > 1 { s += " · \(lines) \(model.t("lines"))" }
        return s
    }

    /// Formatted / Raw for JSON, text size, wrapping (not for a message, which always wraps).
    private var toolbar: some View {
        HStack(spacing: 6) {
            if done.kind == "json" {
                Segmented(items: [(true, model.t("vPretty")), (false, model.t("vRaw"))], selected: done.pretty) { model.dispatch(Ev.jsonView(pretty: $0)) }
            }
            Spacer(minLength: 0)
            Button { model.dispatch(Ev.font(-1)) } label: { Text("A").font(.system(size: 12, weight: .bold)) }
                .buttonStyle(ToolButtonStyle()).accessibilityLabel(model.t("smaller"))
                .disabled(done.font <= -4)
            Button { model.dispatch(Ev.font(1)) } label: { Text("A").font(.system(size: 18, weight: .bold)) }
                .buttonStyle(ToolButtonStyle()).accessibilityLabel(model.t("larger"))
                .disabled(done.font >= 8)
            if done.kind != "message" {
                Button { model.dispatch(Ev.toggleWrap) } label: { Image(systemName: "text.word.spacing") }
                    .buttonStyle(ToolButtonStyle(pressed: done.wrap))
                    .accessibilityLabel(model.t("wrap"))
                    .accessibilityAddTraits(done.wrap ? .isSelected : [])
            }
        }
    }

    private var actions: some View {
        FlowRow(spacing: 10) {
            if done.isText {
                Button { model.dispatch(Ev.copy) } label: {
                    Label(model.t(done.copied ? "copied" : "copy"), systemImage: done.copied ? "checkmark" : "doc.on.doc")
                }
                .buttonStyle(SonoButtonStyle(kind: .primary))
            }
            if done.link != nil {
                Button { model.dispatch(Ev.openLink) } label: { Label(model.t("openLink"), systemImage: "safari") }
                    .buttonStyle(SonoButtonStyle())
            }
            Button { model.dispatch(Ev.save) } label: { Label(model.t("save"), systemImage: "square.and.arrow.down") }
                .buttonStyle(SonoButtonStyle(kind: done.isText ? .normal : .primary))
            Button { model.dispatch(Ev.share) } label: { Label(model.t("share"), systemImage: "square.and.arrow.up") }
                .buttonStyle(SonoButtonStyle())
            if !done.isText {
                Button { model.dispatch(Ev.openFile) } label: { Label(model.t("open"), systemImage: "eye") }
                    .buttonStyle(SonoButtonStyle())
            }
            Button { model.dispatch(Ev.receiveAnother) } label: { Label(model.t("again"), systemImage: "arrow.clockwise") }
                .buttonStyle(SonoButtonStyle(kind: .ghost))
        }
        .padding(.top, 4)
    }
}

/// A file that is not shown: its extension in a tile, its name and size.
private struct FileCard: View {
    let done: DoneVM
    var body: some View {
        HStack(spacing: 14) {
            Text(ext)
                .font(.caption.weight(.bold))
                .foregroundStyle(Theme.muted)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .frame(width: 52, height: 52)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Theme.panel2))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(Theme.line2, lineWidth: 1))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(done.name).font(.headline).foregroundStyle(Theme.text).lineLimit(3).truncationMode(.middle)
                Text(done.mime).font(.footnote).foregroundStyle(Theme.faint).lineLimit(1)
            }
        }
        .panel(padding: 18)
        .accessibilityElement(children: .combine)
    }

    private var ext: String {
        let parts = done.name.split(separator: ".")
        guard parts.count > 1, let last = parts.last else { return "FILE" }
        return String(last.prefix(4)).uppercased()
    }
}

/// Received text in a UITextView: fast for megabytes, selectable, links tappable.
private struct ReaderText: UIViewRepresentable {
    let content: ReaderContent?
    let done: DoneVM
    let onLink: (URL) -> Void

    final class Coordinator: NSObject, UITextViewDelegate {
        var key = ""
        var onLink: ((URL) -> Void)?
        func textView(_ textView: UITextView, primaryActionFor textItem: UITextItem, defaultAction: UIAction) -> UIAction? {
            if case .link(let url) = textItem.content {
                return UIAction { [weak self] _ in self?.onLink?(url) }
            }
            return defaultAction
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> UITextView {
        let tv = UITextView()
        tv.isEditable = false
        tv.isSelectable = true
        tv.backgroundColor = .clear
        tv.alwaysBounceVertical = true
        tv.indicatorStyle = .white
        tv.adjustsFontForContentSizeCategory = false
        tv.delegate = context.coordinator
        tv.linkTextAttributes = [.foregroundColor: ReaderFormat.link,
                                 .underlineStyle: NSUnderlineStyle.single.rawValue,
                                 .underlineColor: ReaderFormat.link.withAlphaComponent(0.45)]
        return tv
    }

    func updateUIView(_ tv: UITextView, context: Context) {
        context.coordinator.onLink = onLink
        guard let content else { return }
        let plain = done.kind == "message"
        let wrap = done.wrap || plain
        let size = UITraitCollection.current.preferredContentSizeCategory
        let key = "\(done.contentKey)|\(done.pretty)|\(done.font)|\(wrap)|\(size.rawValue)|\(content.lines.count)|\(content.text?.count ?? 0)"
        guard key != context.coordinator.key else { return }
        context.coordinator.key = key
        let (text, width) = ReaderFormat.attributed(content, plain: plain, json: done.kind == "json" && done.pretty, fontStep: done.font, wrap: wrap)
        tv.textContainer.widthTracksTextView = wrap
        tv.textContainer.lineBreakMode = wrap ? .byWordWrapping : .byClipping
        if !wrap { tv.textContainer.size = CGSize(width: width, height: .greatestFiniteMagnitude) }
        tv.textContainerInset = plain ? UIEdgeInsets(top: 18, left: 12, bottom: 32, right: 12) : UIEdgeInsets(top: 14, left: 10, bottom: 32, right: 10)
        tv.attributedText = text
        tv.setContentOffset(.zero, animated: false)
    }
}

enum ReaderFormat {
    private static func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> UIColor {
        UIColor(red: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: a)
    }
    // the website's `.j-*` colours
    static let colors: [JsonSpanKind: UIColor] = [
        .key: rgb(0x9cc4ff), .str: rgb(0xa8e6a1), .num: rgb(0xffcf8a),
        .bool: rgb(0xe5a3ff), .null: rgb(0xe5a3ff), .punct: rgb(0x8c94a6),
    ]
    static let text = rgb(0xeaedf3)
    static let faint = rgb(0x5c6476, 0.7)
    static let link = rgb(0x7c9cff)

    /// A size of the reader's scale (13 or 15 pt plus the view's steps), following Dynamic Type.
    private static func scaled(_ base: CGFloat, _ step: Int) -> CGFloat {
        UIFontMetrics(forTextStyle: .body).scaledValue(for: base + CGFloat(step))
    }

    /// The attributed text and, for unwrapped text, the width it needs.
    static func attributed(_ c: ReaderContent, plain: Bool, json: Bool, fontStep: Int, wrap: Bool) -> (NSAttributedString, CGFloat) {
        if json && !c.lines.isEmpty {
            return jsonText(c.lines, size: scaled(13, fontStep))
        }
        let s = c.text ?? ""
        if plain {
            let size = scaled(16, fontStep)
            let para = NSMutableParagraphStyle()
            para.lineSpacing = size * 0.45
            let out = NSMutableAttributedString(string: s, attributes: [.font: UIFont.systemFont(ofSize: size), .foregroundColor: text, .paragraphStyle: para])
            let ns = s as NSString
            for l in c.links {
                let r = NSRange(location: Int(l.start), length: Int(l.end - l.start))
                if r.location + r.length <= ns.length, let url = URL(string: ns.substring(with: r)) {
                    out.addAttribute(.link, value: url, range: r)
                }
            }
            return (out, 0)
        }
        let size = scaled(13, fontStep)
        let font = UIFont.monospacedSystemFont(ofSize: size, weight: .regular)
        let para = NSMutableParagraphStyle()
        para.lineSpacing = size * 0.6
        let longest = s.split(separator: "\n", omittingEmptySubsequences: false).reduce(0) { max($0, $1.count) }
        let ch = ("0" as NSString).size(withAttributes: [.font: font]).width
        return (NSAttributedString(string: s, attributes: [.font: font, .foregroundColor: text, .paragraphStyle: para]), CGFloat(longest) * ch + 48)
    }

    /// Formatted JSON: line numbers in a gutter, indentation by depth, wrapped lines hanging
    /// two levels further in (the web reader's layout).
    private static func jsonText(_ lines: [JsonLine], size: CGFloat) -> (NSAttributedString, CGFloat) {
        let font = UIFont.monospacedSystemFont(ofSize: size, weight: .regular)
        let ch = ("0" as NSString).size(withAttributes: [.font: font]).width
        let gut = CGFloat(String(lines.count).count + 2) * ch
        let out = NSMutableAttributedString()
        var widest: CGFloat = 0
        var paras: [Int: NSParagraphStyle] = [:]
        for (i, line) in lines.enumerated() {
            let d = Int(line.depth)
            let style: NSParagraphStyle
            if let s = paras[d] {
                style = s
            } else {
                let p = NSMutableParagraphStyle()
                p.lineSpacing = size * 0.6
                p.tabStops = [NSTextTab(textAlignment: .right, location: gut - 1.5 * ch), NSTextTab(textAlignment: .left, location: gut + CGFloat(d) * 2 * ch)]
                p.headIndent = gut + CGFloat(d + 2) * 2 * ch
                style = p
                paras[d] = p
            }
            let start = out.length
            out.append(NSAttributedString(string: "\t\(i + 1)\t", attributes: [.font: font, .foregroundColor: faint]))
            var chars = 0
            for sp in line.spans {
                out.append(NSAttributedString(string: sp.text, attributes: [.font: font, .foregroundColor: colors[sp.kind] ?? text]))
                chars += sp.text.count
            }
            if i < lines.count - 1 { out.append(NSAttributedString(string: "\n")) }
            out.addAttribute(.paragraphStyle, value: style, range: NSRange(location: start, length: out.length - start))
            widest = max(widest, gut + CGFloat(d * 2 + chars) * ch)
        }
        return (out, widest + 48)
    }
}

/// A received image, pinch to zoom.
private struct ZoomImage: UIViewRepresentable {
    let core: SonoCore
    let key: String

    final class Box: UIScrollView, UIScrollViewDelegate {
        let imageView = UIImageView()
        var key = ""
        override init(frame: CGRect) {
            super.init(frame: frame)
            delegate = self
            minimumZoomScale = 1
            maximumZoomScale = 8
            showsVerticalScrollIndicator = false
            showsHorizontalScrollIndicator = false
            imageView.contentMode = .scaleAspectFit
            addSubview(imageView)
            let dbl = UITapGestureRecognizer(target: self, action: #selector(double))
            dbl.numberOfTapsRequired = 2
            addGestureRecognizer(dbl)
        }
        required init?(coder: NSCoder) { fatalError() }
        override func layoutSubviews() {
            super.layoutSubviews()
            if zoomScale == 1 { imageView.frame = bounds }
        }
        func viewForZooming(in scrollView: UIScrollView) -> UIView? { imageView }
        @objc func double() { setZoomScale(zoomScale > 1 ? 1 : 2.5, animated: true) }
    }

    func makeUIView(context: Context) -> Box { Box() }

    func updateUIView(_ v: Box, context: Context) {
        guard v.key != key else { return }
        v.key = key
        if let data = core.receivedBytes() { v.imageView.image = UIImage(data: data) }
    }
}
