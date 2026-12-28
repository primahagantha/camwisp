package com.phonecam.camera.camera

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewfinderStartupTest {
    @Test fun hiddenOrAlreadyAttachedPreviewNeverDelaysCapture() {
        for (time in listOf(0L, 1L, 100L, Long.MAX_VALUE)) {
            assertEquals(0L, CameraController.viewfinderWaitMs(false, false, time))
            assertEquals(0L, CameraController.viewfinderWaitMs(true, true, time))
        }
    }

    @Test fun lateViewfinderCanOnlyDelayTheFirstSessionUntilItsDeadline() {
        for (arrival in 0L..400L) {
            var elapsed = 0L
            for (i in 0..30) {
                val wait = CameraController.viewfinderWaitMs(true, elapsed >= arrival, elapsed)
                if (wait == 0L) break
                assertTrue(wait in 1L..12L)
                elapsed += wait
            }
            assertTrue(elapsed in minOf(arrival, 340L)..minOf(arrival + 11L, 340L))
        }
        assertEquals(0L, CameraController.viewfinderWaitMs(true, false, Long.MAX_VALUE))
    }
}
