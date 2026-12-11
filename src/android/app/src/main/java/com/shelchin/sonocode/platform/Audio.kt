package com.shelchin.sonocode.platform

import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AudioEffect
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import android.os.Process
import android.util.Log
import uniffi.sono_ffi.SonoCore

/**
 * The speaker: a float mono [AudioTrack] on the media path, at the output's native rate, fed by
 * one urgent-audio thread that pulls blocks from `core.audioOut(frames, rate)` and writes them
 * blocking. The core returns silence when nothing plays, so pausing needs nothing here.
 */
class Speaker(private val context: Context, private val core: SonoCore) {
    private class Run {
        @Volatile var on = true
    }

    private var run: Run? = null
    private var thread: Thread? = null

    @Synchronized
    fun start() {
        if (run != null) return
        val r = Run()
        run = r
        thread = Thread({ loop(r) }, "sono-speaker").apply {
            priority = Thread.MAX_PRIORITY
            start()
        }
    }

    @Synchronized
    fun stop() {
        run?.on = false
        run = null
        // the loop ends after the block it is writing (≈ 20 ms)
        thread?.join(500)
        thread = null
    }

    private fun loop(r: Run) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val am = context.getSystemService(AudioManager::class.java)
        val rate = am?.getProperty(AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE)?.toIntOrNull()?.takeIf { it in 8000..192000 } ?: 48000
        val frames = BLOCK
        val track = try {
            val min = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_FLOAT)
            AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                        .setSampleRate(rate)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build(),
                )
                // four blocks of headroom: a late wake-up of this thread is not a gap in the sound
                .setBufferSizeInBytes(maxOf(min, frames * 4 * 4))
                .setTransferMode(AudioTrack.MODE_STREAM)
                .build()
        } catch (e: Exception) {
            Log.w("sono", "speaker: no audio track: $e")
            return
        }
        try {
            track.play()
            val buf = FloatArray(frames)
            while (r.on) {
                val block = core.audioOut(frames.toUInt(), rate.toUInt())
                val n = minOf(block.size, buf.size)
                for (i in 0 until n) buf[i] = block[i]
                if (n == 0) continue
                val w = track.write(buf, 0, n, AudioTrack.WRITE_BLOCKING)
                if (w < 0) {
                    Log.w("sono", "speaker: write failed ($w)")
                    break
                }
            }
            track.pause()
            track.flush()
            track.stop()
        } catch (e: Exception) {
            Log.w("sono", "speaker: $e")
        } finally {
            track.release()
        }
    }

    companion object {
        const val BLOCK = 1024
    }
}

/**
 * The microphone with no echo cancellation, noise suppression or automatic gain: the
 * `UNPROCESSED` source where the device supports it, else `VOICE_RECOGNITION` (which Android
 * defines without them). Float samples where the device gives them, else 16-bit converted;
 * mono; 48 kHz, else 44.1 kHz. One reader thread hands blocks to `core.audioIn`.
 */
class Microphone(private val context: Context, private val core: SonoCore) {
    /** Why the microphone did not open: the core's `MicError` and a message. */
    class Failure(val error: String, val message: String)

    private class Run {
        @Volatile var on = true
    }

    private var run: Run? = null
    private var thread: Thread? = null
    private var record: AudioRecord? = null
    private val effects = mutableListOf<AudioEffect>()

    /** Opens and starts the microphone (RECORD_AUDIO must be granted); null when it runs. */
    @SuppressLint("MissingPermission") // the caller asks for RECORD_AUDIO first
    @Synchronized
    fun start(): Failure? {
        if (run != null) return null
        if (!context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE)) {
            return Failure("unavailable", "no microphone")
        }
        val am = context.getSystemService(AudioManager::class.java)
        val unprocessed = am?.getProperty(AudioManager.PROPERTY_SUPPORT_AUDIO_SOURCE_UNPROCESSED) == "true"
        val source = if (unprocessed) MediaRecorder.AudioSource.UNPROCESSED else MediaRecorder.AudioSource.VOICE_RECOGNITION
        var opened: AudioRecord? = null
        var rate = 0
        var float = false
        var lastError = "no supported format"
        try {
            loop@ for (enc in intArrayOf(AudioFormat.ENCODING_PCM_FLOAT, AudioFormat.ENCODING_PCM_16BIT)) {
                for (r in intArrayOf(48000, 44100)) {
                    val min = AudioRecord.getMinBufferSize(r, AudioFormat.CHANNEL_IN_MONO, enc)
                    if (min <= 0) continue
                    val bytes = if (enc == AudioFormat.ENCODING_PCM_FLOAT) 4 else 2
                    val rec = try {
                        AudioRecord.Builder()
                            .setAudioSource(source)
                            .setAudioFormat(
                                AudioFormat.Builder().setEncoding(enc).setSampleRate(r).setChannelMask(AudioFormat.CHANNEL_IN_MONO).build(),
                            )
                            // a quarter of a second: the reader may be late without losing samples
                            .setBufferSizeInBytes(maxOf(min * 2, r / 4 * bytes))
                            .build()
                    } catch (e: UnsupportedOperationException) {
                        lastError = e.message ?: e.toString()
                        continue
                    }
                    if (rec.state != AudioRecord.STATE_INITIALIZED) {
                        rec.release()
                        lastError = "not initialized ($r Hz)"
                        continue
                    }
                    opened = rec
                    rate = r
                    float = enc == AudioFormat.ENCODING_PCM_FLOAT
                    break@loop
                }
            }
        } catch (e: SecurityException) {
            return Failure("denied", e.message ?: "")
        } catch (e: Exception) {
            return Failure("failed", e.message ?: e.toString())
        }
        val rec = opened ?: return Failure("unavailable", lastError)
        disableEffects(rec.audioSessionId)
        try {
            rec.startRecording()
        } catch (e: Exception) {
            releaseEffects()
            rec.release()
            return Failure("failed", e.message ?: e.toString())
        }
        if (rec.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
            releaseEffects()
            rec.release()
            // another app holds the microphone
            return Failure("unavailable", "the microphone is in use")
        }
        Log.i("sono", "microphone: ${if (unprocessed) "unprocessed" else "voice recognition"}, ${if (float) "float" else "16-bit"}, $rate Hz")
        record = rec
        val r = Run()
        run = r
        thread = Thread({ read(r, rec, rate, float) }, "sono-mic").apply {
            priority = Thread.MAX_PRIORITY
            start()
        }
        return null
    }

    @Synchronized
    fun stop() {
        run?.on = false
        run = null
        // stop() ends a blocking read at once
        runCatching { record?.stop() }
        thread?.join(500)
        thread = null
        record?.release()
        record = null
        releaseEffects()
    }

    private fun read(r: Run, rec: AudioRecord, rate: Int, float: Boolean) {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        val n = 1024
        val f = FloatArray(n)
        val s = ShortArray(if (float) 0 else n)
        while (r.on) {
            val got = if (float) {
                rec.read(f, 0, n, AudioRecord.READ_BLOCKING)
            } else {
                val k = rec.read(s, 0, n)
                for (i in 0 until maxOf(k, 0)) f[i] = s[i] / 32768f
                k
            }
            if (got < 0) {
                Log.w("sono", "microphone: read failed ($got)")
                break
            }
            if (got == 0) continue
            val block = ArrayList<Float>(got)
            for (i in 0 until got) block.add(f[i])
            core.audioIn(block, rate.toUInt())
        }
    }

    /** Some vendors attach these to every capture; the signal needs them off. */
    private fun disableEffects(session: Int) {
        if (AutomaticGainControl.isAvailable()) runCatching { AutomaticGainControl.create(session) }.getOrNull()?.let { effects += it }
        if (NoiseSuppressor.isAvailable()) runCatching { NoiseSuppressor.create(session) }.getOrNull()?.let { effects += it }
        if (AcousticEchoCanceler.isAvailable()) runCatching { AcousticEchoCanceler.create(session) }.getOrNull()?.let { effects += it }
        for (e in effects) runCatching { e.enabled = false }
    }

    private fun releaseEffects() {
        for (e in effects) runCatching { e.release() }
        effects.clear()
    }
}
