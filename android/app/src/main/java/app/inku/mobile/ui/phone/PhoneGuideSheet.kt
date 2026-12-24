package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.DrawDefaultModelPickerSheet
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.i18n.PhoneGuideStrings
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.modelLabelFor
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneHomeTokens
import kotlinx.coroutines.launch

/** One sentence for a step: what is true now, or what is missing. */
internal fun PhoneDrawGuide.sentence(step: PhoneDrawGuide.Step, strings: PhoneGuideStrings): String {
    val model = facts.modelName
    val service = facts.providerName
    val camera = purpose.isImageBased
    return when (step.kind) {
        PhoneDrawGuide.Kind.Chosen -> if (step.done) strings.chosen else strings.chosenMissing
        PhoneDrawGuide.Kind.Connection -> if (step.done) strings.connection(service) else strings.connectionMissing(model)
        PhoneDrawGuide.Kind.Key -> if (step.done) strings.key(service) else strings.keyMissing(model)
        PhoneDrawGuide.Kind.SignIn -> if (step.done) strings.signIn else strings.signInMissing
        PhoneDrawGuide.Kind.Model -> when {
            facts.chatGpt -> if (step.done) strings.published else strings.publishedMissing(model)
            camera -> if (step.done) strings.inImageModels(service) else strings.inImageModelsMissing(model, service)
            else -> if (step.done) strings.inWordsModels(service) else strings.inWordsModelsMissing(model, service)
        }
        PhoneDrawGuide.Kind.Download -> if (step.done) strings.downloaded else strings.downloadMissing(model)
    }
}

/** Where to make an API key, for the built-in connections only. */
internal fun phoneKeyPage(modelId: String): String? = when (modelId.substringBefore(':')) {
    "openai" -> "platform.openai.com/api-keys"
    "anthropic" -> "console.anthropic.com"
    "gemini" -> "aistudio.google.com/apikey"
    "nvidia" -> "build.nvidia.com"
    "ollama-cloud" -> "ollama.com/settings/keys"
    else -> null
}

/** 「描く準備」: the model a purpose draws with, each thing it needs, and the nearest way to draw (Swift `PhoneDrawGuideView`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneGuideSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, purpose: DrawDefaultPurpose) {
    val strings = phoneHomeStrings(state.uiLanguage).guide
    // The core is asked again only when something it answers from has changed.
    val (guide, shortcut) = remember(purpose, state.drawDefaults, state.providerSettings, state.modelAssets, state.modelPurposes,
        state.modelCatalogObservations, state.providerModelCandidates, state.chatGptPlan, state.uiLanguage) {
        phoneDrawGuide(state, purpose).let { it to phoneGuideShortcut(state, it) }
    }
    var choosing by remember { mutableStateOf(false) }
    var working by remember { mutableStateOf(false) }
    var changed by remember { mutableStateOf<String?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }

    fun choose(id: String) {
        val now = session.ui.value
        viewModel.updateDrawDefault(purpose, now.drawDefaults.forPurpose(purpose).copy(modelId = id))
        changed = strings.changed(modelLabelFor(now, id))
    }
    fun use(one: PhoneGuideShortcut) {
        working = true
        changed = null
        problem = null
        val doors = PhoneGuideDoors(
            fetch = { viewModel.fetchProviderModels("chatgpt") },
            publish = { viewModel.publishChatGptModels(it.session, it.models, it.purposes) },
            choose = ::choose,
            clearMessage = session::clearNotices,
        )
        // In the session's scope: a model being published is still chosen after this window closes.
        session.scope.launch {
            try { problem = usePhoneGuideShortcut(session.ui, purpose, one, doors, strings.publishFailed) } finally { working = false }
        }
    }
    fun settings(pane: SettingsPane) {
        session.navigation.closeSheet()
        session.navigation.open(PhoneRoute.Settings(pane))
    }

    ModalBottomSheet(onDismissRequest = session.navigation::closeSheet, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = PhoneHomeTokens.sheetInset)
                .padding(bottom = PhoneHomeTokens.sectionGap).testTag("PhoneSheet:Guide"),
            Arrangement.spacedBy(PhoneHomeTokens.sectionGap),
        ) {
            Text(strings.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            Head(session, guide, strings, changed, problem, enabled = !state.isRunning)
            shortcut?.let { one ->
                Section(strings.drawNow) {
                    Text(one.name, style = MaterialTheme.typography.bodyLarge)
                    Text(when (one) {
                        is PhoneGuideShortcut.Ready -> strings.usable
                        is PhoneGuideShortcut.Publishes -> strings.publishes
                        PhoneGuideShortcut.Fetches -> strings.fetches
                    }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(PhoneHomeTokens.rowInset)) {
                        Button({ use(one) }, Modifier.sizeIn(minHeight = PhoneHomeTokens.touch), enabled = !working && !state.isRunning) { Text(strings.drawWithThis) }
                        if (working) CircularProgressIndicator(Modifier.size(PhoneHomeTokens.icon))
                    }
                }
            }
            Section(if (purpose.isImageBased) strings.currentImageModel else strings.currentModel) {
                Text(guide.facts.modelName.ifBlank { strings.notChosen }, style = MaterialTheme.typography.bodyLarge)
                guide.steps.forEach { step ->
                    StepRow(guide.sentence(step, strings), step.done)
                    if (step == guide.problem) Fix(step.kind, guide, strings, onChoose = { choosing = true }, onSettings = ::settings)
                }
            }
            Column {
                TextButton({ choosing = true }) { Text(strings.otherModel) }
                TextButton({ settings(SettingsPane.Models) }) { Text(strings.allModels) }
            }
        }
    }
    if (choosing) {
        DrawDefaultModelPickerSheet(state, if (purpose.isImageBased) "vision" else "llm", guide.facts.modelId,
            onConfirm = { id ->
                choosing = false
                problem = null
                choose(id)
            }, onDismiss = { choosing = false })
    }
}

@Composable
private fun Head(session: PhoneSession, guide: PhoneDrawGuide, strings: PhoneGuideStrings, changed: String?, problem: String?, enabled: Boolean) {
    val drawing by session.drawing.state.collectAsState()
    val colors = LocalInkuColors.current
    val wide = Modifier.fillMaxWidth().sizeIn(minHeight = PhoneHomeTokens.touch)
    Column(verticalArrangement = Arrangement.spacedBy(PhoneHomeTokens.rowInset)) {
        Text(if (guide.ready) strings.ready else strings.notReady, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            color = if (guide.ready) colors.statusReady else colors.statusFailed, style = MaterialTheme.typography.titleSmall)
        guide.problem?.let { Text(guide.sentence(it, strings), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        changed?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        problem?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error) }
        if (!guide.ready) return@Column
        if (!guide.purpose.isImageBased) {
            Button({ session.navigation.openSheet(PhoneSheet.Make) }, wide, enabled) { Text(strings.writeWords) }
            return@Column
        }
        // The guide also opens for a photo already taken: it is drawn, not taken again.
        val photo = drawing.undrawnPhoto
        if (photo != null) Button({
            session.navigation.closeSheet()
            session.drawing.draw(photo)
        }, wide, enabled) { Text(strings.drawPhoto) }
        if (photo == null) Button(session::startPhoto, wide, enabled) { Text(strings.takePhoto) }
        else OutlinedButton(session::startPhoto, wide, enabled) { Text(strings.takePhoto) }
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(PhoneHomeTokens.rowInset)) {
        Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        content()
    }
}

/** The mark is for the eye; the sentence itself says whether the thing is there. */
@Composable
private fun StepRow(text: String, done: Boolean) {
    val colors = LocalInkuColors.current
    Row {
        Text(if (done) "✓" else "×", Modifier.width(PhoneHomeTokens.markWidth).clearAndSetSemantics {},
            color = if (done) colors.statusReady else colors.statusFailed, style = MaterialTheme.typography.bodyMedium)
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
    }
}

/** The way to settle the first step not done. */
@Composable
private fun Fix(kind: PhoneDrawGuide.Kind, guide: PhoneDrawGuide, strings: PhoneGuideStrings, onChoose: () -> Unit, onSettings: (SettingsPane) -> Unit) {
    val text = when (kind) {
        PhoneDrawGuide.Kind.Chosen, PhoneDrawGuide.Kind.Model -> strings.otherModel
        PhoneDrawGuide.Kind.Connection -> strings.openConnection
        PhoneDrawGuide.Kind.Key -> strings.enterKey(guide.facts.providerName)
        PhoneDrawGuide.Kind.SignIn -> strings.openSignIn
        PhoneDrawGuide.Kind.Download -> strings.openDownload
    }
    val chooses = kind == PhoneDrawGuide.Kind.Chosen || kind == PhoneDrawGuide.Kind.Model
    Column(Modifier.padding(start = PhoneHomeTokens.markWidth)) {
        OutlinedButton({ if (chooses) onChoose() else onSettings(kind.pane) }, Modifier.sizeIn(minHeight = PhoneHomeTokens.touch)) { Text(text) }
        if (kind == PhoneDrawGuide.Kind.Key) phoneKeyPage(guide.facts.modelId)?.let {
            Text(strings.keyPage(it), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}
