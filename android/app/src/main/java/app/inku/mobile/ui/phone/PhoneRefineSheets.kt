package app.inku.mobile.ui.phone

import android.util.Log
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import app.inku.mobile.data.refinement.ComparisonPlanner
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.pipeline.CompositionTheses
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.hasDescription
import app.inku.mobile.ui.home.countDescriptionMeter
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneRefineStrings
import app.inku.mobile.ui.i18n.phoneRefineStrings
import app.inku.mobile.ui.modelLabelFor
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.sourceTextOf
import app.inku.mobile.ui.theme.PhoneRefineTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

// --- Composition --------------------------------------------------------------

/** A form or a law to choose, in the core's words. */
internal data class PhoneCompositionOption(val id: String, val name: String, val note: String)

/** The core's table in its order; [laws] are the ones that can lead a picture. */
internal class PhoneCompositionOptions(namesJson: String, language: String) {
    private val tables = JSONObject(namesJson)
    val forms = options("forms", "id", "description", language) { true }
    val laws = options("laws", "code", "summary", language) { it.optBoolean("main") }

    private fun options(table: String, key: String, note: String, language: String, chosen: (JSONObject) -> Boolean): List<PhoneCompositionOption> {
        val rows = tables.getJSONArray(table)
        return (0 until rows.length()).map(rows::getJSONObject).filter(chosen)
            .map { PhoneCompositionOption(it.getString(key), it.getJSONObject("name").getString(language), it.getJSONObject(note).getString(language)) }
    }
}

private enum class Change { Form, MainLaw, Thesis }

/** Changes the form, the main law or the thesis, and draws one or four (Swift `PhoneCompositionSheet`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneCompositionSheet(session: PhoneSession, state: InkuUiState, choice: PhoneRefineChoice) {
    val strings = phoneRefineStrings(state.uiLanguage)
    val language = state.uiLanguage.code
    val options = remember(language) { PhoneCompositionOptions(NativePipelineBridge.compositionNames(), language) }
    var now by remember { mutableStateOf<PhoneComposition?>(null) }
    var change by remember { mutableStateOf(Change.Form) }
    // Null until pressed: the window opens on the work's own, once that is read.
    var pickedForm by remember { mutableStateOf<String?>(null) }
    var pickedLaw by remember { mutableStateOf<String?>(null) }
    var proposes by remember { mutableStateOf(false) }
    var written by remember { mutableStateOf("") }
    var refused by remember { mutableStateOf<String?>(null) }
    val form = pickedForm ?: now?.form?.takeIf { id -> options.forms.any { it.id == id } } ?: FIRST_FORM
    val law = pickedLaw ?: now?.mainLaw?.takeIf { code -> options.laws.any { it.id == code } } ?: FIRST_LAW
    val model = rememberRefineModel(state, onDeviceToo = false)
    LaunchedEffect(choice.work.id) {
        now = try {
            withContext(Dispatchers.IO) { session.refiner.composition(choice.work.id) }
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            // Without the record the window still draws; it only cannot say what the work has now.
            Log.w("PhoneCompositionSheet", "the composition could not be read", error)
            PhoneComposition(null, null, recorded = true, canPropose = false)
        }
    }
    val chosen = when (change) {
        Change.Form -> PhoneCompositionChange.Form(form)
        Change.MainLaw -> PhoneCompositionChange.MainLaw(law)
        Change.Thesis -> if (proposes) PhoneCompositionChange.ProposedTheses else PhoneCompositionChange.WrittenThesis(written)
    }

    val ready = now != null && model.id != null && !state.isRunning

    fun draw(count: Int) {
        val begun = session.seriesRun.startComposition(session.refiner, choice.work.id, choice.seriesKey, chosen, count, model.id ?: return,
            session.ui.value.drawDefaults.describe.placement, PhoneCompositionNames(NativePipelineBridge.compositionNames(), language))
        if (begun) choice.close() else refused = strings.anotherRun
    }

    PhoneRefineFrame(strings.compositionTitle, "Composition", strings, choice.close, refused ?: strings.anotherRun.takeIf { state.isRunning },
        buttons = {
            PhoneRefineButton(strings.drawOne, ready && chosen.allows(1), "DrawOne") { draw(1) }
            PhoneRefineButton(strings.drawFour, ready && chosen.allows(CompositionTheses.COUNT), "DrawFour") { draw(CompositionTheses.COUNT) }
        }) {
        if (now?.recorded == false) Note(strings.switchesComposition)
        SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().semantics { contentDescription = strings.whatToChange }) {
            val names = listOf(Change.Form to strings.form, Change.MainLaw to strings.mainLaw, Change.Thesis to strings.thesis)
            names.forEachIndexed { index, (value, name) ->
                SegmentedButton(change == value, { change = value }, SegmentedButtonDefaults.itemShape(index, names.size), icon = {}) { Text(name) }
            }
        }
        model.Row(strings) { refused = null }
        Column(Modifier.selectableGroup()) {
            when (change) {
                Change.Form -> options.forms.forEach { one ->
                    PhoneChoiceRow(named(one, now?.form, strings.currentForm), one.note, one.id == form, { pickedForm = one.id }, figure = one.id)
                }
                Change.MainLaw -> options.laws.forEach { one ->
                    PhoneChoiceRow(named(one, now?.mainLaw, strings.currentLaw), one.note, one.id == law, { pickedLaw = one.id }, figure = one.id)
                }
                Change.Thesis -> Theses(strings, proposes, now?.canPropose == true, written, { proposes = it }, { written = it })
            }
        }
    }
}

private const val FIRST_FORM = "one_corner"
private const val FIRST_LAW = "B1"

private fun named(option: PhoneCompositionOption, now: String?, mark: String) = if (option.id == now) "${option.name} ($mark)" else option.name

@Composable
private fun Theses(strings: PhoneRefineStrings, proposes: Boolean, canPropose: Boolean, written: String, onProposes: (Boolean) -> Unit, onWritten: (String) -> Unit) {
    PhoneChoiceRow(strings.writeThesis, strings.writeThesisNote, !proposes, { onProposes(false) })
    if (!proposes) PhoneRefineField(written, strings.writeThesis, MaterialTheme.typography.bodyLarge, PhoneRefineTokens.thesisHeight,
        Modifier.testTag("PhoneRefine:Thesis"), limit = { phoneFirstCharacters(it, PHONE_THESIS_LENGTH) }, onText = onWritten)
    PhoneChoiceRow(strings.proposeTheses, if (canPropose) strings.proposeThesesNote else strings.proposeUnavailable, proposes, { onProposes(true) }, enabled = canPropose)
}

// --- Words --------------------------------------------------------------------

/** Edits the words and draws them, saved as any drawing is (Swift `PhoneWordsSheet`). */
@Composable
internal fun PhoneEditWordsSheet(session: PhoneSession, state: InkuUiState, choice: PhoneRefineChoice) {
    val strings = phoneRefineStrings(state.uiLanguage)
    val words = remember(choice.work.id) { sourceTextOf(choice.work) }
    var text by remember(choice.work.id) { mutableStateOf(words) }
    var refused by remember { mutableStateOf<String?>(null) }
    val review by session.review.state.collectAsState()
    val model = rememberRefineModel(state, onDeviceToo = true)
    val focus = remember { FocusRequester() }
    val waits = when {
        review != null -> strings.reviewFirst
        state.isRunning -> strings.anotherRun
        else -> null
    }

    PhoneRefineFrame(strings.wordsTitle, "Words", strings, choice.close, waits ?: refused, buttons = {
        PhoneRefineButton(strings.draw, waits == null && hasDescription(text) && model.id != null, "Draw") {
            val modelId = model.id ?: return@PhoneRefineButton
            val begun = session.seriesRun.startWords(session.refiner, choice.work.id, choice.seriesKey, text, phoneWordsRequest(session.ui.value, text, modelId))
            if (begun) choice.close() else refused = if (session.review.state.value != null) strings.reviewFirst else strings.anotherRun
        }
    }) {
        PhoneRefineField(words, strings.description, MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Serif,
            fontSize = PhoneRefineTokens.words.scaled(), lineHeight = PhoneRefineTokens.wordsLine.scaled()), PhoneRefineTokens.wordsHeight,
            Modifier.focusRequester(focus).testTag("PhoneRefine:Words")) { text = it }
        val meter = remember(text) { countDescriptionMeter(text) }
        Text(LocalStrings.current.quickDrawMeter(meter.characters, meter.lines), Modifier.align(Alignment.End).clearAndSetSemantics {},
            style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        model.Row(strings) { refused = null }
        LaunchedEffect(Unit) { focus.requestFocus() }
    }
}

// --- Models -------------------------------------------------------------------

/** What the last window drew with, offered again. */
private const val COMPARED_MODELS_SETTING = "phone_refine_models"

/** The choice after a press on [id]: never the work's own model, never more than fit one press. */
internal fun phoneModelChoice(chosen: List<String>, id: String, own: Set<String>): List<String> = when {
    id in chosen -> chosen - id
    id in own || chosen.size >= PHONE_MODELS_AT_ONCE -> chosen
    else -> chosen + id
}

/** A kept choice that cannot be seen now is not drawn with. */
internal fun phoneKeptModels(saved: String?, offered: Set<String>, own: Set<String>): List<String> {
    val rows = runCatching { JSONArray(saved.orEmpty()) }.getOrNull() ?: return emptyList()
    return (0 until rows.length()).mapNotNull { rows.opt(it) as? String }.filter { it in offered }.fold(emptyList()) { chosen, id ->
        if (id in chosen) chosen else phoneModelChoice(chosen, id, own)
    }
}

/** Reads the words again with up to four other models (Swift `PhoneModelsSheet`). */
@Composable
internal fun PhoneModelsSheet(session: PhoneSession, state: InkuUiState, choice: PhoneRefineChoice) {
    val strings = phoneRefineStrings(state.uiLanguage)
    val usable = rememberPhoneWordModels(state)
    val groups = remember(usable) { phoneRefineModels(usable) { false } }
    val models = groups.flatMap { it.models }
    val own = remember(choice.work.id, models) {
        models.map { it.id }.filterTo(HashSet()) { ComparisonPlanner.isModelChoiceBlocked(it, choice.work.stage1Model.orEmpty(), choice.work.stage2Model.orEmpty()) }
    }
    var chosen by remember { mutableStateOf(emptyList<String>()) }
    var refused by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        val saved = withContext(Dispatchers.IO) { runCatching { session.repository.getSetting(COMPARED_MODELS_SETTING) }.getOrNull() }
        if (chosen.isEmpty()) chosen = phoneKeptModels(saved, models.mapTo(HashSet()) { it.id }, own)
    }
    val picked = chosen.mapNotNull { id -> models.firstOrNull { it.id == id } }

    PhoneRefineFrame(strings.modelsTitle, "Models", strings, choice.close, refused ?: strings.anotherRun.takeIf { state.isRunning }, buttons = {
        PhoneRefineButton(strings.drawCount(picked.size), picked.isNotEmpty() && !state.isRunning, "Draw") {
            val begun = session.seriesRun.startModels(session.refiner, choice.work.id, choice.seriesKey, picked, session.ui.value.drawDefaults.describe.placement)
            if (begun) choice.close() else refused = strings.anotherRun
        }
    }) {
        Note(if (groups.isEmpty()) strings.noModels else strings.mostModels(PHONE_MODELS_AT_ONCE))
        groups.forEach { group ->
            Column {
                PhoneGroupLabel(group.label)
                group.models.forEach { model ->
                    val selected = model.id in chosen
                    PhoneChoiceRow(model.name, strings.ownModel.takeIf { model.id in own }, selected, multiple = true,
                        enabled = selected || (model.id !in own && picked.size < PHONE_MODELS_AT_ONCE), onClick = {
                            chosen = phoneModelChoice(picked.map { it.id }, model.id, own)
                            refused = null
                            val kept = JSONArray(chosen).toString()
                            session.scope.launch(Dispatchers.IO) { runCatching { session.repository.saveSetting(COMPARED_MODELS_SETTING, kept) } }
                        })
                }
            }
        }
    }
}

// --- Parts --------------------------------------------------------------------

/** The one model a window draws with: the describe default until another is chosen. */
private class RefineModel(
    /** Null while the one named cannot draw this. */
    val id: String?,
    private val named: String,
    private val name: String,
    private val groups: List<PhoneModelGroup>,
    private val problem: (PhoneRefineStrings) -> String?,
    private val choose: (String) -> Unit,
) {
    @Composable
    fun Row(strings: PhoneRefineStrings, onChosen: () -> Unit) = PhoneRefineModelRow(groups, named, name, problem(strings), strings) {
        choose(it)
        onChosen()
    }
}

@Composable
private fun rememberRefineModel(state: InkuUiState, onDeviceToo: Boolean): RefineModel {
    var chosen by remember { mutableStateOf<String?>(null) }
    val usable = rememberPhoneWordModels(state)
    val groups = remember(usable, onDeviceToo) { phoneRefineModels(usable) { !onDeviceToo && isLocalVisionModel(it) } }
    val default = remember(state.drawDefaults, usable) { phoneDrawGuide(state, DrawDefaultPurpose.Describe).facts }
    val named = chosen ?: default.modelId
    val offered = groups.any { group -> group.models.any { it.id == named } }
    val name = if (named == default.modelId) default.modelName else modelLabelFor(state, named)
    return RefineModel(named.takeIf { offered }, named, name, groups, problem = { strings ->
        when {
            offered -> null
            !onDeviceToo && isLocalVisionModel(named) -> strings.compositionModelOnDevice
            else -> strings.noModel
        }
    }, choose = { chosen = it })
}

@Composable
private fun Note(text: String) = Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
