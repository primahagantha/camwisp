package com.phonecam.camera.ui

import com.phonecam.camera.ui.components.PreviewGeometry
import com.phonecam.camera.ui.components.PreviewGeometryCache
import com.phonecam.camera.ui.components.PreviewScaleMode
import org.junit.Assert.assertEquals
import org.junit.Test

class PreviewGeometryCacheTest {
    private val cache = PreviewGeometryCache()
    private val base = PreviewGeometry(1280, 720, 90, 0, false, PreviewScaleMode.FitCenter)
    private val sizes = mutableListOf<Pair<Int, Int>>()
    private var transforms = 0

    private fun apply(p: PreviewGeometry = base, w: Int = 720, h: Int = 1280) {
        cache.update(p, w, h, { x, y -> sizes.add(x to y) }, { transforms++ })
    }

    @Test fun repeatedStatsNeverReconfigureTheTexture() {
        repeat(600) { apply(base.copy()) }
        assertEquals(listOf(1280 to 720), sizes)
        assertEquals(1, transforms)
    }

    @Test fun layoutAndRotationOnlyChangeTheTransform() {
        apply()
        apply(w = 540)
        apply(base.copy(displayRotationDegrees = 90))
        apply(base.copy(mirror = true))
        apply(base.copy(scaleMode = PreviewScaleMode.CenterCrop))
        assertEquals(1, sizes.size)
        assertEquals(5, transforms)
    }

    @Test fun recreatedTextureAndNewResolutionEachRequireConfiguration() {
        apply(w = 0)
        apply(h = 0)
        assertEquals(0, transforms)
        apply()
        cache.invalidate()
        apply()
        apply(base.copy(streamWidth = 1920, streamHeight = 1080))
        assertEquals(listOf(1280 to 720, 1280 to 720, 1920 to 1080), sizes)
        assertEquals(3, transforms)
    }
}
