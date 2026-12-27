package com.phonecam.camera.session

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StartupVideoTest {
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
