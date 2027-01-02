package app.inku.mobile.ui

import app.inku.mobile.llm.ChatGptPlanView
import org.json.JSONObject
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatGptDrawingStatusTest {
    private fun choicePlan(modelChoice: Boolean?) = ChatGptPlanView(
        connection = JSONObject().apply { if (modelChoice != null) put("model_choice", modelChoice) })

    /** The core's `model_choice` (guide; quota allowed the plan; quota not allowed; connected not allowed; not connected). */
    @Test fun modelChoiceIsTheCoresAnswer() {
        assertTrue(chatGptModelChoice(choicePlan(true)))
        assertFalse(chatGptModelChoice(choicePlan(false)))
        assertFalse(chatGptModelChoice(choicePlan(null)))
        assertFalse(chatGptModelChoice(ChatGptPlanView()))
    }
}
