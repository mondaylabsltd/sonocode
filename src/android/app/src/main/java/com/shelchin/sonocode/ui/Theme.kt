package com.shelchin.sonocode.ui

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

/** Design tokens of the website (src/website/src/app.css), one to one. */
object Sono {
    val bg = Color(0xFF08090D)
    val bg2 = Color(0xFF0D1017)
    val panel = Color(0xFF11141C)
    val panel2 = Color(0xFF161A24)
    val panelHover = Color(0xFF1D2230)
    val line = Color(0x14FFFFFF)
    val line2 = Color(0x24FFFFFF)
    val text = Color(0xFFEAEDF3)
    val muted = Color(0xFF8C94A6)
    val faint = Color(0xFF5C6476)
    val accent = Color(0xFF7C9CFF)
    val accent2 = Color(0xFF5EE6C3)
    val violet = Color(0xFF9B7CFF)
    val warm = Color(0xFFFFB86B)
    val red = Color(0xFFFF6B7D)
    val ink = Color(0xFF0B0D14)
    val quiet = Color(0xFF3A4258)
    val radius = 18.dp
    val radiusSm = 11.dp
    val primary = Brush.linearGradient(listOf(accent, violet))
    val bars = Brush.verticalGradient(listOf(accent, accent2))
    val hero = Brush.linearGradient(0f to accent2, 0.6f to accent, 1f to Color(0xFFB28CFF))
    val markBg = Brush.linearGradient(listOf(Color(0xFF1A2140), Color(0xFF10131C)))
    val mono = FontFamily.Monospace
}

fun mono(size: TextUnit, weight: FontWeight = FontWeight.Normal) = TextStyle(fontFamily = Sono.mono, fontSize = size, fontWeight = weight)

/** The mark: three rounded sound bars (teal, blue, teal; 8/15/11 of 30) in a rounded square. */
@Composable
fun BrandMark(size: Dp = 30.dp) {
    val k = size / 30
    Row(
        Modifier
            .size(size)
            .clip(RoundedCornerShape(k * 9))
            .background(Sono.markBg)
            .border(1.dp, Sono.line2, RoundedCornerShape(k * 9)),
        horizontalArrangement = Arrangement.spacedBy(k * 3, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for ((h, c) in listOf(8 to Sono.accent2, 15 to Sono.accent, 11 to Sono.accent2)) {
            Box(Modifier.width(k * 3.5f).height(k * h).clip(RoundedCornerShape(k * 2)).background(c))
        }
    }
}

enum class BtnKind { Primary, Normal, Ghost }

/** The website's `.btn`: a pill; primary is the blue→violet gradient with dark text. */
@Composable
fun SonoButton(
    label: String,
    modifier: Modifier = Modifier,
    kind: BtnKind = BtnKind.Normal,
    big: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val src = remember { MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) 0.98f else 1f, label = "press")
    val shape = CircleShape
    val base = modifier
        .scale(scale)
        .alpha(if (enabled) 1f else 0.45f)
        .clip(shape)
    val filled = when (kind) {
        BtnKind.Primary -> base.background(Sono.primary).then(if (pressed) Modifier.background(Color.White.copy(alpha = 0.08f)) else Modifier)
        BtnKind.Normal -> base.background(if (pressed) Sono.panelHover else Sono.panel2).border(1.dp, Sono.line2, shape)
        BtnKind.Ghost -> base.background(if (pressed) Sono.panel else Color.Transparent).border(1.dp, Sono.line2, shape)
    }
    Box(
        filled
            .clickable(interactionSource = src, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .defaultMinSize(minHeight = if (big) 54.dp else 44.dp)
            .padding(horizontal = if (big) 30.dp else 20.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (kind == BtnKind.Primary) Sono.ink else Sono.text,
            fontSize = if (big) 17.sp else 15.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
            maxLines = 2,
        )
    }
}

/** The website's `.seg`: a pill of choices, the chosen one raised. */
@Composable
fun <T> Segmented(items: List<Pair<T, String>>, selected: T, modifier: Modifier = Modifier, pick: (T) -> Unit) {
    Row(
        modifier
            .clip(CircleShape)
            .background(Sono.bg2)
            .border(1.dp, Sono.line, CircleShape)
            .selectableGroup()
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for ((value, label) in items) {
            val on = value == selected
            Box(
                Modifier
                    .clip(CircleShape)
                    .background(if (on) Sono.panel2 else Color.Transparent)
                    .then(if (on) Modifier.border(1.dp, Sono.line2, CircleShape) else Modifier)
                    .selectable(selected = on, role = Role.RadioButton) { if (!on) pick(value) }
                    .defaultMinSize(minHeight = 36.dp)
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(label, color = if (on) Sono.text else Sono.muted, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** The website's `.panel`. */
fun Modifier.panel(radius: Dp = Sono.radius, color: Color = Sono.panel): Modifier {
    val shape = RoundedCornerShape(radius)
    return this.clip(shape).background(color).border(1.dp, Sono.line, shape)
}

/** A titled group of controls (the website's `.field`). */
@Composable
fun Field(label: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, color = Sono.muted, fontSize = 13.sp)
        content()
    }
}

/** A small muted line (the website's `.tip`). */
@Composable
fun Tip(text: String, modifier: Modifier = Modifier, color: Color = Sono.muted) {
    Text(text, color = color, fontSize = 13.5.sp, lineHeight = 20.sp, modifier = modifier)
}

/** One number with its name (the website's `.stat`). */
@Composable
fun Stat(label: String, value: String, modifier: Modifier = Modifier) {
    // a long label ("Messages heard" in a third of a phone) wraps; in a row of equal-height
    // stats (height(IntrinsicSize.Min) + fillMaxHeight) the values stay on one baseline
    Column(
        modifier
            .panel(Sono.radiusSm, Sono.bg2)
            .semantics(mergeDescendants = true) {}
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, color = Sono.muted, fontSize = 12.sp, lineHeight = 15.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(value, color = Sono.text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** "Playing" / "Paused", "Signal found" / "Listening…": live ones blink a teal dot. */
@Composable
fun StatusPill(text: String, live: Boolean) {
    Row(
        Modifier.clip(CircleShape).background(Color.White.copy(alpha = 0.07f)).padding(horizontal = 10.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (live) {
            val blink by rememberInfiniteTransition(label = "blink").animateFloat(
                1f, 0.25f, infiniteRepeatable(tween(700), RepeatMode.Reverse), label = "dot",
            )
            Box(Modifier.size(7.dp).alpha(blink).clip(CircleShape).background(Sono.accent2))
        }
        Text(text, color = if (live) Sono.accent2 else Sono.muted, fontSize = 12.5.sp, maxLines = 1)
    }
}

/** The website's range input with the accent colour. */
@Composable
fun SonoSlider(value: Float, range: ClosedFloatingPointRange<Float>, step: Float, description: String, modifier: Modifier = Modifier, onChange: (Float) -> Unit) {
    val current by rememberUpdatedState(value)
    val change by rememberUpdatedState(onChange)
    fun snap(raw: Float) = ((raw / step).roundToInt() * step).coerceIn(range.start, range.endInclusive)
    fun pick(x: Float, width: Float, r: Float) {
        val f = ((x - r) / (width - 2 * r)).coerceIn(0f, 1f)
        val v = snap(range.start + f * (range.endInclusive - range.start))
        if (v != current) change(v)
    }
    val steps = (((range.endInclusive - range.start) / step).roundToInt() - 1).coerceAtLeast(0)
    Canvas(
        modifier
            .height(36.dp)
            .semantics {
                contentDescription = description
                progressBarRangeInfo = ProgressBarRangeInfo(value, range, steps)
                stateDescription = "${(value * 100).roundToInt()}%"
                setProgress { target ->
                    val v = snap(target)
                    if (v != current) change(v)
                    true
                }
            }
            .pointerInput(range) { detectTapGestures { pick(it.x, size.width.toFloat(), 10.dp.toPx()) } }
            .pointerInput(range) { detectHorizontalDragGestures { ch, _ -> pick(ch.position.x, size.width.toFloat(), 10.dp.toPx()) } },
    ) {
        val f = ((value - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)
        val r = 10.dp.toPx()
        val y = size.height / 2
        val x = r + f * (size.width - 2 * r)
        val track = 4.dp.toPx()
        drawLine(Sono.line2, Offset(r, y), Offset(size.width - r, y), strokeWidth = track, cap = StrokeCap.Round)
        drawLine(Sono.accent, Offset(r, y), Offset(x, y), strokeWidth = track, cap = StrokeCap.Round)
        drawCircle(Color.Black.copy(alpha = 0.3f), r + 1.dp.toPx(), Offset(x, y + 1.dp.toPx()))
        drawCircle(Sono.accent, r, Offset(x, y))
        drawCircle(Color.White, r * 0.45f, Offset(x, y))
    }
}

/** The reader's small tool buttons. */
@Composable
fun ToolBtn(pressed: Boolean = false, description: String, onClick: () -> Unit, content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(9.dp)
    Box(
        Modifier
            .defaultMinSize(minWidth = 36.dp, minHeight = 34.dp)
            .clip(shape)
            .background(if (pressed) Color.White.copy(alpha = 0.12f) else Color.White.copy(alpha = 0.04f))
            .border(1.dp, if (pressed) Sono.line2 else Sono.line, shape)
            .clickable(onClickLabel = description, onClick = onClick)
            .semantics { contentDescription = description }
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) { content() }
}

/** "‹ mark" — back to the home screen. */
@Composable
fun HomeButton(description: String, onClick: () -> Unit) {
    Row(
        Modifier
            .clip(RoundedCornerShape(10.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
            .padding(4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(Icons.chevronLeft, contentDescription = null, tint = Sono.text, modifier = Modifier.size(22.dp))
        BrandMark(26.dp)
    }
}

/** The bar on Send and Receive: back home, and the page's title. */
@Composable
fun TopBar(title: String, homeLabel: String, onHome: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        HomeButton(homeLabel, onHome)
        Text(title, color = Sono.text, fontSize = 24.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
fun Label(text: String, size: TextUnit = 13.sp, color: Color = Sono.text, weight: FontWeight = FontWeight.Normal, lines: Int = Int.MAX_VALUE, modifier: Modifier = Modifier) {
    Text(text, color = color, fontSize = size, fontWeight = weight, maxLines = lines, overflow = TextOverflow.Ellipsis, modifier = modifier)
}
