package com.shelchin.sonocode.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

// Kotlin mirrors of the core's view model and of the update envelope (src/app/core/src/app.rs,
// src/app/core/src/runtime.rs; the contract is src/app/SHELLS.md). Field names are the core's
// camelCase JSON.

val WireJson = Json { ignoreUnknownKeys = true; explicitNulls = false }

@Serializable
data class UpdateWire(val view: ViewModel, val requests: List<RequestWire> = emptyList())

/** id 0 = a notification: perform, never answer. */
@Serializable
data class RequestWire(val id: Long, val op: OpWire)

/** Every shell operation, flattened: `type` says which one, the rest are its fields. */
@Serializable
data class OpWire(
    val type: String,
    val json: String? = null,
    val on: Boolean? = null,
    val kind: String? = null,
    val name: String? = null,
    val mime: String? = null,
    val pretty: Boolean? = null,
    val url: String? = null,
)

@Serializable
data class ViewModel(
    val rev: Long,
    val screen: String,
    val lang: String,
    val platform: String,
    val build: String = "",
    val send: SendVM,
    val recv: RecvVM,
    val done: DoneVM? = null,
)

@Serializable
data class SpeedVM(val id: String, val label: String, val rateText: String)

@Serializable
data class SendVM(
    /** "pick" | "preparing" | "ready" */
    val phase: String,
    /** "file" | "text" */
    val tab: String,
    val textInfo: String = "",
    val canSendText: Boolean = false,
    val label: String = "",
    val isText: Boolean = false,
    val sizeText: String = "",
    val payloadText: String = "",
    val estimateText: String = "",
    val playedText: String = "",
    val playing: Boolean = false,
    val speed: String,
    val style: String,
    val volume: Float,
    val volumeText: String,
    val speeds: List<SpeedVM> = emptyList(),
    val error: String? = null,
)

@Serializable
data class ProgressVM(val name: String, val text: String, val fraction: Double, val etaText: String)

@Serializable
data class AdviceVM(val warn: Boolean, val text: String)

@Serializable
data class RecvVM(
    /** "start" | "listening" | "done" */
    val phase: String,
    /** "denied" | "unavailable" | "failed" */
    val micError: String? = null,
    val micErrorText: String? = null,
    val micMessage: String? = null,
    val heard: Boolean = false,
    val statusText: String = "",
    val waiting: Boolean = false,
    val qualityText: String = "–",
    val senderText: String = "–",
    val rateText: String = "–",
    val levelText: String = "–",
    val clockText: String? = null,
    val progress: ProgressVM? = null,
    val advice: AdviceVM? = null,
    val checksum: Boolean = false,
    val refused: String? = null,
)

@Serializable
data class DoneVM(
    val name: String,
    val sizeText: String,
    /** "message" | "json" | "text" | "image" | "file" */
    val kind: String,
    val mime: String,
    val link: String? = null,
    val chars: Long? = null,
    val lines: Long? = null,
    val timeText: String,
    val pretty: Boolean,
    val wrap: Boolean,
    val font: Int,
    val copied: Boolean = false,
)

/** Events, as the core's JSON vocabulary (src/app/core/src/app.rs `Event`). */
object Ev {
    private fun e(type: String) = buildJsonObject { put("type", type) }
    fun start(locale: String) = buildJsonObject { put("type", "start"); put("locale", locale); put("platform", "android") }
    fun navigate(screen: String) = buildJsonObject { put("type", "navigate"); put("screen", screen) }
    val toggleLang = e("toggle_lang")
    fun appActive(on: Boolean) = buildJsonObject { put("type", "app_active"); put("active", on) }
    fun sourceTab(t: String) = buildJsonObject { put("type", "source_tab"); put("tab", t) }
    fun textChanged(t: String) = buildJsonObject { put("type", "text_changed"); put("text", t) }
    val pickFile = e("pick_file")
    val pickMedia = e("pick_media")
    val sendText = e("send_text")
    fun speed(v: String) = buildJsonObject { put("type", "set_speed"); put("value", v) }
    fun style(v: String) = buildJsonObject { put("type", "set_style"); put("value", v) }
    fun volume(v: Float) = buildJsonObject { put("type", "set_volume"); put("value", v) }
    val togglePlay = e("toggle_play")
    val closeSend = e("close_send")
    val startListening = e("start_listening")
    val stopListening = e("stop_listening")
    val receiveAnother = e("receive_another")
    val copy = e("copy")
    val openLink = e("open_link")
    val save = e("save")
    val share = e("share")
    val openFile = e("open_file")
    val openSettings = e("open_settings")
    fun jsonView(pretty: Boolean) = buildJsonObject { put("type", "set_json_view"); put("pretty", pretty) }
    val toggleWrap = e("toggle_wrap")
    fun font(d: Int) = buildJsonObject { put("type", "set_font"); put("delta", d) }
}

typealias Event = JsonObject
