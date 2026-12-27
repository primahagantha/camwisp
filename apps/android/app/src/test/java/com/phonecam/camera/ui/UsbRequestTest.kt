package com.phonecam.camera.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UsbRequestTest {
    private val action = "com.phonecam.camera.action.REQUEST_USB"

    @Test fun onlyExplicitUsbRequestsCanShowThePrompt() {
        assertNull(usbConnectPort(null, 48721))
        assertNull(usbConnectPort("com.phonecam.camera.action.CONNECT_MANUAL", 48721))
        assertEquals(48721, usbConnectPort(action, 48721))
    }

    @Test fun rejectInvalidAndPrivilegedPorts() {
        for (port in listOf(-1, 0, 80, 1023, 65536, Int.MAX_VALUE)) assertNull(usbConnectPort(action, port))
        for (port in listOf(1024, 48791, 65535)) assertEquals(port, usbConnectPort(action, port))
    }
}
