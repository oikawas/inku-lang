package app.inku.mobile.data

import app.inku.mobile.BuildConfig
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class RenderDeviceTest {
    // 2026-12-07: a saved work records this device and the build that saved it,
    // over whatever its drawing carried (a child never keeps its parent's).
    @Test fun savedMetadataCarriesThisDeviceAndBuild() {
        val carried = JSONObject().put("render_platform", "server").put("render_build_number", "1597").put("ui_lang", "ja")
        val saved = withRenderDevice(carried)
        assertEquals("android", saved.getString("render_platform"))
        assertEquals(BuildConfig.BUILD_NUMBER.toString(), saved.getString("render_build_number"))
        assertEquals("ja", saved.getString("ui_lang"))
        assertEquals("148533", withRenderDevice(JSONObject(), 148533).getString("render_build_number"))
    }
}
