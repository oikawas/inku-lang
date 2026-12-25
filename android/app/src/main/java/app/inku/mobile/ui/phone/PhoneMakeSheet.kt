package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.TextFieldValue
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.hasDescription
import app.inku.mobile.ui.i18n.phoneExamplesStrings
import app.inku.mobile.ui.i18n.phoneHomeStrings
import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.theme.PhoneHomeTokens

/** The words of the next work, or the way to the camera. What was typed stays when it closes (Swift `PhoneDrawSheet`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneMakeSheet(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel) {
    val strings = phoneHomeStrings(state.uiLanguage)
    val drawing = session.drawing
    val draft by drawing.words.collectAsState()
    // An example is read from its beginning; the author's own words go on from their end.
    val arrived = remember { drawing.exampleArrived }
    // The field keeps its own text: a value that comes back a frame later breaks a word being composed.
    var field by remember { mutableStateOf(TextFieldValue(drawing.words.value, TextRange(if (arrived) 0 else drawing.words.value.length))) }
    LaunchedEffect(draft) {
        val now = drawing.words.value
        if (now != field.text) field = TextFieldValue(now, TextRange(now.length))
    }
    val focus = remember { FocusRequester() }
    val style = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Serif, fontSize = PhoneHomeTokens.words.scaled(),
        lineHeight = PhoneHomeTokens.wordsLine.scaled(), color = MaterialTheme.colorScheme.onSurface)

    ModalBottomSheet(onDismissRequest = session.navigation::closeSheet, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(
            Modifier.fillMaxWidth().imePadding().padding(horizontal = PhoneHomeTokens.sheetInset).padding(bottom = PhoneHomeTokens.sheetBottom)
                .testTag("PhoneSheet:Make"),
            Arrangement.spacedBy(PhoneHomeTokens.sheetGap),
        ) {
            // With large text the second group goes to a line of its own.
            FlowRow(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
                TextButton(session.navigation::closeSheet, Modifier.sizeIn(minHeight = PhoneHomeTokens.touch)) {
                    Text(strings.cancel, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton({ session.navigation.openSheet(PhoneSheet.Examples) }, Modifier.sizeIn(minHeight = PhoneHomeTokens.touch).testTag("PhoneMake:Examples"),
                        enabled = !state.isRunning) { IconBeside("btn-examples") { Text(phoneExamplesStrings(state.uiLanguage).title) } }
                    IconButton({ session.startPhoto() }, Modifier.semantics { contentDescription = strings.fromPhoto }.testTag("PhoneMake:Camera"),
                        enabled = !state.isRunning) { InkuIcon("btn-camera", Modifier.size(PhoneHomeTokens.icon)) }
                }
            }
            BasicTextField(
                value = field,
                onValueChange = {
                    field = it
                    drawing.setWords(it.text)
                },
                // Shrinks before the button below it goes under the keyboard.
                modifier = Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(min = PhoneHomeTokens.wordsHeight).focusRequester(focus)
                    .semantics { contentDescription = strings.description }.testTag("PhoneMake:Words"),
                textStyle = style,
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                decorationBox = { inner ->
                    Box {
                        if (field.text.isEmpty()) Text(strings.placeholder, Modifier.clearAndSetSemantics {}, style = style,
                            color = MaterialTheme.colorScheme.onSurfaceVariant)
                        inner()
                    }
                },
            )
            PhoneMainButton(strings.draw, { drawing.draw(field.text) }, PhoneHomeTokens.drawHeight, PhoneHomeTokens.drawSide,
                Modifier.align(Alignment.End).testTag("PhoneMake:Draw"), enabled = hasDescription(field.text) && !state.isRunning)
        }
        LaunchedEffect(Unit) { if (arrived) drawing.exampleArrived = false else focus.requestFocus() }
    }
}

/** What stands before the camera: the answer a run waits for, or what the image default is missing. */
internal fun phoneBeforePhoto(needsReview: Boolean, guide: PhoneDrawGuide): PhoneSheet? = when {
    needsReview -> PhoneSheet.Review
    !guide.ready -> PhoneSheet.Guide(DrawDefaultPurpose.Image)
    else -> null
}

/** The camera, once nothing is missing. This window goes first, so that the camera's own questions are not under it. */
internal fun PhoneSession.startPhoto() {
    val state = ui.value
    if (state.isRunning) return
    val first = phoneBeforePhoto(review.state.value != null, phoneDrawGuide(state, DrawDefaultPurpose.Image))
    if (first != null) return navigation.openSheet(first)
    navigation.closeSheet()
    takePhoto()
}
