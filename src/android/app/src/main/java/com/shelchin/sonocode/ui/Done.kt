package com.shelchin.sonocode.ui

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.ParagraphStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextIndent
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.shelchin.sonocode.core.AppModel
import com.shelchin.sonocode.core.DoneVM
import com.shelchin.sonocode.core.Ev
import uniffi.sono_ffi.JsonLine
import uniffi.sono_ffi.JsonSpanKind
import uniffi.sono_ffi.ReaderContent
import uniffi.sono_ffi.TextLink

/** The core's reader shows at most this many characters (content.rs `TEXT_DISPLAY_LIMIT`). */
private const val DISPLAY_LIMIT = "1,000,000"

/** Plain text up to this length is one selectable text with tappable links; longer, line by line. */
private const val LINKED_LIMIT = 200_000

/**
 * The received file: "Received in …" and the size; a text reader (links tappable, JSON
 * highlighted), an image preview or a file card; then what to do with it.
 */
@Composable
fun DoneScreen(model: AppModel, d: DoneVM) {
    // what identifies one received file: the reader and the image are read again for a new one
    val key = "${d.name}|${d.sizeText}|${d.timeText}"
    val texty = d.kind == "message" || d.kind == "json" || d.kind == "text"
    // a typed message travels as message.txt (the core's TEXT_NAME), also when it is JSON
    val typed = d.kind == "message" || d.name == "message.txt"
    Column(Modifier.fillMaxSize().background(Sono.bg).windowInsetsPadding(WindowInsets.safeDrawing)) {
        Row(
            Modifier.fillMaxWidth().padding(start = 6.dp, end = 16.dp, top = 4.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // home leaves the result; Receive starts afresh
            HomeButton(model.t("home")) { model.dispatch(Ev.navigate("home")) }
            Box(Modifier.size(36.dp).clip(CircleShape).background(Sono.accent2.copy(alpha = 0.14f)), contentAlignment = Alignment.Center) {
                Icon(Icons.check, null, tint = Sono.accent2, modifier = Modifier.size(18.dp))
            }
            Column(Modifier.weight(1f)) {
                Label(if (typed) model.t("message") else d.name, size = 16.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.semantics { heading() })
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label(d.timeText, size = 12.5.sp, color = Sono.accent2, lines = 1)
                    Label(listOfNotNull(d.sizeText, d.lines?.let { "$it ${model.t("lines")}" }?.takeIf { d.kind != "message" }).joinToString(" · "), size = 12.5.sp, color = Sono.muted, lines = 1)
                }
            }
        }
        if (texty) Tools(model, d)
        val content: ReaderContent? = remember(key, d.pretty) { if (texty) model.core.reader(d.pretty) else null }
        Box(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .clip(RoundedCornerShape(Sono.radiusSm))
                .background(if (d.kind == "image") Color.Black else Sono.bg2)
                .border(1.dp, Sono.line, RoundedCornerShape(Sono.radiusSm)),
        ) {
            when {
                d.kind == "image" -> ZoomImage(model, key)
                texty && content != null -> ReaderText(content, d)
                else -> FileCard(d)
            }
        }
        if (content?.truncated == true) {
            Tip(model.t("truncated").replace("{n}", DISPLAY_LIMIT), Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp))
        }
        Actions(model, d, texty, typed)
    }
}

/** Formatted / raw for JSON; smaller and larger text; line wrapping (not for a message). */
@Composable
private fun Tools(model: AppModel, d: DoneVM) {
    Row(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        if (d.kind == "json") Segmented(listOf(true to model.t("vPretty"), false to model.t("vRaw")), d.pretty) { model.dispatch(Ev.jsonView(it)) }
        Spacer(Modifier.weight(1f))
        ToolBtn(description = model.t("smaller"), onClick = { model.dispatch(Ev.font(-1)) }) { Label("A", size = 12.sp, color = Sono.muted, weight = FontWeight.Bold) }
        ToolBtn(description = model.t("larger"), onClick = { model.dispatch(Ev.font(1)) }) { Label("A", size = 18.sp, color = Sono.muted, weight = FontWeight.Bold) }
        if (d.kind != "message") ToolBtn(pressed = d.wrap, description = model.t("wrap"), onClick = { model.dispatch(Ev.toggleWrap) }) {
            Icon(Icons.wrap, null, tint = if (d.wrap) Sono.text else Sono.muted, modifier = Modifier.size(18.dp))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Actions(model: AppModel, d: DoneVM, texty: Boolean, typed: Boolean) {
    FlowRow(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (d.chars != null) SonoButton(model.t(if (d.copied) "copied" else "copy"), kind = BtnKind.Primary) { model.dispatch(Ev.copy) }
        if (d.link != null) SonoButton(model.t("openLink")) { model.dispatch(Ev.openLink) }
        SonoButton(model.t("save"), kind = if (texty) BtnKind.Normal else BtnKind.Primary) { model.dispatch(Ev.save) }
        SonoButton(model.t("share")) { model.dispatch(Ev.share) }
        if (!typed) SonoButton(model.t("open")) { model.dispatch(Ev.openFile) }
        SonoButton(model.t("again"), kind = BtnKind.Ghost) { model.dispatch(Ev.receiveAnother) }
    }
}

/** The website's `.filecard`: the extension in a tile, the name and the size. */
@Composable
private fun FileCard(d: DoneVM) {
    Column(
        Modifier.fillMaxSize().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
    ) {
        val ext = d.name.substringAfterLast('.', "").take(4).uppercase().ifEmpty { "FILE" }
        Box(
            Modifier.size(64.dp).clip(RoundedCornerShape(16.dp)).background(Sono.panel2).border(1.dp, Sono.line2, RoundedCornerShape(16.dp)),
            contentAlignment = Alignment.Center,
        ) { Text(ext, color = Sono.muted, fontSize = 13.sp, fontWeight = FontWeight.Bold) }
        Text(d.name, color = Sono.text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
        Text(listOf(d.sizeText, d.mime).joinToString(" · "), color = Sono.muted, fontSize = 13.sp, textAlign = TextAlign.Center)
    }
}

private val spanColors = mapOf(
    JsonSpanKind.KEY to Color(0xFF9CC4FF),
    JsonSpanKind.STR to Color(0xFFA8E6A1),
    JsonSpanKind.NUM to Color(0xFFFFCF8A),
    JsonSpanKind.BOOL to Color(0xFFE5A3FF),
    JsonSpanKind.NULL to Color(0xFFE5A3FF),
    JsonSpanKind.PUNCT to Sono.muted,
)

private fun linked(text: String, links: List<TextLink>): AnnotatedString = buildAnnotatedString {
    append(text)
    for (l in links) {
        val (a, b) = l.start.toInt() to l.end.toInt()
        if (a in 0..<b && b <= text.length) addLink(
            LinkAnnotation.Url(text.substring(a, b), TextLinkStyles(SpanStyle(color = Sono.accent, textDecoration = TextDecoration.Underline))),
            a, b,
        )
    }
}

@Composable
private fun ReaderText(content: ReaderContent, d: DoneVM) {
    if (d.kind == "json" && d.pretty && content.lines.isNotEmpty()) {
        JsonLines(content.lines, (13 + d.font).toFloat(), d.wrap)
        return
    }
    val text = content.text ?: return
    if (d.kind == "message") {
        // a message reads like a note: proportional, larger, links tappable
        val size = (17 + d.font).toFloat()
        val annotated = remember(text, content.links) { linked(text, content.links) }
        SelectionContainer {
            Text(
                annotated, color = Sono.text, fontSize = size.sp, lineHeight = (size * 1.6f).sp,
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp, vertical = 16.dp),
            )
        }
        return
    }
    val size = (13 + d.font).toFloat()
    if (text.length <= LINKED_LIMIT) {
        val annotated = remember(text, content.links) { linked(text, content.links) }
        val hs = rememberScrollState()
        SelectionContainer {
            Text(
                annotated, style = mono(size.sp), color = Sono.text, softWrap = d.wrap, lineHeight = (size * 1.6f).sp,
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                    .then(if (d.wrap) Modifier else Modifier.horizontalScroll(hs))
                    .padding(horizontal = 14.dp, vertical = 14.dp),
            )
        }
        return
    }
    // long text: line by line, so megabytes scroll smoothly
    val lines = remember(text) { text.split('\n') }
    val hs = rememberScrollState()
    LazyColumn(
        Modifier.fillMaxSize().then(if (d.wrap) Modifier else Modifier.horizontalScroll(hs)),
        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 14.dp, bottom = 48.dp),
    ) {
        itemsIndexed(lines) { _, line ->
            Text(line, style = mono(size.sp), color = Sono.text, softWrap = d.wrap, lineHeight = (size * 1.6f).sp)
        }
    }
}

/** Formatted JSON: line numbers in a gutter, indentation by depth, wrapped lines hanging two levels in. */
@Composable
private fun JsonLines(lines: List<JsonLine>, size: Float, wrap: Boolean) {
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val ch = remember(size) { with(density) { measurer.measure("0", mono(size.sp)).size.width.toDp() } }
    val gut = ch * (lines.size.toString().length + 2)
    val hs = rememberScrollState()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val widest = remember(lines) { lines.maxOf { l -> l.depth.toInt() * 2 + l.spans.sumOf { it.text.length } } }
        val contentWidth = if (wrap) maxWidth else maxOf(maxWidth, gut + ch * widest + 48.dp)
        LazyColumn(
            Modifier.fillMaxSize().then(if (wrap) Modifier else Modifier.horizontalScroll(hs)).then(if (wrap) Modifier else Modifier.requiredWidth(contentWidth)),
            contentPadding = PaddingValues(start = 4.dp, end = 12.dp, top = 14.dp, bottom = 48.dp),
        ) {
            itemsIndexed(lines) { i, line ->
                val d = line.depth.toInt()
                Row {
                    Text(
                        "${i + 1}", style = mono(size.sp).copy(lineHeight = (size * 1.6f).sp), color = Sono.faint.copy(alpha = 0.6f), textAlign = TextAlign.End,
                        modifier = Modifier.width(gut - ch * 1.5f), maxLines = 1,
                    )
                    Spacer(Modifier.width(ch * 1.5f))
                    val text = remember(line) {
                        buildAnnotatedString {
                            withStyle(ParagraphStyle(lineHeight = (size * 1.6f).sp, textIndent = TextIndent(firstLine = (size * 0.6f * d * 2).sp, restLine = (size * 0.6f * (d + 2) * 2).sp))) {
                                for (sp in line.spans) withStyle(SpanStyle(color = spanColors[sp.kind] ?: Sono.text)) { append(sp.text) }
                            }
                        }
                    }
                    Text(text, style = mono(size.sp).copy(lineHeight = (size * 1.6f).sp), softWrap = wrap)
                }
            }
        }
    }
}

@Composable
private fun ZoomImage(model: AppModel, key: String) {
    val bitmap = remember(key) {
        model.core.receivedBytes()?.let { bytes ->
            val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
            var sample = 1
            while (maxOf(opts.outWidth, opts.outHeight) / sample > 4096) sample *= 2
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })?.asImageBitmap()
        }
    } ?: return
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    Image(
        bitmap, contentDescription = null, contentScale = ContentScale.Fit,
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(Unit) {
                detectTransformGestures { _, pan, zoom, _ ->
                    scale = (scale * zoom).coerceIn(1f, 8f)
                    offset = if (scale == 1f) Offset.Zero else offset + pan
                }
            }
            .pointerInput(Unit) { detectTapGestures(onDoubleTap = { if (scale > 1f) { scale = 1f; offset = Offset.Zero } else scale = 2.5f }) }
            .graphicsLayer { scaleX = scale; scaleY = scale; translationX = offset.x; translationY = offset.y },
    )
}
