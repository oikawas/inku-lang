package app.inku.mobile.ui.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.phoneWorkStrings
import app.inku.mobile.ui.theme.PhoneWorkTokens

/** The one line under the exhibit's picture: why there is no music, or else a notice the root leaves to this page. */
internal fun phoneExhibitLine(state: InkuUiState, strings: InkuStrings): String? =
    phoneNotice(state, strings) ?: strings.tooltipCanvasListenDrawing.takeIf { state.isRunning }

/** The original on the whole screen with its Onpu. */
@Composable
internal fun PhoneExhibitPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Exhibit) {
    DisposableEffect(route.workId) {
        session.enterExhibit(route.workId)
        onDispose {
            session.leaveExhibit()
            // Said here already; the page under this one does not say it again.
            session.clearNotices()
        }
    }
    PhoneAllowsLandscape()
    PhoneWholeScreen()
    val viewed by rememberPhoneViewedWork(session, route.workId)
    val texts = phoneWorkStrings(state.uiLanguage)
    val sounding = state.onpuPlaying || state.onpuPreparing
    val line = phoneExhibitLine(state, LocalStrings.current)
    val toggle = {
        session.clearNotices()
        // A run on the way in kept the exhibit's sound from beginning at all.
        if (state.phoneExhibitId == null) session.enterExhibit(route.workId) else session.toggleExhibitSound()
    }

    PhoneBlackPage {
        BoxWithConstraints(Modifier.fillMaxSize().background(PhoneWorkTokens.page).safeDrawingPadding().testTag("PhonePage:Exhibit")) {
            val landscape = maxWidth > maxHeight
            val picture: @Composable (Modifier) -> Unit = { PhonePicture(viewed, it.semantics { contentDescription = texts.work }) }
            val buttons: @Composable (Modifier) -> Unit = { each ->
                ExhibitButton(texts.endExhibit, each) { session.navigation.close(route) }
                ExhibitButton(if (sounding) texts.stopSound else texts.playSound, each, enabled = sounding || !state.isRunning, onClick = toggle)
            }
            if (landscape) Row(Modifier.fillMaxSize(), Arrangement.spacedBy(PhoneWorkTokens.exhibitGap)) {
                picture(Modifier.weight(1f).fillMaxHeight())
                Column(Modifier.width(PhoneWorkTokens.exhibitSide).fillMaxHeight().padding(end = PhoneWorkTokens.exhibitGap),
                    Arrangement.spacedBy(PhoneWorkTokens.exhibitGap, Alignment.CenterVertically)) {
                    ExhibitLine(line)
                    buttons(Modifier.fillMaxWidth())
                }
            } else Column(Modifier.fillMaxSize().padding(bottom = PhoneWorkTokens.exhibitGap), Arrangement.spacedBy(PhoneWorkTokens.exhibitGap)) {
                picture(Modifier.weight(1f).fillMaxWidth())
                Column(Modifier.padding(horizontal = PhoneWorkTokens.exhibitInset), Arrangement.spacedBy(PhoneWorkTokens.exhibitGap)) {
                    ExhibitLine(line)
                    Row(horizontalArrangement = Arrangement.spacedBy(PhoneWorkTokens.exhibitGap)) { buttons(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun ExhibitLine(text: String?) {
    if (text != null) Text(text, Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        color = MaterialTheme.colorScheme.onSurfaceVariant, style = phoneCaptionStyle(), textAlign = TextAlign.Center)
}

@Composable
private fun ExhibitButton(text: String, modifier: Modifier, enabled: Boolean = true, onClick: () -> Unit) = Box(
    modifier.alpha(if (enabled) 1f else DISABLED).clip(CircleShape).background(PhoneWorkTokens.button)
        .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
        .heightIn(min = PhoneWorkTokens.exhibitButton).padding(horizontal = PhoneWorkTokens.exhibitGap),
    contentAlignment = Alignment.Center,
) { PhoneOneLine(text, phoneBodyStyle()) }

private const val DISABLED = 0.38f
