package com.shelchin.sonocode.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.sono_ffi.SonoCore

/**
 * The website's `.stage`: the live spectrum (32 bars, 1–8 kHz, from `core.spectrum()` about 30
 * times a second), the name in the corner and a status pill. `gradient` paints the bars teal→blue
 * (what plays); otherwise they take `color` (teal when a signal is heard, grey when not).
 */
@Composable
fun Stage(core: SonoCore, name: String, pill: String, live: Boolean, gradient: Boolean, color: Color = Sono.accent2) {
    val bars = remember { FloatArray(32) }
    var tick by remember { mutableIntStateOf(0) }
    val running by rememberUpdatedState(live || !gradient)
    LaunchedEffect(core) {
        var last = 0L
        while (true) {
            val now = withFrameMillis { it }
            if (now - last < 33) continue
            last = now
            val s = if (running) core.spectrum() else emptyList()
            for (i in bars.indices) {
                val v = s.getOrNull(i)
                bars[i] = if (v != null) 0.6f * bars[i] + 0.4f * v else bars[i] * 0.92f
            }
            tick++
        }
    }
    Box(Modifier.fillMaxWidth().panel(Sono.radius)) {
        Canvas(Modifier.fillMaxWidth().height(180.dp)) {
            if (tick < 0) return@Canvas // reading the tick redraws on every poll
            drawRect(
                Brush.radialGradient(
                    0f to Color(0xFF182040), 0.6f to Sono.panel,
                    center = Offset(size.width / 2, 0f), radius = size.width * 0.75f,
                ),
            )
            val n = bars.size
            val bw = size.width / n
            val brush = if (gradient) Brush.verticalGradient(listOf(Sono.accent, Sono.accent2), startY = size.height * 0.11f, endY = size.height * 0.73f) else null
            for (i in 0 until n) {
                val v = maxOf(0.02f, bars[i])
                val bh = v * size.height * 0.62f
                val topLeft = Offset(i * bw + bw * 0.22f, size.height * 0.42f - bh / 2)
                val sz = Size(bw * 0.56f, bh)
                val r = CornerRadius(bw * 0.28f)
                if (brush != null) drawRoundRect(brush, topLeft, sz, r) else drawRoundRect(color, topLeft, sz, r)
            }
        }
        Row(
            Modifier.align(Alignment.BottomStart).fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Label(name, size = 15.sp, weight = FontWeight.SemiBold, lines = 1, modifier = Modifier.weight(1f))
            StatusPill(pill, live)
        }
    }
}
