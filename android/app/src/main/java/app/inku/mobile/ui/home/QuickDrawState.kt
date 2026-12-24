package app.inku.mobile.ui.home

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import app.inku.mobile.MainActivity
import app.inku.mobile.R
import app.inku.mobile.pipeline.RunProgress
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.hasDescription
import app.inku.mobile.ui.isDescriptionSpace
import app.inku.mobile.ui.normalizeBatchText
import app.inku.mobile.ui.trimDescription
import app.inku.mobile.ui.i18n.InkuStrings

internal sealed interface QuickDrawBarState {
    data object Ready : QuickDrawBarState
    data object Running : QuickDrawBarState
    data object NeedsReview : QuickDrawBarState
    data object HasCandidates : QuickDrawBarState
    data class ModelUnavailable(val reason: String, val destination: SettingsPane) : QuickDrawBarState
    data class Failed(val message: String) : QuickDrawBarState
}

internal fun resolveQuickDrawBarState(
    state: InkuUiState,
    modelValidationError: String?,
): QuickDrawBarState = when {
    state.isRunning -> QuickDrawBarState.Running
    state.pipelineView?.patchProposal != null || state.quickDrawNeedsReview -> QuickDrawBarState.NeedsReview
    state.refinementCandidates.isNotEmpty() -> QuickDrawBarState.HasCandidates
    modelValidationError != null -> {
        val destination = if (state.selectedModelId.startsWith("chatgpt:")) {
            SettingsPane.ChatGpt
        } else {
            SettingsPane.Models
        }
        QuickDrawBarState.ModelUnavailable(modelValidationError, destination)
    }
    state.quickDrawFailure != null -> QuickDrawBarState.Failed(state.quickDrawFailure)
    else -> QuickDrawBarState.Ready
}

internal data class DescriptionMeter(
    val characters: Int,
    val lines: Int,
)

internal fun countDescriptionMeter(text: String): DescriptionMeter {
    val trimmed = trimDescription(text)
    if (trimmed.isEmpty()) return DescriptionMeter(0, 0)
    val characters = trimmed.codePoints().filter { it > 0xffff || !isDescriptionSpace(it.toChar()) }.count().toInt()
    val lines = normalizeBatchText(trimmed).split('\n').count(::hasDescription)
    return DescriptionMeter(characters = characters, lines = lines)
}

/** Maps current pipeline progress to the 4 principle steps: 0=記述, 1=指示書, 2=楽譜, 3=画. */
internal fun resolveWaitPrincipleStep(progress: RunProgress?): Int {
    if (progress == null) return 0
    val current = progress.current
    if (current != null) {
        if (current.kind == "local") {
            return when (current.action) {
                "commit_visible_normalized_ddl", "save" -> 3
                else -> 2
            }
        }
        return when (current.action) {
            "read_description", "compose_description", "generate_sketch", "read_composition",
            "select_description_catalog", "choose_colors", "choose_laws",
            -> 0
            "write_description_ddl", "review_description_ddl", "generate_normalized_ddl",
            "complete_visible_ddl_holes",
            -> 1
            else -> 1
        }
    }
    val actions = progress.finished.map { it.action }.toSet()
    return when {
        actions.any { it in setOf("write_description_ddl", "review_description_ddl", "generate_normalized_ddl", "complete_visible_ddl_holes") } -> 2
        actions.isNotEmpty() -> 1
        else -> 0
    }
}

internal object DrawingNotificationHelper {
    private const val CHANNEL_ID = "inku_drawing_complete"
    private const val NOTIFICATION_ID = 4101

    /** With [workId], a press opens that work and each work keeps its own notification. */
    fun notifyDrawingCompleted(context: Context, title: String, body: String, workId: String? = null) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
            if (!granted) return
        }
        runCatching {
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val channel = NotificationChannel(
                    CHANNEL_ID,
                    title,
                    NotificationManager.IMPORTANCE_DEFAULT,
                )
                manager.createNotificationChannel(channel)
            }
            val launchIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                workId?.let { putExtra(MainActivity.EXTRA_WORK_ID, it) }
            }
            val pendingIntent = PendingIntent.getActivity(
                context,
                // An intent's extras do not tell two pending intents apart.
                workId?.hashCode() ?: 0,
                launchIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val notification = NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(title)
                .setContentText(body)
                .setAutoCancel(true)
                .setContentIntent(pendingIntent)
                .build()
            NotificationManagerCompat.from(context).notify(workId, NOTIFICATION_ID, notification)
        }
    }
}

internal fun quickDrawStatusGuide(state: QuickDrawBarState, prompt: String, strings: InkuStrings): String = when (state) {
    QuickDrawBarState.Ready -> prompt.ifBlank { strings.homeDrawPlaceholder }
    QuickDrawBarState.Running -> strings.drawing
    QuickDrawBarState.NeedsReview -> strings.quickDrawNeedsReviewGuide
    QuickDrawBarState.HasCandidates -> strings.quickDrawHasCandidatesGuide
    is QuickDrawBarState.ModelUnavailable -> state.reason
    is QuickDrawBarState.Failed -> strings.quickDrawFailedGuide
}
