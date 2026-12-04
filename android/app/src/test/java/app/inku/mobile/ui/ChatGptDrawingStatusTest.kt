package app.inku.mobile.ui

import app.inku.mobile.llm.ChatGptPlanView
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// I-738: the status beside a ChatGPT model while drawing (when a failure reaches the connection is the shared `failure scope` rows, in SignInServicesTest).
class ChatGptDrawingStatusTest {
    private val S = InkuStringsJa

    private fun plan(status: String, guide: Boolean = false) =
        ChatGptPlanView(connection = JSONObject().put("status", status).put("guide", guide))

    /** The core's `status` worded as the settings card and the other hosts word it; no state is read by the host. */
    @Test fun drawingStatusIsTheCoresStatus() {
        assertEquals(S.chatGptNotConnected, chatGptDrawingStatus(plan("chatgpt_signed_out"), S))
        assertEquals(S.chatGptNotConnected, chatGptDrawingStatus(plan("chatgpt_signed_out"), S))
        assertEquals(S.chatGptError("chatgpt_quota"), chatGptDrawingStatus(plan("chatgpt_quota"), S))
        assertEquals(S.chatGptError("chatgpt_reauthentication_required"), chatGptDrawingStatus(plan("chatgpt_reauthentication_required"), S))
        assertEquals(S.chatGptScopeRequiredStatus, chatGptDrawingStatus(plan("chatgpt_scope_required"), S))
        assertEquals(S.chatGptExported, chatGptDrawingStatus(plan("chatgpt_exported"), S))
        assertEquals(S.chatGptConnected, chatGptDrawingStatus(plan("chatgpt_connected"), S))
        assertEquals(S.chatGptUsingPlan, chatGptDrawingStatus(plan("chatgpt_connected", guide = true), S))
        // A failure is the status (the core answers its code): one line, not the status and the failure.
        assertEquals(S.chatGptError("chatgpt_transport_timeout"), chatGptDrawingStatus(plan("chatgpt_transport_timeout"), S))
        assertEquals(S.chatGptAccountChanged, chatGptDrawingStatus(plan("chatgpt_account_changed"), S))
    }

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
