package com.shelchin.sonocode.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.shelchin.sonocode.core.AppModel
import com.shelchin.sonocode.core.Ev
import com.shelchin.sonocode.core.SendVM
import com.shelchin.sonocode.core.ViewModel

/** Send: choose a file or type a message, then the sound with its settings. */
@Composable
fun SendScreen(model: AppModel, v: ViewModel) {
    val s = v.send
    val focus = LocalFocusManager.current
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 40.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            TopBar(model.t("sendTitle"), model.t("home")) { model.dispatch(Ev.navigate("home")) }
            when (s.phase) {
                "pick" -> Pick(model, s)
                "preparing" -> Preparing(model)
                else -> Playing(model, s)
            }
            s.error?.let {
                Tip(it, color = Sono.red, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            }
            Settings(model, s) { focus.clearFocus() }
        }
    }
}

@Composable
private fun Pick(model: AppModel, s: SendVM) {
    val focus = LocalFocusManager.current
    Segmented(listOf("file" to model.t("tabFile"), "text" to model.t("tabText")), s.tab) {
        focus.clearFocus()
        model.dispatch(Ev.sourceTab(it))
    }
    if (s.tab == "file") {
        DropArea(model.t("dropTitle"), model.t("dropDesc")) { model.dispatch(Ev.pickFile) }
        Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            SonoButton(model.t("choose"), Modifier.weight(1f).fillMaxHeight(), kind = BtnKind.Primary) { model.dispatch(Ev.pickFile) }
            SonoButton(model.t("chooseMedia"), Modifier.weight(1f).fillMaxHeight()) { model.dispatch(Ev.pickMedia) }
        }
    } else {
        var focused by remember { mutableStateOf(false) }
        val shape = RoundedCornerShape(Sono.radiusSm)
        Box(
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(Sono.bg2)
                .border(if (focused) 2.dp else 1.dp, if (focused) Sono.accent else Sono.line2, shape)
                .padding(14.dp),
        ) {
            if (model.draft.isEmpty()) Text(model.t("textPh"), color = Sono.faint, fontSize = 15.sp)
            BasicTextField(
                value = model.draft,
                onValueChange = { model.editDraft(it) },
                textStyle = TextStyle(color = Sono.text, fontSize = 15.sp, lineHeight = 22.sp),
                cursorBrush = SolidColor(Sono.accent),
                modifier = Modifier.fillMaxWidth().heightIn(min = 132.dp).onFocusChanged { focused = it.isFocused },
            )
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Tip(s.textInfo, Modifier.weight(1f))
            SonoButton(model.t("sendText"), kind = BtnKind.Primary, enabled = s.canSendText) {
                focus.clearFocus()
                model.dispatch(Ev.sendText)
            }
        }
    }
}

/** The website's `.drop`: a large dashed area that opens the picker. */
@Composable
private fun DropArea(title: String, desc: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(Sono.radius)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(Sono.bg2)
            .drawBehind {
                val w = 1.5.dp.toPx()
                drawRoundRect(
                    Sono.line2,
                    topLeft = androidx.compose.ui.geometry.Offset(w / 2, w / 2),
                    size = androidx.compose.ui.geometry.Size(size.width - w, size.height - w),
                    cornerRadius = CornerRadius(Sono.radius.toPx()),
                    style = Stroke(width = w, pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 5.dp.toPx()))),
                )
            }
            .clickable(role = Role.Button, onClick = onClick)
            .defaultMinSize(minHeight = 180.dp)
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterVertically),
    ) {
        Icon(Icons.upload, null, tint = Sono.accent, modifier = Modifier.size(30.dp))
        Text(title, color = Sono.text, fontSize = 17.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        Text(desc, color = Sono.muted, fontSize = 15.sp, textAlign = TextAlign.Center)
    }
}

@Composable
private fun Preparing(model: AppModel) {
    Column(
        Modifier.fillMaxWidth().panel().defaultMinSize(minHeight = 180.dp).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
    ) {
        CircularProgressIndicator(color = Sono.accent, trackColor = Sono.line, strokeWidth = 3.dp, modifier = Modifier.size(36.dp))
        Tip(model.t("preparing"))
    }
}

@Composable
private fun Playing(model: AppModel, s: SendVM) {
    Stage(model.core, s.label, model.t(if (s.playing) "playing" else "paused"), live = s.playing, gradient = true)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Stat(model.t("onAir"), s.payloadText, Modifier.weight(1f))
        Stat(model.t("onePass"), s.estimateText, Modifier.weight(1f))
        Stat(model.t("played"), s.playedText, Modifier.weight(1f))
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        SonoButton(model.t(if (s.playing) "pause" else "play"), kind = BtnKind.Primary) { model.dispatch(Ev.togglePlay) }
        SonoButton(model.t("close")) { model.dispatch(Ev.closeSend) }
    }
}

/** Speed, sound and volume (always shown: they apply to what plays at once), and the tips. */
@Composable
private fun Settings(model: AppModel, s: SendVM, blur: () -> Unit) {
    Field(model.t("speed")) {
        // the website's 3-column grid on a phone: Robust, Normal, Fast / Fastest, Max
        for (row in s.speeds.chunked(3)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (sp in row) {
                    val on = sp.id == s.speed
                    val shape = RoundedCornerShape(Sono.radiusSm)
                    Column(
                        Modifier
                            .weight(1f)
                            .clip(shape)
                            .background(if (on) Sono.accent.copy(alpha = 0.1f) else Sono.bg2)
                            .border(1.dp, if (on) Sono.accent else Sono.line, shape)
                            .selectable(selected = on, role = Role.RadioButton) {
                                blur()
                                if (!on) model.dispatch(Ev.speed(sp.id))
                            }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                    ) {
                        Label(sp.label, size = 15.sp, weight = FontWeight.SemiBold, lines = 1)
                        Label(sp.rateText, size = 12.sp, color = Sono.muted, lines = 1)
                    }
                }
                repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
    Field(model.t("sound")) {
        Segmented(
            listOf("signal" to model.t("styleSignal"), "genie" to model.t("styleGenie"), "chimes" to model.t("styleChimes"), "plain" to model.t("stylePlain")),
            s.style,
        ) {
            blur()
            model.dispatch(Ev.style(it))
        }
        Tip(model.t("styleTip"))
    }
    Field("${model.t("volume")} · ${s.volumeText}") {
        SonoSlider(s.volume, 0.05f..1f, 0.05f, model.t("volume"), Modifier.fillMaxWidth()) { model.dispatch(Ev.volume(it)) }
    }
    Tip(model.t("sendTip"))
}
