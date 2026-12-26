package app.inku.mobile.ui.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.composition.CompositionFigure
import app.inku.mobile.ui.i18n.PhoneRefineStrings
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.theme.PhoneRefineTokens

/** The models that can draw now, without those [onDevice] names: a model on the phone draws by stages only, so it composes nothing. */
internal fun phoneRefineModels(groups: List<PhoneModelGroup>, onDevice: (String) -> Boolean): List<PhoneModelGroup> = groups.mapNotNull { group ->
    group.copy(models = group.models.filter { it.ready && !onDevice(it.id) }).takeIf { it.models.isNotEmpty() }
}

/** The core is asked again only when something it answers from has changed. */
@Composable
internal fun rememberPhoneWordModels(state: InkuUiState): List<PhoneModelGroup> =
    remember(state.providerSettings, state.modelAssets, state.modelPurposes, state.modelCatalogObservations, state.providerModelCandidates,
        state.chatGptPlan, state.uiLanguage) { phoneUsableModels(state, DrawDefaultPurpose.Describe) }

/** The title and the cross above a window's choices, its buttons below them (Swift `PhoneRefineFrame`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneRefineFrame(
    title: String,
    tag: String,
    strings: PhoneRefineStrings,
    onClose: () -> Unit,
    /** Why nothing can be drawn now, or why the last press began nothing. */
    problem: String?,
    buttons: @Composable RowScope.() -> Unit,
    choices: @Composable ColumnScope.() -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().imePadding().testTag("PhoneSheet:$tag")) {
            Row(Modifier.fillMaxWidth().padding(start = PhoneRefineTokens.inset), verticalAlignment = Alignment.CenterVertically) {
                Text(title, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                TextButton(onClose, Modifier.sizeIn(minWidth = PhoneRefineTokens.touch, minHeight = PhoneRefineTokens.touch)
                    .semantics { contentDescription = strings.close }) { Text("×", style = MaterialTheme.typography.titleLarge) }
            }
            // Shrinks before the buttons below it go under the keyboard.
            Column(
                Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = PhoneRefineTokens.inset),
                Arrangement.spacedBy(PhoneRefineTokens.gap),
                content = choices,
            )
            problem?.let {
                Text(it, Modifier.padding(horizontal = PhoneRefineTokens.inset).padding(top = PhoneRefineTokens.footTop)
                    .semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
            }
            Row(
                Modifier.fillMaxWidth().padding(horizontal = PhoneRefineTokens.inset).padding(top = PhoneRefineTokens.footTop, bottom = PhoneRefineTokens.footBottom),
                Arrangement.spacedBy(PhoneRefineTokens.rowGap),
                content = buttons,
            )
        }
    }
}

@Composable
internal fun RowScope.PhoneRefineButton(text: String, enabled: Boolean, tag: String, onClick: () -> Unit) =
    PhoneMainButton(text, onClick, PhoneRefineTokens.buttonHeight, PhoneRefineTokens.buttonSide, Modifier.weight(1f).testTag("PhoneRefine:$tag"), enabled = enabled)

/** One of several choices: a mark, a figure or nothing, a name and what it means. Read out as one. */
@Composable
internal fun PhoneChoiceRow(
    title: String,
    note: String?,
    selected: Boolean,
    onClick: () -> Unit,
    multiple: Boolean = false,
    figure: String? = null,
    enabled: Boolean = true,
) {
    val press = if (multiple) Modifier.toggleable(selected, enabled, Role.Checkbox) { onClick() }
        else Modifier.selectable(selected, enabled, Role.RadioButton, onClick = onClick)
    Row(
        Modifier.fillMaxWidth().then(press).heightIn(min = PhoneRefineTokens.touch).alpha(if (enabled) 1f else PhoneRefineTokens.DISABLED),
        Arrangement.spacedBy(PhoneRefineTokens.rowGap),
        Alignment.CenterVertically,
    ) {
        if (multiple) Checkbox(selected, onCheckedChange = null) else RadioButton(selected, onClick = null)
        figure?.let { CompositionFigure(it, MaterialTheme.colorScheme.onSurface, Modifier.size(PhoneRefineTokens.figure)) }
        Column(Modifier.weight(1f).padding(vertical = PhoneRefineTokens.groupGap), Arrangement.spacedBy(PhoneRefineTokens.lineGap)) {
            Text(title, style = MaterialTheme.typography.bodyMedium, fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal)
            if (!note.isNullOrEmpty()) Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/** The name of a service above its models. */
@Composable
internal fun PhoneGroupLabel(text: String) =
    Text(text, Modifier.semantics { heading() }, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)

/** The model that draws it. A press shows the ones to choose in its place, in the same window. */
@Composable
internal fun PhoneRefineModelRow(groups: List<PhoneModelGroup>, chosen: String?, name: String, problem: String?, strings: PhoneRefineStrings, onChoose: (String) -> Unit) {
    var choosing by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(PhoneRefineTokens.lineGap)) {
        Row(
            Modifier.fillMaxWidth().clickable(enabled = groups.isNotEmpty(), onClickLabel = strings.chooseModel, role = Role.Button) { choosing = !choosing }
                .heightIn(min = PhoneRefineTokens.touch).testTag("PhoneRefine:Model"),
            Arrangement.spacedBy(PhoneRefineTokens.rowGap),
            Alignment.CenterVertically,
        ) {
            Text(strings.model, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Text(if (choosing) "▴" else "▾", Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        problem?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        if (choosing) Column(Modifier.selectableGroup()) {
            groups.forEach { group ->
                PhoneGroupLabel(group.label)
                group.models.forEach { model ->
                    PhoneChoiceRow(model.name, null, model.id == chosen, onClick = {
                        choosing = false
                        onChoose(model.id)
                    })
                }
            }
        }
    }
}

/** A field that keeps its own text: a value that comes back a frame later breaks a word being composed. */
@Composable
internal fun PhoneRefineField(initial: String, name: String, style: TextStyle, minHeight: Dp, modifier: Modifier = Modifier,
                              limit: (String) -> String = { it }, enabled: Boolean = true, onText: (String) -> Unit) {
    var field by remember { mutableStateOf(TextFieldValue(initial, TextRange(initial.length))) }
    BasicTextField(
        value = field,
        onValueChange = { next ->
            val text = limit(next.text)
            field = if (text == next.text) next else TextFieldValue(text, TextRange(text.length))
            onText(text)
        },
        modifier = modifier.fillMaxWidth().heightIn(min = minHeight).semantics { contentDescription = name },
        enabled = enabled,
        textStyle = style.copy(color = MaterialTheme.colorScheme.onSurface),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
        decorationBox = { inner ->
            Box(Modifier.background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(PhoneRefineTokens.fieldCorner)).padding(PhoneRefineTokens.fieldInset)) { inner() }
        },
    )
}
