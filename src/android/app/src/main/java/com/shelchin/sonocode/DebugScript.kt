package com.shelchin.sonocode

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.util.Log
import androidx.lifecycle.lifecycleScope
import com.shelchin.sonocode.core.AppModel
import com.shelchin.sonocode.core.Ev
import com.shelchin.sonocode.core.WireJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.jsonObject
import java.io.ByteArrayOutputStream
import java.io.File

/**
 * Debug and bench builds: drive the app from an intent extra, for device tests without touching it.
 *
 *     adb shell am start -n ltd.mondaylabs.sonocode/com.shelchin.sonocode.MainActivity \
 *       --es sono.script "'nav:send;tab:text;text:Hello;sendtext'"
 *
 * Commands: nav:<screen>, lang, tab:<file|text>, text:<message>, sendtext, demo:<bytes>[:<name>],
 * json, image, play, close, speed:<id>, style:<id>, volume:<0..1>, listen, stop, again,
 * capture:<seconds> (the sender's sound pulled from the core, not played), loopback (listen to
 * the captured sound instead of the microphone: a whole transfer without any sound),
 * event:<json>, wait:<seconds>, dump (the view model to files/view.json), watch:<seconds> (the
 * receiver's numbers each second, tag sono-watch). Each command is logged (tag sono-script).
 */
object DebugScript {
    private var captured = FloatArray(0)

    fun run(activity: MainActivity, model: AppModel, script: String) {
        if (!BuildConfig.SCRIPTS) return
        activity.lifecycleScope.launch {
            delay(600)
            for (raw in script.split(';')) {
                val cmd = raw.split(':', limit = 2)
                val arg = cmd.getOrElse(1) { "" }
                Log.i("sono-script", raw)
                when (cmd[0]) {
                    "nav" -> model.dispatch(Ev.navigate(arg))
                    "lang" -> model.dispatch(Ev.toggleLang)
                    "tab" -> model.dispatch(Ev.sourceTab(arg))
                    "text" -> model.editDraft(arg)
                    "sendtext" -> model.dispatch(Ev.sendText)
                    "demo" -> {
                        // demo:<bytes>[:<file name>]
                        val parts = arg.split(':', limit = 2)
                        val n = parts[0].toIntOrNull() ?: 20000
                        var x = 0x9e3779b9.toInt()
                        val bytes = ByteArray(n) { x = x xor (x shl 13); x = x xor (x ushr 17); x = x xor (x shl 5); x.toByte() }
                        model.core.loadFile(parts.getOrNull(1) ?: "demo-$n.bin", bytes)
                    }
                    "json" -> {
                        model.editDraft("""{"name":"SonoCode","version":1,"big":12345678901234567890,"list":[1,2,3,{"deep":true}],"url":"https://sonocode.link/?a=1","note":"用声音传文件","nothing":null}""")
                        model.dispatch(Ev.sendText)
                    }
                    "image" -> {
                        val bmp = Bitmap.createBitmap(720, 480, Bitmap.Config.ARGB_8888)
                        val c = Canvas(bmp)
                        c.drawColor(0xFF10131C.toInt())
                        val p = Paint(Paint.ANTI_ALIAS_FLAG)
                        listOf(0xFF5EE6C3, 0xFF7C9CFF, 0xFF9B7CFF, 0xFFFFB86B).forEachIndexed { i, col ->
                            p.color = col.toInt(); c.drawCircle(120f + i * 160f, 240f, 64f, p)
                        }
                        val out = ByteArrayOutputStream()
                        bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
                        model.core.loadFile("circles.png", out.toByteArray())
                    }
                    "play" -> model.dispatch(Ev.togglePlay)
                    "close" -> model.dispatch(Ev.closeSend)
                    "speed" -> model.dispatch(Ev.speed(arg))
                    "style" -> model.dispatch(Ev.style(arg))
                    "volume" -> arg.toFloatOrNull()?.let { model.dispatch(Ev.volume(it)) }
                    "listen" -> model.dispatch(Ev.startListening)
                    "capture" -> {
                        // capture:<seconds>: what the sender plays, recorded silently in memory
                        val secs = arg.toDoubleOrNull() ?: 10.0
                        captured = withContext(Dispatchers.Default) { model.debugCapture(secs) }
                        Log.i("sono-script", "captured ${captured.size} samples")
                    }
                    "loopback" -> {
                        // the captured sound as the microphone's input: nav:receive;loopback
                        model.debugListenTo(captured)
                        model.dispatch(Ev.startListening)
                    }
                    "stop" -> model.dispatch(Ev.stopListening)
                    "again" -> model.dispatch(Ev.receiveAnother)
                    "wait" -> delay(((arg.toDoubleOrNull() ?: 1.0) * 1000).toLong())
                    "event" -> runCatching { model.dispatch(WireJson.parseToJsonElement(arg).jsonObject) }
                    "dump" -> File(activity.filesDir, "view.json").writeText(model.core.view())
                    "watch" -> {
                        val out = File(activity.filesDir, "watch.txt")
                        repeat(arg.toIntOrNull() ?: 30) {
                            val r = model.view?.recv
                            val clock = java.text.SimpleDateFormat("HH:mm:ss", java.util.Locale.US).format(java.util.Date())
                            val line = "$clock ${r?.phase} ${r?.statusText} | signal ${r?.qualityText} sender ${r?.senderText} rate ${r?.rateText} " +
                                "level ${r?.levelText} clock ${r?.clockText} | ${r?.progress?.text} ${r?.progress?.etaText} | ${r?.advice?.text}"
                            Log.i("sono-watch", line)
                            out.appendText(line + "\n")
                            delay(1000)
                        }
                    }
                    else -> Log.w("sono-script", "unknown command $raw")
                }
            }
        }
    }
}
