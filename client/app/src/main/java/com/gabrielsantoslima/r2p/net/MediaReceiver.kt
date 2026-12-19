package com.gabrielsantoslima.r2p.net

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.os.SystemClock
import android.view.Surface
import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import com.gabrielsantoslima.r2p.protocol.v1.MediaFeedback
import com.gabrielsantoslima.r2p.protocol.v1.MediaOffer
import com.gabrielsantoslima.r2p.protocol.v1.MediaReady
import com.gabrielsantoslima.r2p.util.AppLog
import java.io.ByteArrayOutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.SocketException
import java.net.SocketTimeoutException
import java.nio.ByteBuffer
import java.time.Instant
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.math.ceil
import kotlin.math.max

data class MediaClock(
    val rttMs: Long = 0,
    val offsetMs: Long = 0,
    val synced: Boolean = false,
)

data class MediaStats(
    val active: Boolean = false,
    val width: Int = 0,
    val height: Int = 0,
    val fps: Int = 0,
    val e2eP50Ms: Double? = null,
    val e2eP95Ms: Double? = null,
    val bitrateKbps: Int = 0,
    val lossPermille: Int = 0,
    val error: String? = null,
)

/** Receives encrypted UDP video/audio, decodes with MediaCodec and plays audio. */
class MediaReceiver(
    private val offer: MediaOffer,
    private val surface: Surface,
    private val sendEnvelope: (ControlEnvelope) -> Boolean,
    private val clock: () -> MediaClock,
    private val onStats: (MediaStats) -> Unit,
    private val onError: (String) -> Unit,
) {
    @Volatile
    private var stopped = false
    @Volatile
    private var socket: DatagramSocket? = null
    private var videoCodec: MediaCodec? = null
    private var videoSps: ByteArray? = null
    private var videoPps: ByteArray? = null
    private val videoAssembler = FragmentAssembler()
    private val audioAssembler = FragmentAssembler()
    private val audioQueue = LinkedBlockingQueue<AudioItem>()
    private var audioThread: Thread? = null
    private val videoBufferInfo = MediaCodec.BufferInfo()
    private val latencies = ArrayDeque<Double>()
    private var currentStats = MediaStats(active = true, width = offer.videoWidth, height = offer.videoHeight)
    private var decodedFrames = 0L
    private var lastDecodedAtMs = 0L
    private var startedAtMs = 0L
    private var lastStatsAtMs = 0L
    private var lastFeedbackAtMs = 0L
    private var lastLogAtMs = 0L
    private var lastKeyframeRequestAtMs = 0L
    private var framesInInterval = 0
    private var bytesInInterval = 0L
    private var lastVideoSequence: Long? = null
    private var receivedVideoPackets = 0L
    private var lostVideoPackets = 0L

    private sealed interface AudioItem {
        data class Config(val opusHead: ByteArray) : AudioItem
        data class Packet(val timestampUs: Long, val data: ByteArray) : AudioItem
    }

    fun stop() {
        stopped = true
        runCatching { socket?.close() }
        audioThread?.interrupt()
    }

    fun run() {
        val mediaKey = offer.mediaKey.toByteArray()
        if (mediaKey.size != 32) {
            onError("Invalid media key")
            return
        }
        val (videoKey, audioKey) = MediaPacket.deriveKeys(mediaKey)
        val mediaSocket = try {
            DatagramSocket(0)
        } catch (error: Exception) {
            onError("Failed to open UDP media socket: ${error.message}")
            return
        }
        socket = mediaSocket
        runCatching { mediaSocket.receiveBufferSize = 2 * 1024 * 1024 }
        mediaSocket.soTimeout = 500

        startedAtMs = SystemClock.elapsedRealtime()
        lastStatsAtMs = startedAtMs
        lastFeedbackAtMs = startedAtMs
        lastLogAtMs = startedAtMs
        lastDecodedAtMs = startedAtMs

        val worker = Thread({ audioLoop() }, "r2p-audio-decode").apply {
            isDaemon = true
            start()
        }
        audioThread = worker

        val ready = MediaReady.newBuilder().setUdpPort(mediaSocket.localPort).build()
        if (!sendEnvelope(ControlEnvelope.newBuilder().setMediaReady(ready).build())) {
            onError("Could not signal media readiness")
            cleanup()
            return
        }
        onStats(MediaStats(active = true, width = offer.videoWidth, height = offer.videoHeight))
        AppLog.info(
            "media_receiver_started",
            "udp_port" to mediaSocket.localPort,
            "width" to offer.videoWidth,
            "height" to offer.videoHeight,
        )

        val buffer = ByteArray(65_536)
        val packet = DatagramPacket(buffer, buffer.size)
        try {
            while (!stopped) {
                packet.setData(buffer, 0, buffer.size)
                val received = try {
                    mediaSocket.receive(packet)
                    true
                } catch (_: SocketTimeoutException) {
                    false
                } catch (error: SocketException) {
                    if (stopped) break else throw error
                }
                if (received) {
                    val length = packet.length
                    bytesInInterval += length.toLong()
                    val parsed = MediaPacket.parseHeader(buffer, length)
                    if (parsed != null) {
                        val key = if (parsed.kind == MediaPacket.KIND_VIDEO) videoKey else audioKey
                        val decrypted = MediaPacket.decrypt(key, buffer, length)
                        if (decrypted != null) {
                            val (header, plaintext) = decrypted
                            when (header.kind) {
                                MediaPacket.KIND_VIDEO -> handleVideoPacket(header, plaintext)
                                MediaPacket.KIND_AUDIO -> handleAudioPacket(header, plaintext)
                            }
                        }
                    }
                }
                val now = SystemClock.elapsedRealtime()
                if (now - lastStatsAtMs >= 500) {
                    updateStats(now)
                    lastStatsAtMs = now
                }
                if (now - lastFeedbackAtMs >= 1_000) {
                    sendFeedback(now)
                    lastFeedbackAtMs = now
                }
            }
        } catch (error: Exception) {
            if (!stopped) {
                AppLog.error("media_receiver_error", "error" to error.message)
                onError(error.message ?: "Media receiver failed")
            }
        } finally {
            cleanup()
            onStats(MediaStats(active = false, width = offer.videoWidth, height = offer.videoHeight))
        }
    }

    private fun handleVideoPacket(header: MediaHeader, plaintext: ByteArray) {
        val last = lastVideoSequence
        if (last != null && header.sequence > last + 1) {
            lostVideoPackets += header.sequence - last - 1
        }
        if (last == null || header.sequence > last) {
            lastVideoSequence = header.sequence
        }
        receivedVideoPackets += 1
        val frame = videoAssembler.add(header, plaintext) ?: return
        feedVideoDecoder(header, frame)
    }

    private fun feedVideoDecoder(header: MediaHeader, accessUnit: ByteArray) {
        if (header.isKeyframe) {
            val (sps, pps) = extractCsd(accessUnit)
            if (sps != null && pps != null) {
                val changed = videoCodec == null ||
                    videoSps?.contentEquals(sps) != true ||
                    videoPps?.contentEquals(pps) != true
                if (changed) configureVideoDecoder(sps, pps)
            }
        }
        val codec = videoCodec ?: return
        try {
            var inputIndex = codec.dequeueInputBuffer(10_000)
            if (inputIndex < 0) inputIndex = codec.dequeueInputBuffer(10_000)
            if (inputIndex < 0) return
            val input = codec.getInputBuffer(inputIndex) ?: return
            input.clear()
            input.put(accessUnit)
            codec.queueInputBuffer(inputIndex, 0, accessUnit.size, header.timestampUs, 0)
            drainVideoOutput(codec)
        } catch (error: Exception) {
            AppLog.error("video_decode_error", "error" to error.message)
            if (!stopped) {
                runCatching { videoCodec?.stop() }
                runCatching { videoCodec?.release() }
                videoCodec = null
                videoSps = null
                videoPps = null
            }
        }
    }

    private fun configureVideoDecoder(sps: ByteArray, pps: ByteArray) {
        runCatching { videoCodec?.stop() }
        runCatching { videoCodec?.release() }
        videoCodec = null
        val format = MediaFormat.createVideoFormat(
            MediaFormat.MIMETYPE_VIDEO_AVC,
            offer.videoWidth,
            offer.videoHeight,
        )
        format.setByteBuffer("csd-0", ByteBuffer.wrap(sps))
        format.setByteBuffer("csd-1", ByteBuffer.wrap(pps))
        if (Build.VERSION.SDK_INT >= 30) {
            runCatching { format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1) }
        }
        val codec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        codec.configure(format, surface, null, 0)
        codec.start()
        videoCodec = codec
        videoSps = sps
        videoPps = pps
        AppLog.info("video_decoder_configured", "width" to offer.videoWidth, "height" to offer.videoHeight)
    }

    private fun drainVideoOutput(codec: MediaCodec) {
        while (true) {
            val outputIndex = codec.dequeueOutputBuffer(videoBufferInfo, 0)
            if (outputIndex >= 0) {
                val timestampUs = videoBufferInfo.presentationTimeUs
                codec.releaseOutputBuffer(outputIndex, true)
                decodedFrames += 1
                framesInInterval += 1
                lastDecodedAtMs = SystemClock.elapsedRealtime()
                val clockNow = clock()
                if (clockNow.synced) {
                    val latencyMs = (epochUs() + clockNow.offsetMs * 1000.0 - timestampUs) / 1000.0
                    if (latencyMs in 0.0..5000.0) {
                        latencies.addLast(latencyMs)
                        while (latencies.size > 240) latencies.removeFirst()
                    }
                }
            } else if (outputIndex == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                continue
            } else {
                break
            }
        }
    }

    private fun handleAudioPacket(header: MediaHeader, plaintext: ByteArray) {
        if (header.isAudioConfig) {
            audioQueue.offer(AudioItem.Config(plaintext))
            return
        }
        val frame = audioAssembler.add(header, plaintext) ?: return
        audioQueue.offer(AudioItem.Packet(header.timestampUs, frame))
    }

    private fun feedAudioBuffer(
        codec: MediaCodec,
        data: ByteArray,
        timestampUs: Long,
    ): Boolean {
        var inputIndex = codec.dequeueInputBuffer(10_000)
        var attempts = 0
        while (inputIndex < 0 && attempts < 5) {
            inputIndex = codec.dequeueInputBuffer(10_000)
            attempts++
        }
        if (inputIndex < 0) return false
        val input = codec.getInputBuffer(inputIndex) ?: return false
        input.clear()
        input.put(data)
        codec.queueInputBuffer(inputIndex, 0, data.size, timestampUs, 0)
        return true
    }

    private fun audioLoop() {
        var codec: MediaCodec? = null
        var track: AudioTrack? = null
        var audioPackets = 0L
        val info = MediaCodec.BufferInfo()
        try {
            while (!stopped) {
                val item = try {
                    audioQueue.poll(100, TimeUnit.MILLISECONDS)
                } catch (_: InterruptedException) {
                    break
                }
                if (item is AudioItem.Config && codec == null) {
                    val format = MediaFormat.createAudioFormat(
                        MediaFormat.MIMETYPE_AUDIO_OPUS,
                        offer.audioSampleRate,
                        offer.audioChannels,
                    )
                    format.setByteBuffer("csd-0", ByteBuffer.wrap(item.opusHead))
                    val created = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_AUDIO_OPUS)
                    created.configure(format, null, null, 0)
                    created.start()
                    // C2SoftOpusDec consumes OpusHead, codec delay and seek pre-roll
                    // as its first three input buffers before decoding packets.
                    val preSkipSamples = opusHeadPreSkip(item.opusHead)
                    val delayNs = preSkipSamples * 1_000_000_000L / offer.audioSampleRate
                    val delayBytes = ByteBuffer.allocate(8)
                        .order(java.nio.ByteOrder.LITTLE_ENDIAN)
                        .putLong(delayNs)
                        .array()
                    val seekBytes = ByteBuffer.allocate(8)
                        .order(java.nio.ByteOrder.LITTLE_ENDIAN)
                        .putLong(0L)
                        .array()
                    // CCodec delivers csd-0 (OpusHead) as the first init buffer;
                    // the decoder then expects codec delay and seek pre-roll.
                    feedAudioBuffer(created, delayBytes, 0L)
                    feedAudioBuffer(created, seekBytes, 0L)
                    AppLog.info("audio_decoder_configured")
                    codec = created
                } else if (item is AudioItem.Packet && codec != null) {
                    audioPackets += 1
                    feedAudioBuffer(codec, item.data, audioPackets * 20_000L)
                }
                if (codec == null) continue
                while (true) {
                    val outputIndex = codec.dequeueOutputBuffer(info, 0)
                    if (outputIndex >= 0) {
                        if (info.size > 0) {
                            if (track == null) {
                                track = createAudioTrack(codec.outputFormat)
                            }
                            val outputBuffer = codec.getOutputBuffer(outputIndex)
                            if (outputBuffer != null) {
                                outputBuffer.position(info.offset)
                                outputBuffer.limit(info.offset + info.size)
                                val pcm = ByteArray(info.size)
                                outputBuffer.get(pcm)
                                track.write(pcm, 0, pcm.size)
                            }
                        }
                        codec.releaseOutputBuffer(outputIndex, false)
                    } else if (outputIndex == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                        if (track == null) {
                            track = createAudioTrack(codec.outputFormat)
                        }
                    } else {
                        break
                    }
                }
            }
        } catch (error: Exception) {
            if (!stopped) {
                AppLog.error("audio_decode_error", "error" to error.message)
            }
        } finally {
            runCatching { track?.stop() }
            runCatching { track?.release() }
            runCatching { codec?.stop() }
            runCatching { codec?.release() }
        }
    }

    private fun opusHeadPreSkip(head: ByteArray): Long {
        if (head.size < 12) return 312L
        return (head[10].toLong() and 0xFF) or ((head[11].toLong() and 0xFF) shl 8)
    }

    private fun createAudioTrack(format: MediaFormat): AudioTrack {
        val sampleRate = if (format.containsKey(MediaFormat.KEY_SAMPLE_RATE)) {
            format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
        } else {
            offer.audioSampleRate
        }
        val channels = if (format.containsKey(MediaFormat.KEY_CHANNEL_COUNT)) {
            format.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
        } else {
            offer.audioChannels
        }
        val channelMask = if (channels >= 2) {
            AudioFormat.CHANNEL_OUT_STEREO
        } else {
            AudioFormat.CHANNEL_OUT_MONO
        }
        val encoding = AudioFormat.ENCODING_PCM_16BIT
        val minBuffer = AudioTrack.getMinBufferSize(sampleRate, channelMask, encoding).coerceAtLeast(4096)
        val bufferSize = max(minBuffer, 2 * 3840)
        val audioTrack = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                    .build(),
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setEncoding(encoding)
                    .setSampleRate(sampleRate)
                    .setChannelMask(channelMask)
                    .build(),
            )
            .setBufferSizeInBytes(bufferSize)
            .setTransferMode(AudioTrack.MODE_STREAM)
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
        audioTrack.play()
        AppLog.info("audio_track_started", "sample_rate" to sampleRate, "channels" to channels)
        return audioTrack
    }

    private fun updateStats(now: Long) {
        val elapsedSeconds = (now - lastStatsAtMs).coerceAtLeast(1) / 1000.0
        val fps = (framesInInterval / elapsedSeconds).toInt()
        framesInInterval = 0
        val bitrateKbps = ((bytesInInterval * 8) / elapsedSeconds / 1000.0).toInt()
        bytesInInterval = 0
        val sorted = latencies.sorted()
        val p50 = percentile(sorted, 50.0)
        val p95 = percentile(sorted, 95.0)
        val totalPackets = receivedVideoPackets + lostVideoPackets
        val lossPermille = if (totalPackets > 0) {
            ((lostVideoPackets * 1000) / totalPackets).toInt()
        } else {
            0
        }
        currentStats = MediaStats(
            active = true,
            width = offer.videoWidth,
            height = offer.videoHeight,
            fps = fps,
            e2eP50Ms = p50,
            e2eP95Ms = p95,
            bitrateKbps = bitrateKbps,
            lossPermille = lossPermille,
        )
        onStats(currentStats)
        if (now - lastLogAtMs >= 5_000) {
            lastLogAtMs = now
            AppLog.info(
                "media_stats",
                "fps" to fps,
                "e2e_p50_ms" to p50,
                "e2e_p95_ms" to p95,
                "bitrate_kbps" to bitrateKbps,
                "loss_permille" to lossPermille,
                "decoded_frames" to decodedFrames,
            )
        }
    }

    private fun sendFeedback(now: Long) {
        val clockNow = clock()
        val noVideo = videoCodec == null && now - startedAtMs > 1_500
        val stalled = now - lastDecodedAtMs > 1_200
        val needsKeyframe = noVideo || stalled || currentStats.lossPermille >= 30
        val requestKeyframe = needsKeyframe && now - lastKeyframeRequestAtMs >= 1_000
        if (requestKeyframe) lastKeyframeRequestAtMs = now
        val feedback = MediaFeedback.newBuilder()
            .setRttMs(clockNow.rttMs.toInt().coerceAtLeast(0))
            .setPacketLossPermille(currentStats.lossPermille)
            .setDecodedFps(currentStats.fps)
            .setTargetBitrate(0)
            .setRequestKeyframe(requestKeyframe)
            .build()
        sendEnvelope(ControlEnvelope.newBuilder().setMediaFeedback(feedback).build())
    }

    private fun cleanup() {
        stopped = true
        runCatching { socket?.close() }
        audioThread?.interrupt()
        runCatching { audioThread?.join(500) }
        videoAssembler.clear()
        audioAssembler.clear()
        audioQueue.clear()
        runCatching { videoCodec?.stop() }
        runCatching { videoCodec?.release() }
        videoCodec = null
        videoSps = null
        videoPps = null
    }

    private fun extractCsd(data: ByteArray): Pair<ByteArray?, ByteArray?> {
        val starts = ArrayList<Pair<Int, Int>>()
        var index = 0
        while (index + 3 <= data.size) {
            if (data[index].toInt() == 0 && data[index + 1].toInt() == 0) {
                if (data[index + 2].toInt() == 1) {
                    starts.add(index to 3)
                    index += 3
                    continue
                }
                if (index + 4 <= data.size && data[index + 2].toInt() == 0 && data[index + 3].toInt() == 1) {
                    starts.add(index to 4)
                    index += 4
                    continue
                }
            }
            index++
        }
        var sps: ByteArray? = null
        var pps: ByteArray? = null
        for (startIndex in starts.indices) {
            val start = starts[startIndex].first
            val startLen = starts[startIndex].second
            val end = if (startIndex + 1 < starts.size) starts[startIndex + 1].first else data.size
            if (start + startLen >= data.size) continue
            val type = data[start + startLen].toInt() and 0x1F
            if (type == 7) sps = data.copyOfRange(start, end)
            if (type == 8) pps = data.copyOfRange(start, end)
        }
        return sps to pps
    }

    private fun percentile(sorted: List<Double>, p: Double): Double? {
        if (sorted.isEmpty()) return null
        val index = (ceil(p / 100.0 * sorted.size).toInt().coerceIn(1, sorted.size)) - 1
        return sorted[index]
    }

    private fun epochUs(): Long {
        val now = Instant.now()
        return now.epochSecond * 1_000_000L + now.nano / 1_000L
    }
}
