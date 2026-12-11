package com.shelchin.sonocode.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.shelchin.sonocode.core.AppModel
import com.shelchin.sonocode.core.Ev
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

@Composable
fun Root(model: AppModel) {
    MaterialTheme(colorScheme = darkColorScheme(background = Sono.bg, surface = Sono.bg, primary = Sono.accent)) {
        Box(Modifier.fillMaxSize().background(Sono.bg)) {
            val v = model.view ?: return@Box
            val key = if (v.screen == "receive" && v.done != null) "done" else v.screen
            Crossfade(targetState = key, animationSpec = tween(180), label = "screen") { screen ->
                val cur = model.view ?: return@Crossfade
                when (screen) {
                    "send" -> SendScreen(model, cur)
                    "receive" -> ReceiveScreen(model, cur)
                    "done" -> cur.done?.let { DoneScreen(model, it) }
                    else -> HomeScreen(model)
                }
            }
            // back from a playing sound stops it and returns to the choice; from anywhere else
            // it goes home (the core stops the speaker or the microphone itself)
            val keyboardVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
            BackHandler(enabled = v.screen != "home" && !keyboardVisible) {
                val now = model.view
                if (now?.screen == "send" && now.send.phase != "pick") model.dispatch(Ev.closeSend)
                else model.dispatch(Ev.navigate("home"))
            }
        }
    }
}

/** The home screen: the brand, the headline, Send and Receive, the language and the version. */
@Composable
fun HomeScreen(model: AppModel) {
    val v = model.view ?: return
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().height(58.dp), verticalAlignment = Alignment.CenterVertically) {
                BrandMark()
                Spacer(Modifier.padding(5.dp))
                Label(model.t("brand"), size = 16.sp, weight = FontWeight.SemiBold)
                Spacer(Modifier.weight(1f))
                Box(
                    Modifier
                        .clip(CircleShape)
                        .border(1.dp, Sono.line, CircleShape)
                        .clickable(role = Role.Button) { model.dispatch(Ev.toggleLang) }
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                ) { Label(model.t("language"), size = 14.sp, color = Sono.muted) }
            }
            Spacer(Modifier.height(20.dp))
            HeroWave(Modifier.fillMaxWidth().height(140.dp))
            Spacer(Modifier.height(28.dp))
            HeroTitle(model.t("heroTitle"))
            Spacer(Modifier.height(14.dp))
            Text(model.t("heroSub"), color = Sono.muted, fontSize = 17.sp, lineHeight = 26.sp)
            Spacer(Modifier.height(26.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                SonoButton(model.t("send"), Modifier.weight(1f), kind = BtnKind.Primary, big = true) { model.dispatch(Ev.navigate("send")) }
                SonoButton(model.t("receive"), Modifier.weight(1f), big = true) { model.dispatch(Ev.navigate("receive")) }
            }
            Spacer(Modifier.height(16.dp))
            Text(model.t("heroNote"), color = Sono.faint, fontSize = 13.5.sp, lineHeight = 20.sp)
            Spacer(Modifier.height(40.dp))
            Box(Modifier.fillMaxWidth().height(1.dp).background(Sono.line))
            // the version, for reports: the core's version, commit and date
            Text(
                "${model.t("version")} ${v.build}",
                color = Sono.faint,
                fontSize = 12.sp,
                modifier = Modifier.padding(top = 18.dp, bottom = 24.dp),
            )
        }
    }
}

/** "Send files with sound.": the word for sound in the gradient, as on the website. */
@Composable
private fun HeroTitle(title: String) {
    val word = listOf("sound", "声音").firstOrNull { title.contains(it) }
    val text = buildAnnotatedString {
        if (word == null) {
            append(title)
        } else {
            val i = title.indexOf(word)
            append(title.substring(0, i))
            withStyle(SpanStyle(brush = Sono.hero)) { append(word) }
            append(title.substring(i + word.length))
        }
    }
    Text(text, color = Sono.text, fontSize = 40.sp, lineHeight = 44.sp, fontWeight = FontWeight.Bold, modifier = Modifier.semantics { heading() })
}

/** The website's hero picture: a still spectrum whose bars breathe. */
@Composable
private fun HeroWave(modifier: Modifier) {
    val bars = remember {
        List(28) { i ->
            val x = i / 27.0
            val h = 0.35 + 0.65 * sin(PI * x) * (0.75 + 0.25 * sin(i * 1.7))
            (h * 150 / 220).toFloat() to ((i * 0.137) % 1.6).toFloat()
        }
    }
    val t by rememberInfiniteTransition(label = "wave").animateFloat(
        0f, 1.6f, infiniteRepeatable(tween(1600, easing = LinearEasing)), label = "t",
    )
    val shape = RoundedCornerShape(28.dp)
    Canvas(
        modifier
            .clip(shape)
            .background(Brush.radialGradient(listOf(Color(0xFF1A2346), Color(0xFF0E111A))))
            .border(1.dp, Sono.line, shape),
    ) {
        // 6 dp bars 5 dp apart, narrower when the panel is
        val k = minOf(1f, size.width * 0.9f / (bars.size * 11.dp.toPx()))
        val bw = 6.dp.toPx() * k
        val gap = 5.dp.toPx() * k
        val total = bars.size * bw + (bars.size - 1) * gap
        val x0 = (size.width - total) / 2
        val brush = Brush.verticalGradient(listOf(Sono.accent2, Sono.accent))
        for ((i, b) in bars.withIndex()) {
            val phase = ((t + b.second) / 1.6f) % 1f
            val s = 0.35f + 0.65f * (0.5f - 0.5f * cos(2f * PI.toFloat() * phase))
            val h = b.first * size.height * 1.15f * s
            drawRoundRect(
                brush, Offset(x0 + i * (bw + gap), (size.height - h) / 2), Size(bw, h), CornerRadius(bw / 2),
                alpha = 0.9f,
            )
        }
    }
}
