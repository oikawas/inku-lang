package app.inku.mobile.audio

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.media.VolumeShaper
import android.os.Handler
import android.os.Looper
import app.inku.mobile.pipeline.NativePipelineBridge
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.floor

/** A producer renders PCM independently of the blocking AudioTrack writer. */
internal class OnpuPlayer(
    context: Context,
    private val scope: CoroutineScope,
    private val finished: (Boolean) -> Unit,
) {
    private val app = context.applicationContext
    private val audio = app.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
    private val mainHandler = Handler(Looper.getMainLooper())
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(attributes)
        .setOnAudioFocusChangeListener({ change -> if (change < 0) cut(interrupted = true) }, mainHandler)
        .build()
    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) { cut(interrupted = true) }
    }
    private var playback: Job? = null
    private var fade: Job? = null
    private var track: AudioTrack? = null
    private var generation = 0L

    fun play(onpu: ByteArray) {
        val previous = playback
        cut(notify = false)
        val serial = ++generation
        playback = scope.launch {
            var focused = false
            var registered = false
            var failed = false
            try {
                previous?.join()
                currentCoroutineContext().ensureActive()
                focused = audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
                check(focused) { "audio_focus_unavailable" }
                app.registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), Context.RECEIVER_NOT_EXPORTED)
                registered = true
                withContext(Dispatchers.IO) { stream(onpu, serial) }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                android.util.Log.w("OnpuPlayer", "Playback failed", error)
                failed = true
            } finally {
                if (registered) app.unregisterReceiver(noisy)
                if (focused) audio.abandonAudioFocusRequest(focus)
                if (serial == generation) {
                    playback = null
                    finished(failed)
                }
            }
        }
    }

    private suspend fun stream(onpu: ByteArray, serial: Long) = coroutineScope {
        val handle = NativePipelineBridge.onpuSynthNew(onpu)
        var output: AudioTrack? = null
        try {
            val nativeRate = AudioTrack.getNativeOutputSampleRate(AudioManager.STREAM_MUSIC).takeIf { it > 0 } ?: 48_000
            var rate = 48_000
            for (candidate in listOf(48_000, nativeRate).distinct()) {
                val minimum = AudioTrack.getMinBufferSize(candidate, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_FLOAT)
                if (minimum <= 0) continue
                val attempt = try {
                    AudioTrack.Builder().setAudioAttributes(attributes)
                        .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_FLOAT)
                            .setSampleRate(candidate).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build())
                        .setTransferMode(AudioTrack.MODE_STREAM).setBufferSizeInBytes(maxOf(minimum, 8192 * 8)).build()
                } catch (_: IllegalArgumentException) {
                    null
                } catch (_: UnsupportedOperationException) {
                    null
                }
                if (attempt?.state == AudioTrack.STATE_INITIALIZED) {
                    output = attempt
                    rate = candidate
                    break
                }
                attempt?.release()
            }
            val selected = checkNotNull(output) { "audio_track_unavailable" }
            withContext(Dispatchers.Main.immediate) {
                currentCoroutineContext().ensureActive()
                check(serial == generation)
                track = selected
            }
            NativePipelineBridge.onpuSynthFade(handle, 0, 96_000)
            val available = Channel<FloatArray>(3)
            val ready = Channel<FloatArray>(3)
            repeat(3) { available.send(FloatArray(8192 * 2)) }
            val producer = launch(Dispatchers.Default) {
                while (true) {
                    val buffer = available.receive()
                    NativePipelineBridge.onpuSynthRender(handle, buffer)
                    ready.send(buffer)
                }
            }
            val resampler = if (rate == 48_000) null else StereoResampler(rate)
            try {
                selected.play()
                while (true) {
                    currentCoroutineContext().ensureActive()
                    val buffer = ready.receive()
                    val samples = resampler?.convert(buffer) ?: buffer
                    var offset = 0
                    while (offset < samples.size) {
                        currentCoroutineContext().ensureActive()
                        val count = selected.write(samples, offset, samples.size - offset, AudioTrack.WRITE_BLOCKING)
                        check(count > 0) { "audio_write_failed: $count" }
                        offset += count
                    }
                    available.send(buffer)
                }
            } finally {
                withContext(NonCancellable) { producer.cancelAndJoin() }
                available.close()
                ready.close()
            }
        } finally {
            withContext(Dispatchers.Main.immediate + NonCancellable) {
                if (track === output) track = null
            }
            output?.release()
            NativePipelineBridge.onpuSynthFree(handle)
        }
    }

    fun fadeOut() {
        if (fade?.isActive == true) return
        val output = track ?: run { cut(); return }
        val serial = generation
        fade = scope.launch {
            val shape = output.createVolumeShaper(
                VolumeShaper.Configuration.Builder().setDuration(1500)
                    .setCurve(floatArrayOf(0f, 1f), floatArrayOf(1f, 0f)).build(),
            )
            try {
                shape.apply(VolumeShaper.Operation.PLAY)
                delay(1500)
                if (serial == generation) cut()
            } finally { shape.close() }
        }
    }

    fun cut(interrupted: Boolean = false, notify: Boolean = true) {
        val hadPlayback = playback?.isActive == true || track != null
        generation++
        fade?.cancel()
        fade = null
        track?.let { runCatching { it.pause(); it.flush() } }
        playback?.cancel()
        if (hadPlayback && notify) finished(interrupted)
    }
}

/** Linear interpolation keeps its phase and the last stereo frame across blocks. */
internal class StereoResampler(private val outputRate: Int) {
    private var position = 0.0
    private var previousLeft = 0f
    private var previousRight = 0f
    private var hasPrevious = false

    fun convert(input: FloatArray): FloatArray {
        require(input.size % 2 == 0 && outputRate > 0)
        val frames = input.size / 2
        val result = FloatArray(((frames + 2L) * outputRate / 48_000 + 2).toInt() * 2)
        var count = 0
        val step = 48_000.0 / outputRate
        while (position < frames - 1) {
            val index = floor(position).toInt()
            val fraction = (position - index).toFloat()
            val left = if (index < 0 && hasPrevious) previousLeft else input[index.coerceAtLeast(0) * 2]
            val right = if (index < 0 && hasPrevious) previousRight else input[index.coerceAtLeast(0) * 2 + 1]
            val next = (index + 1).coerceAtLeast(0) * 2
            result[count++] = left + (input[next] - left) * fraction
            result[count++] = right + (input[next + 1] - right) * fraction
            position += step
        }
        position -= frames
        previousLeft = input[input.size - 2]
        previousRight = input[input.size - 1]
        hasPrevious = true
        return result.copyOf(count)
    }
}
