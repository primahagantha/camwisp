package com.phonecam.camera.session

import com.phonecam.camera.camera.ResolvedVideoConfig
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StartupVideoTest {
    @Test fun supersededAndStoppedSelectionsCannotReopenCamera() {
        val changes = LiveSelections()
        val first = changes.offer(lens = "back")
        val next = changes.offer(lens = "front")
        assertTrue(changes.take(first) == null)
        changes.clear()
        assertTrue(changes.take(next) == null)
    }

    @Test fun rapidMixedChangesKeepOnlyFinalLensAndFormat() {
        val changes = LiveSelections()
        val state = SessionState()
        assertTrue(changes.canApplyLive(state, "auto", null))
        val finalVideo = VideoSelection("1280x720", 30, 4000000)
        repeat(100) {
            changes.offer(video = VideoSelection("640x480", 24, 2000000))
            changes.offer(lens = "back")
            changes.offer(video = finalVideo)
        }
        assertFalse(changes.canApplyLive(state, "auto", null))
        val ticket = changes.offer(lens = "front")
        assertTrue(changes.take(ticket) == LiveSelection("front", finalVideo))
        assertTrue(changes.take(ticket) == null)
        assertTrue(changes.canApplyLive(state, "auto", null))
    }

    @Test fun codecHeadersAreNotEvidenceOfCameraProgress() {
        val frame = com.phonecam.camera.camera.EncodedFrame(
            java.nio.ByteBuffer.allocate(8), 0, 8, 42L, true, true,
        )
        assertFalse(frame.isVideoSample)
        frame.isCodecConfig = false
        assertTrue(frame.isVideoSample)
        frame.isKeyframe = false
        assertTrue(frame.isVideoSample)
        frame.length = 0
        assertFalse(frame.isVideoSample)
        val combined = byteArrayOf(0, 0, 0, 1, 0x67, 0x42, 0, 0x1E, 0, 0, 0, 1, 0x65, 0x88.toByte())
        val withIdr = com.phonecam.camera.camera.EncodedFrame(
            java.nio.ByteBuffer.wrap(combined), 0, combined.size, 43L, true, true,
        )
        assertTrue(withIdr.isVideoSample)

        val data = withIdr.buffer
        for (sawKeyframe in listOf(false, true)) {
            assertFalse(com.phonecam.camera.camera.H264Encoder.isEncodedKeyframe(
                data, 0, 8, isCodecConfig = true, codecKeyframe = true, sawKeyframe = sawKeyframe,
            ))
            assertTrue(com.phonecam.camera.camera.H264Encoder.isEncodedKeyframe(
                data, 0, combined.size, isCodecConfig = true, codecKeyframe = false, sawKeyframe = sawKeyframe,
            ))
        }
    }

    @Test fun lastBurstTapCanCancelAnUnnecessarySecondClose() {
        val q = PendingLensSelection()
        q.begin(1, "front")
        assertFalse(q.beginSettlement(1)) // one normal switch incurs no delay
        q.defer(1, "back")
        assertTrue(q.beginSettlement(1))
        assertFalse(q.pending(1)) // open timeout no longer applies
        assertFalse(q.beginSettlement(1))
        assertTrue(q.defer(1, "front"))
        assertTrue(q.finish(1) == null)
        q.begin(2, "back")
        q.defer(2, "front")
        assertTrue(q.beginSettlement(2))
        q.defer(2, "wide")
        assertTrue(q.finish(2) == "wide")
        q.begin(3, "back")
        assertTrue(q.pending(3))
        assertFalse(q.beginSettlement(2))
    }

    @Test fun staleOpenTimeoutCannotRestartAnAlreadyConfiguredLens() {
        val q = PendingLensSelection()
        q.begin(4, "back")
        assertTrue(q.pending(4))
        assertFalse(q.pending(3))
        assertTrue(q.finish(4) == null)
        assertFalse(q.pending(4))
        q.begin(5, "front")
        assertFalse(q.pending(4))
        assertTrue(q.pending(5))
    }

    @Test fun softwareAutoKeepsSensorAspectAndDoesNotUpscale() {
        val source = ResolvedVideoConfig(1600, 1200, 30, 5_000_000, false, null)
        val sizes = listOf(1280 to 720, 960 to 720, 640 to 480)
        val choice = source.forRealtimeEncoder("auto", false, sizes)
        assertTrue(choice.width == 960 && choice.height == 720)
        val tall = source.copy(width = 1200, height = 900)
        assertTrue(tall.forRealtimeEncoder("auto", false, sizes).width == 960)
        val wide = source.copy(width = 1920, height = 800)
        assertTrue(wide.forRealtimeEncoder("auto", false, sizes) === wide)
        val small = source.copy(width = 960, height = 720, fps = 60)
        val capped = small.forRealtimeEncoder("auto", false, sizes)
        assertTrue(capped.width == 960 && capped.height == 720 && capped.fps == 30)
        assertTrue(small.forRealtimeEncoder("manual", false, sizes) === small)
    }

    @Test fun autoCanUseAnAdvertisedSmallerModeWhenHdIsMissing() {
        val input = ResolvedVideoConfig(1920, 1080, 60, 8_000_000, false, null)
        val sizes = listOf(640 to 480, 854 to 480, 960 to 540, 1920 to 1080)
        val result = input.forRealtimeEncoder("auto", false, sizes)
        assertTrue(result.width == 960 && result.height == 540 && result.fps == 30)
        assertTrue(result.bitrate <= input.bitrate && result.substituted)
        assertTrue(input.forRealtimeEncoder("manual", false, sizes) === input)
        assertTrue(input.forRealtimeEncoder("auto", true, sizes) === input)
        assertTrue(input.forRealtimeEncoder("auto", false, listOf(640 to 480)) === input)
        assertTrue(input.forRealtimeEncoder("auto", false, listOf(854 to 480)).width == 854)
    }

    @Test fun switchingKeepsOnlyTheFinalRequestForTheActiveSession() {
        val queue = PendingLensSelection()
        assertFalse(queue.defer(1L, "front"))
        for (length in 1..100) {
            val ticket = length.toLong()
            queue.begin(ticket, "back")
            repeat(length) { assertTrue(queue.defer(ticket, if (it % 2 == 0) "front" else "back")) }
            assertFalse(queue.defer(ticket + 1, "other"))
            assertTrue(queue.finish(ticket - 1) == null)
            assertTrue(queue.finish(ticket) == if (length % 2 == 0) null else "front")
            assertTrue(queue.finish(ticket) == null)
            assertFalse(queue.defer(ticket, "front"))
        }
    }

    @Test fun staleHandoffCannotOverrideANewerLensOrReconnect() {
        val queue = PendingLensSelection()
        queue.begin(1, "front")
        assertTrue(queue.defer(1, "wide"))
        queue.begin(3, "back")
        assertTrue(queue.finish(1) == null)
        assertTrue(queue.defer(3, "tele"))
        assertTrue(queue.finish(3) == "tele")
    }

    @Test fun creatingViewfinderDoesNotClaimStreamingOrStartItDuringPairing() {
        val waiting = SessionState(phase = SessionState.Phase.CONNECTING)
        assertFalse(waiting.showCapturePreview)
        val opening = waiting.copy(preparingCapture = true)
        assertTrue(opening.showCapturePreview)
        assertFalse(opening.isStreaming)
        assertTrue(opening.copy(phase = SessionState.Phase.STREAMING).showCapturePreview)
        assertFalse(opening.afterStreamStopped(true).showCapturePreview)
        assertFalse(opening.failed("test").showCapturePreview)
    }

    @Test fun handoffNeedsAnExactCommonCameraMode() {
        val sizes = listOf(1280 to 720)
        val rates = mapOf("1280x720" to 60)
        assertTrue(canReuseEncoder(1280, 720, 30, sizes, rates))
        assertFalse(canReuseEncoder(1280, 720, 60, sizes, rates))
        assertFalse(canReuseEncoder(1280, 720, 30, emptyList(), rates))
        assertFalse(canReuseEncoder(1280, 720, 30, sizes, mapOf("1280x720" to 24)))
        assertFalse(canReuseEncoder(1280, 720, 30, sizes, emptyMap()))
    }

    @Test fun phoneTurnHasHysteresisAcrossEveryDiagonalAndWrap() {
        for (previous in listOf(0, 90, 180, 270)) {
            assertTrue(physicalTurnFromDisplay(physicalTurnFromDisplay(previous)) == previous)
            for (direction in listOf(-1, 1)) {
                fun sample(delta: Int) = (previous + direction * delta + 360) % 360
                for (delta in 0..54) assertTrue(stableOrientation(sample(delta), previous) == previous)
                assertTrue(stableOrientation(sample(55), previous) == sample(90))
                assertTrue(stableOrientation(sample(45), sample(90)) == sample(90))
            }
        }
        assertTrue(stableOrientation(-1, 90) == null)
        assertTrue(stableOrientation(360, 90) == null)
    }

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
