package com.phonecam.camera.session

import com.phonecam.camera.camera.ResolvedVideoConfig
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StartupVideoTest {
    @Test fun lagWarningRequiresSustainedEvidenceOnEitherClock() {
        for (bootDomain in listOf(false, true)) {
            val monitor = EncoderLagMonitor()
            fun sample(n: Int, age: Long): Boolean {
                val now = 20_000_000L + n * 100_000L
                val boot = now + 30_000_000L
                return monitor.observe((if (bootDomain) boot else now) - age, now, boot)
            }
            for (i in 0..18) assertFalse(sample(i, 850_000))
            assertFalse(sample(19, 120_000))
            for (i in 20..39) assertFalse(sample(i, 850_000))
            assertTrue(sample(40, 850_000))
            assertFalse(sample(41, 850_000))
        }
    }

    @Test fun pausesAndUnknownClocksDoNotTriggerLagWarning() {
        val monitor = EncoderLagMonitor()
        for (i in 1..60) {
            val now = i * 1_000_000L
            assertFalse(monitor.observe(now - 800_000, now, now))
            assertFalse(monitor.observe(0, now, now))
        }
    }

    @Test fun autoLimitsOnlySoftwareAndNeverExceedsTheRequestedRate() {
        val input = ResolvedVideoConfig(1920, 1080, 60, 8_000_000, false, null)
        val sizes = listOf(1280 to 720, 1920 to 1080)
        val limited = input.forRealtimeEncoder("auto", false, sizes)
        assertTrue(limited.width == 1280 && limited.height == 720 && limited.fps == 30 && limited.substituted)
        assertTrue(input.forRealtimeEncoder("manual", false, sizes) === input)
        assertTrue(input.forRealtimeEncoder("auto", true, sizes) === input)
        assertTrue(input.forRealtimeEncoder("auto", false, emptyList()) === input)
        val slow = input.copy(fps = 15, bitrate = 900000)
        assertTrue(slow.forRealtimeEncoder("auto", false, sizes).let { it.fps == 15 && it.bitrate == 900000 })
        val low = input.copy(width = 854, height = 480)
        assertTrue(low.forRealtimeEncoder("auto", false, sizes) === low)
    }

    private val pending = SessionState(
        phase = SessionState.Phase.CONNECTING,
        requestedResolution = "1920x1080",
        requestedFps = 30,
        requestedBitrate = 4000000,
    )

    @Test fun duplicateStartCanKeepPendingCapture() {
        assertTrue(pending.isDuplicateStartupVideo("1920x1080", 30, 4000000))
        assertTrue(SessionState(phase = SessionState.Phase.CONNECTING).isDuplicateStartupVideo("auto", null, null))
    }

    @Test fun configChangesAndActiveSessionsStillApply() {
        assertFalse(pending.isDuplicateStartupVideo("1280x720", 30, 4000000))
        assertFalse(pending.isDuplicateStartupVideo("1920x1080", null, 4000000))
        assertFalse(pending.isDuplicateStartupVideo("1920x1080", 30, 8000000))
        assertFalse(pending.copy(phase = SessionState.Phase.STREAMING).isDuplicateStartupVideo("1920x1080", 30, 4000000))
    }
}
