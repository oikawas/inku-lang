package app.inku.mobile.audio

import org.junit.Assert.assertArrayEquals
import org.junit.Test

class StereoResamplerTest {
    @Test
    fun chunkBoundariesPreserveSamplesAt44100And96000() {
        val input = FloatArray(8192 * 2 * 3) { index -> (index / 2).toFloat() * if (index % 2 == 0) 1f else -1f }
        for (rate in listOf(44_100, 96_000)) {
            val whole = StereoResampler(rate).convert(input)
            val chunked = StereoResampler(rate)
            val pieces = (0 until 3).map { chunked.convert(input.copyOfRange(it * 8192 * 2, (it + 1) * 8192 * 2)) }
            val combined = FloatArray(pieces.sumOf { it.size })
            var offset = 0
            pieces.forEach { it.copyInto(combined, offset); offset += it.size }
            assertArrayEquals(whole, combined, 0.001f)
        }
    }
}
