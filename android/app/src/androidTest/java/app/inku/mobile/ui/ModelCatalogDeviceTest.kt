package app.inku.mobile.ui

import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import app.inku.mobile.data.ModelCatalog
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ModelCatalogDeviceTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    @Test fun eachLabelUsesItsOwnPublishabilityColor() {
        val catalog = ModelCatalog.load(rule.activity)
        val models = listOf(
            catalog.classify(JSONObject().put("id", "mixed").put("labels", JSONArray(listOf("subscription", "eol")))),
            catalog.classify(JSONObject().put("id", "muted").put("labels", JSONArray(listOf("subscription")))),
            // A measured row is a primary-colour badge, an unmeasured one a muted dashed badge (2026-12-05).
            catalog.classify(JSONObject().put("id", "silent").put("recommendation_llm", 3)),
            catalog.classify(JSONObject().put("id", "bare")),
        )
        val scheme = lightColorScheme()
        val expectedByLabel = mapOf("subscription" to scheme.secondary, "eol" to scheme.error,
            "measured" to scheme.primary, "unmeasured" to scheme.onSurfaceVariant)
        rule.setContent { MaterialTheme(colorScheme = scheme) { Column {
            models.forEach { ModelCatalogDetails(it, InkuStringsJa) }
        } } }
        assertEquals(listOf("subscription", "unmeasured", "eol"), models[0].labels.map { it.id })
        assertEquals(listOf("subscription", "unmeasured"), models[1].labels.map { it.id })
        models.forEach { model ->
            model.labels.forEach { label ->
                val results = mutableListOf<TextLayoutResult>()
                rule.onNode(hasText(label.ja) and hasAnyAncestor(hasTestTag("CatalogDetails:${model.id}")), useUnmergedTree = true)
                    .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { action -> assertTrue(action(results)) }
                assertEquals("${model.id}/${label.id}", expectedByLabel.getValue(label.id), results.single().layoutInput.style.color)
            }
        }
    }
}
