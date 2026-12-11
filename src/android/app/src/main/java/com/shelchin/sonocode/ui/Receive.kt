package com.shelchin.sonocode.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.shelchin.sonocode.core.AppModel
import com.shelchin.sonocode.core.Ev
import com.shelchin.sonocode.core.RecvVM
import com.shelchin.sonocode.core.ViewModel

/** Receive: start the microphone, then the listening dashboard (the result is [DoneScreen]). */
@Composable
fun ReceiveScreen(model: AppModel, v: ViewModel) {
    val r = v.recv
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 40.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            TopBar(model.t("recvTitle"), model.t("home")) { model.dispatch(Ev.navigate("home")) }
            if (r.phase == "listening" && r.micError == null) Listening(model, r) else Start(model, r)
        }
    }
}

@Composable
private fun Start(model: AppModel, r: RecvVM) {
    Column(Modifier.fillMaxWidth().panel().padding(22.dp)) {
        Box(Modifier.size(46.dp).clip(RoundedCornerShape(12.dp)).background(Sono.accent2.copy(alpha = 0.12f)), contentAlignment = Alignment.Center) {
            Icon(Icons.mic, null, tint = Sono.accent2, modifier = Modifier.size(24.dp))
        }
        Text(model.t("recvStartTitle"), color = Sono.text, fontSize = 19.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 14.dp, bottom = 6.dp))
        Tip(model.t("recvStartDesc"), Modifier.padding(bottom = 16.dp))
        if (r.micError != null) {
            val text = listOfNotNull(r.micErrorText, r.micMessage?.takeIf { it.isNotBlank() }).joinToString(" ")
            Tip(text, color = Sono.red, modifier = Modifier.padding(bottom = 16.dp).semantics { liveRegion = LiveRegionMode.Polite })
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                SonoButton(model.t("tryAgain"), kind = BtnKind.Primary) { model.dispatch(Ev.startListening) }
                if (r.micError == "denied") SonoButton(model.t("openSettings")) { model.dispatch(Ev.openSettings) }
            }
        } else {
            SonoButton(model.t("recvStart"), kind = BtnKind.Primary, big = true) { model.dispatch(Ev.startListening) }
        }
    }
}

@Composable
private fun Listening(model: AppModel, r: RecvVM) {
    val p = r.progress
    Stage(model.core, p?.name?.takeIf { it.isNotEmpty() } ?: r.statusText, r.statusText, live = r.heard, gradient = false, color = if (r.heard) Sono.accent2 else Sono.quiet)
    if (p != null) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(p.text, color = Sono.text, fontSize = 15.sp, modifier = Modifier.weight(1f))
                Tip(p.etaText)
            }
            ProgressBar(p.fraction.toFloat())
        }
    } else if (r.waiting) {
        Tip(model.t("waiting"))
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Stat(model.t("quality"), r.qualityText, Modifier.weight(1f))
        Stat(model.t("senderSpeed"), r.senderText, Modifier.weight(1f))
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Stat(model.t("rateNow"), r.rateText, Modifier.weight(1f))
        Stat(model.t("level"), r.levelText, Modifier.weight(1f))
    }
    r.advice?.let { a ->
        val tint = if (a.warn) Sono.warm else Sono.accent
        val shape = RoundedCornerShape(Sono.radiusSm)
        Text(
            a.text, color = Sono.text, fontSize = 14.sp, lineHeight = 20.sp,
            modifier = Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(tint.copy(alpha = 0.08f))
                .border(1.dp, tint.copy(alpha = if (a.warn) 0.3f else 0.25f), shape)
                .padding(horizontal = 14.dp, vertical = 12.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
    if (r.checksum) Tip(model.t("checksum"), color = Sono.red)
    r.refused?.let { Tip(it, color = Sono.red) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        SonoButton(model.t("recvStop")) { model.dispatch(Ev.stopListening) }
        r.clockText?.let { Tip("${model.t("clock")}: $it") }
    }
}

/** The website's `.bar`: teal→blue fill in a rounded track. */
@Composable
private fun ProgressBar(fraction: Float) {
    val f by animateFloatAsState(fraction.coerceIn(0f, 1f), tween(300), label = "progress")
    Box(Modifier.fillMaxWidth().height(10.dp).clip(CircleShape).background(Sono.bg2).border(1.dp, Sono.line, CircleShape)) {
        if (f > 0f) Box(Modifier.fillMaxWidth(f).fillMaxHeight().clip(CircleShape).background(Brush.horizontalGradient(listOf(Sono.accent2, Sono.accent))))
    }
}
