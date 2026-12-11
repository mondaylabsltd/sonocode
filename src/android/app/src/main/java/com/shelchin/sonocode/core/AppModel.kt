package com.shelchin.sonocode.core

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import com.shelchin.sonocode.BuildConfig
import com.shelchin.sonocode.MainActivity
import com.shelchin.sonocode.platform.DeviceControl
import com.shelchin.sonocode.platform.Files
import com.shelchin.sonocode.platform.Haptics
import com.shelchin.sonocode.platform.Microphone
import com.shelchin.sonocode.platform.Speaker
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import uniffi.sono_ffi.ShellListener
import uniffi.sono_ffi.SonoCore
import uniffi.sono_ffi.sonoLabels
import java.util.Locale
import java.util.concurrent.Executors

/**
 * The shell's half of the bridge (src/app/SHELLS.md): forwards events to the core, shows its
 * view, and performs the operations it asks for. It decides nothing.
 */
class AppModel(private val activity: MainActivity) {
    var view by mutableStateOf<ViewModel?>(null)
        private set
    var labels by mutableStateOf<Map<String, String>>(emptyMap())
        private set

    /**
     * The Text tab's text. The view model does not carry it back, so the field's text lives
     * here (a share from another app sets it too); every edit goes to the core as `text_changed`.
     */
    var draft by mutableStateOf("")
        private set

    private val main = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor()
    private var labelsLang = ""
    private val prefs = activity.getSharedPreferences("sono", Context.MODE_PRIVATE)
    private val device = DeviceControl(activity)
    val haptics = Haptics(activity)

    val core: SonoCore = SonoCore(object : ShellListener {
        override fun onUpdate(updateJson: String) {
            // any thread: decoded here, applied on the main thread, in order
            val update = try {
                WireJson.decodeFromString(UpdateWire.serializer(), updateJson)
            } catch (e: Exception) {
                Log.w("sono", "undecodable update: $e")
                return
            }
            main.post { apply(update) }
        }
    })
    private val speaker = Speaker(activity, core)
    private val mic = Microphone(activity, core)

    init {
        dispatch(Ev.start(Locale.getDefault().toLanguageTag()))
        runCatching { accept(WireJson.decodeFromString(ViewModel.serializer(), core.view())) }
    }

    fun t(key: String): String = labels[key] ?: key

    fun dispatch(event: Event) {
        try {
            core.dispatch(event.toString())
        } catch (e: Exception) {
            Log.w("sono", "rejected event $event: $e")
        }
    }

    fun editDraft(text: String) {
        draft = text
        dispatch(Ev.textChanged(text))
    }

    /** Debug: updates applied so far. */
    var updates = 0L
        private set

    private fun apply(update: UpdateWire) {
        updates++
        if (update.view.rev >= (view?.rev ?: 0)) accept(update.view)
        for (r in update.requests) perform(r)
    }

    private fun accept(v: ViewModel) {
        if (v.lang != labelsLang) {
            labelsLang = v.lang
            labels = runCatching {
                WireJson.parseToJsonElement(sonoLabels(v.lang)).jsonObject.mapValues { it.value.jsonPrimitive.content }
            }.getOrDefault(emptyMap())
        }
        if (v != view) view = v
    }

    private fun answer(id: Long, output: JsonObject) {
        if (id == 0L) return
        try {
            core.resolve(id.toULong(), output.toString())
        } catch (e: Exception) {
            Log.w("sono", "rejected answer $output: $e")
        }
    }

    private fun finished(ok: Boolean, cancelled: Boolean = false) = buildJsonObject {
        put("type", "finished"); put("ok", ok); put("cancelled", cancelled)
    }

    private fun mic(ok: Boolean, error: String? = null, message: String? = null) = buildJsonObject {
        put("type", "mic"); put("ok", ok)
        if (error != null) put("error", error)
        if (!message.isNullOrEmpty()) put("message", message)
    }

    // ---------------------------------------------------------------- operations

    private fun perform(r: RequestWire) {
        val op = r.op
        when (op.type) {
            "load_prefs" -> answer(r.id, buildJsonObject {
                put("type", "prefs")
                put("json", prefs.getString("prefs", null)?.let { JsonPrimitive(it) } ?: JsonNull)
            })
            "save_prefs" -> prefs.edit { putString("prefs", op.json) }
            "keep_awake" -> device.keepAwake(op.on == true)
            "haptic" -> haptics.play(op.kind ?: "light")
            "speaker_start" -> speaker.start()
            "speaker_stop" -> speaker.stop()
            "mic_start" -> {
                val id = r.id
                debugFeed?.let { feed ->
                    // debug builds: recorded samples instead of the microphone (no sound at all)
                    debugFeed = null
                    feeder = feed(feed.first, feed.second)
                    answer(id, mic(true))
                    return
                }
                activity.withMicPermission { granted ->
                    if (!granted) {
                        answer(id, mic(false, "denied"))
                    } else {
                        val fail = mic.start()
                        answer(id, if (fail == null) mic(true) else mic(false, fail.error, fail.message))
                    }
                }
            }
            "mic_stop" -> {
                feeder?.interrupt()
                feeder = null
                mic.stop()
            }
            "pick_file", "pick_media" -> {
                val id = r.id
                // the same loading either way: a document, or a picture or video from the library
                val pick: ((Uri?) -> Unit) -> Unit = if (op.type == "pick_media") activity::pickMedia else activity::pickFile
                pick { uri ->
                    if (uri == null) answer(id, finished(false, cancelled = true))
                    else load(uri) { ok -> answer(id, finished(ok)) }
                }
            }
            "save_file", "share_file", "open_file" -> {
                val id = r.id
                val name = op.name ?: "file"
                val mime = op.mime ?: "application/octet-stream"
                val bytes = core.receivedBytes()
                if (bytes == null) {
                    answer(id, finished(false)); return
                }
                when (op.type) {
                    "save_file" -> Files.save(activity, bytes, name, mime) { ok, cancelled ->
                        if (ok) haptics.play("success")
                        answer(id, finished(ok, cancelled))
                    }
                    "share_file" -> answer(id, finished(Files.share(activity, bytes, name, mime)))
                    else -> answer(id, finished(Files.open(activity, bytes, name, mime)))
                }
            }
            "copy_text" -> {
                val text = core.copyText(op.pretty ?: true)
                if (text != null) {
                    val cm = activity.getSystemService(ClipboardManager::class.java)
                    cm.setPrimaryClip(ClipData.newPlainText("SonoCode", text))
                }
            }
            "open_url" -> op.url?.let { runCatching { activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(it))) } }
            "open_settings" -> runCatching {
                activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", activity.packageName, null)))
            }
            else -> {
                Log.w("sono", "unknown operation ${op.type}")
                answer(r.id, finished(false))
            }
        }
    }

    /**
     * Reads a chosen or shared file off the main thread and hands it to the core. A file over
     * the core's limit is never read whole: the shell reports it with the core's own words.
     */
    private fun load(uri: Uri, done: (Boolean) -> Unit) {
        io.execute {
            val result = Files.load(activity, uri) { name, bytes -> core.loadFile(name, bytes) }
            main.post {
                when (result) {
                    Files.Load.OK -> {}
                    Files.Load.FAILED -> core.loadFailed("")
                    Files.Load.TOO_LARGE -> core.loadFailed(t("tooLarge").replace("{n}", Files.MAX_LABEL))
                }
                done(result == Files.Load.OK)
            }
        }
    }

    /** A file shared to SonoCode from another app. */
    fun open(uri: Uri) {
        val v = view
        // a new source replaces what plays (the core does this itself for a file it accepts)
        if (v != null && v.screen == "send" && v.send.phase != "pick") dispatch(Ev.closeSend)
        dispatch(Ev.navigate("send"))
        load(uri) {}
    }

    /** Text shared to SonoCode from another app: the Text tab, filled in. */
    fun openText(text: String) {
        val v = view
        if (v != null && v.screen == "send" && v.send.phase != "pick") dispatch(Ev.closeSend)
        dispatch(Ev.navigate("send"))
        dispatch(Ev.sourceTab("text"))
        editDraft(text)
    }

    // ---------------------------------------------------------------- debug builds

    /** Samples the next `mic_start` hands to the core instead of opening the microphone. */
    private var debugFeed: Pair<FloatArray, Int>? = null
    private var feeder: Thread? = null

    /**
     * Debug builds: stops the speaker and pulls `seconds` of the sender's sound straight from the
     * core (nothing is played), for [debugListenTo]. Takes `seconds / 2`; call off the main thread.
     */
    fun debugCapture(seconds: Double, rate: Int = 48000): FloatArray {
        if (!BuildConfig.SCRIPTS) return FloatArray(0)
        speaker.stop()
        val out = FloatArray((seconds * rate).toInt())
        var at = 0
        // at most twice real time: the core's sender fills its buffer on its own thread, and a
        // faster pull would record the silence of an underrun
        val start = System.nanoTime()
        while (at < out.size) {
            val ahead = at * 500_000_000L / rate - (System.nanoTime() - start)
            if (ahead > 0) Thread.sleep(ahead / 1_000_000)
            val block = core.audioOut(Speaker.BLOCK.toUInt(), rate.toUInt())
            for (v in block) {
                if (at == out.size) break
                out[at++] = v
            }
        }
        return out
    }

    /** Debug builds: the next `mic_start` "hears" these samples, twice as fast as real time. */
    fun debugListenTo(samples: FloatArray, rate: Int = 48000) {
        if (BuildConfig.SCRIPTS) debugFeed = samples to rate
    }

    private fun feed(samples: FloatArray, rate: Int): Thread = Thread({
        try {
            var at = 0
            while (at < samples.size) {
                val n = minOf(Speaker.BLOCK, samples.size - at)
                core.audioIn(samples.slice(at until at + n), rate.toUInt())
                at += n
                Thread.sleep(1000L * n / rate / 2)
            }
        } catch (_: InterruptedException) {
        }
    }, "sono-debug-feed").apply { start() }

    /** The activity is going away: nothing may keep playing or listening. */
    fun release() {
        speaker.stop()
        mic.stop()
    }
}
