package app.inku.mobile.ui.phone

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.BuildConfig
import app.inku.mobile.ui.ChatGptSettingsPanel
import app.inku.mobile.ui.ChipButton
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.ModelSettingsPanel
import app.inku.mobile.ui.SettingCheckRow
import app.inku.mobile.ui.SettingsCard
import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.TextSizeSettingsCard
import app.inku.mobile.ui.VersionInfoPanel
import app.inku.mobile.ui.WatermarkSettingsCard
import app.inku.mobile.ui.WrapRow
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.PhoneSettingsStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.i18n.phoneSettingsStrings
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsSettingsPanel
import app.inku.mobile.ui.settings.DrawingLogSettingsPanel
import app.inku.mobile.ui.theme.LocalInkuColors
import app.inku.mobile.ui.theme.PhoneSettingsTokens
import app.inku.mobile.ui.theme.ThemePreference
import kotlinx.coroutines.delay

/** The pages of the list, in its order (Swift `SettingsSection.phone`). A page left out keeps its saved values. */
internal val PHONE_SETTINGS_PAGES = listOf(
    SettingsPane.Misc,
    SettingsPane.DrawDefaults,
    SettingsPane.Examples,
    SettingsPane.Models,
    SettingsPane.ChatGpt,
    SettingsPane.Export,
    SettingsPane.DataManagement,
    SettingsPane.Version,
)

/** What these screens show for [pane]: a page they do not have is the list. */
internal fun phoneSettingsPane(pane: SettingsPane?): SettingsPane =
    if (pane != null && (pane in PHONE_SETTINGS_PAGES || pane == SettingsPane.DrawingLog)) pane else SettingsPane.Home

/** Where back leads inside the settings; null at the list, where it leaves them. */
internal fun phoneSettingsParent(pane: SettingsPane): SettingsPane? = when (pane) {
    SettingsPane.Home -> null
    SettingsPane.DrawingLog -> SettingsPane.DataManagement
    else -> SettingsPane.Home
}

/** The phone draws one work at a time: no batch is offered, and its saved defaults stay. */
internal val PHONE_DRAW_PURPOSES = listOf(DrawDefaultPurpose.Describe, DrawDefaultPurpose.Image)

internal fun phoneSettingsTitle(pane: SettingsPane, words: PhoneSettingsStrings, strings: InkuStrings): String = when (pane) {
    SettingsPane.Misc -> words.display
    SettingsPane.DrawDefaults -> strings.drawDefaultsTitle
    SettingsPane.Examples -> words.examples
    SettingsPane.Models -> strings.modelSettings
    SettingsPane.ChatGpt -> strings.chatGptPlan
    SettingsPane.Export -> words.export
    SettingsPane.DataManagement -> words.data
    SettingsPane.Version -> words.about
    SettingsPane.DrawingLog -> strings.drawingLogTitle
    else -> strings.settings
}

/** The settings: their list, or one page over it. The page on view is [InkuUiState.settingsPane], which the pages themselves move. */
@Composable
internal fun PhoneSettingsPage(session: PhoneSession, state: InkuUiState, viewModel: InkuViewModel, route: PhoneRoute.Settings) {
    val opened = phoneSettingsPane(route.pane)
    // Opened at a page, or at the list: once, so that going back to the list stays there.
    var arrived by rememberSaveable(route.pane) { mutableStateOf(false) }
    LaunchedEffect(route.pane) { if (!arrived) viewModel.setSettingsPane(opened) }
    LaunchedEffect(state.settingsPane) { if (state.settingsPane == opened) arrived = true }
    val pane = if (arrived) phoneSettingsPane(state.settingsPane) else opened

    val words = phoneSettingsStrings(state.uiLanguage)
    val strings = LocalStrings.current
    val listScroll = rememberScrollState()
    Column(Modifier.fillMaxSize().safeDrawingPadding().testTag("PhonePage:Settings:$pane")) {
        PhoneReadingBar(phoneSettingsTitle(pane, words, strings), onBack = {
            phoneSettingsParent(pane)?.let(viewModel::setSettingsPane) ?: session.navigation.close(route)
        })
        val page = Modifier.weight(1f).fillMaxWidth().padding(horizontal = PhoneSettingsTokens.pageInset)
        when (pane) {
            SettingsPane.Misc -> Display(state, viewModel, words, page)
            SettingsPane.DrawDefaults -> DrawDefaultsSettingsPanel(state, viewModel, page, purposes = PHONE_DRAW_PURPOSES, header = {})
            SettingsPane.Examples -> PhoneExamplesPage(session, state.uiLanguage, page)
            SettingsPane.Models -> ModelSettingsPanel(state, viewModel, page, header = {})
            SettingsPane.ChatGpt -> ChatGptSettingsPanel(state, viewModel, page, header = {})
            SettingsPane.Export -> Export(state, viewModel, words, page)
            SettingsPane.DataManagement -> PhoneDataPage(session, state, viewModel, page)
            SettingsPane.DrawingLog -> DrawingLogSettingsPanel(state, viewModel, page, header = {})
            SettingsPane.Version -> VersionInfoPanel(viewModel, page, header = {})
            else -> SettingsList(state, viewModel, words, listScroll, page)
        }
        PhoneBand(session)
    }
}

/** The theme and the language, the pages, and the build number. */
@Composable
private fun SettingsList(state: InkuUiState, viewModel: InkuViewModel, words: PhoneSettingsStrings, scroll: ScrollState, modifier: Modifier) {
    val strings = LocalStrings.current
    var taps by rememberSaveable { mutableIntStateOf(0) }
    var revealed by rememberSaveable { mutableStateOf(false) }
    var notice by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(notice) {
        if (notice != null) {
            delay(3_000)
            notice = null
        }
    }
    Column(modifier.verticalScroll(scroll).padding(top = PhoneSettingsTokens.top, bottom = PhoneSettingsTokens.bottom),
        Arrangement.spacedBy(PhoneSettingsTokens.sectionGap)) {
        Choice(strings.settingsThemeTitle, state.uiTheme, viewModel::setUiTheme, listOf(
            ThemePreference.System to strings.settingsThemeSystem,
            ThemePreference.Light to strings.settingsThemeLight,
            ThemePreference.Dark to strings.settingsThemeDark,
        ))
        Choice(strings.settingsLanguageTitle, state.uiLanguage, viewModel::setUiLanguage, UiLanguage.entries.map { it to it.label })
        Surface(
            Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(PhoneSettingsTokens.corner),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(PhoneSettingsTokens.line, LocalInkuColors.current.cardHairline),
        ) {
            Column {
                PHONE_SETTINGS_PAGES.forEachIndexed { index, pane ->
                    if (index > 0) HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    PhoneSettingsRow(phoneSettingsTitle(pane, words, strings), Modifier.testTag("PhoneSettings:$pane")) { viewModel.setSettingsPane(pane) }
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(PhoneSettingsTokens.rowGap)) {
            if (revealed || state.developerMode) SettingCheckRow(state.developerMode, strings.developerMode) { on ->
                revealed = true
                viewModel.setDeveloperMode(on)
                notice = if (on) strings.developerModeOn else strings.developerModeOff
            }
            notice?.let { Text(it, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall) }
            Text(
                "Android ${BuildConfig.VERSION_NAME} · Build ${BuildConfig.BUILD_NUMBER}",
                Modifier.clickable {
                    taps++
                    if (taps >= DEVELOPER_TAPS) {
                        taps = 0
                        revealed = true
                        notice = strings.developerModeRevealed
                    }
                }.testTag("developer-build").padding(vertical = PhoneSettingsTokens.rowInset),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

private const val DEVELOPER_TAPS = 7

@Composable
private fun <T> Choice(title: String, value: T, onSelect: (T) -> Unit, options: List<Pair<T, String>>) {
    Column(verticalArrangement = Arrangement.spacedBy(PhoneSettingsTokens.rowGap)) {
        Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        WrapRow {
            options.forEach { (option, label) ->
                ChipButton(label, selected = option == value, modifier = Modifier.semantics { selected = option == value }, onClick = { onSelect(option) })
            }
        }
    }
}

/** A row that opens a page. */
@Composable
internal fun PhoneSettingsRow(title: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Row(
        modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onClick).heightIn(min = PhoneSettingsTokens.touch)
            .padding(horizontal = PhoneSettingsTokens.rowSide, vertical = PhoneSettingsTokens.rowInset),
        horizontalArrangement = Arrangement.spacedBy(PhoneSettingsTokens.rowInset),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        Text("›", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

/** The cards of one page. */
@Composable
private fun Cards(modifier: Modifier, content: @Composable () -> Unit) {
    Column(modifier.verticalScroll(rememberScrollState()).padding(top = PhoneSettingsTokens.top, bottom = PhoneSettingsTokens.bottom),
        Arrangement.spacedBy(PhoneSettingsTokens.sectionGap)) { content() }
}

@Composable
private fun Display(state: InkuUiState, viewModel: InkuViewModel, words: PhoneSettingsStrings, modifier: Modifier) = Cards(modifier) {
    TextSizeSettingsCard(state, viewModel)
    SettingsCard(words.motion, words.motionHint, "") {
        SettingCheckRow(state.drawMotionEnabled, words.showMotion, onCheckedChange = viewModel::setDrawMotionEnabled)
    }
}

@Composable
private fun Export(state: InkuUiState, viewModel: InkuViewModel, words: PhoneSettingsStrings, modifier: Modifier) = Cards(modifier) {
    val card = state.shareCardSettings
    SettingsCard(words.card, words.cardHint, "") {
        SettingCheckRow(card.seal, words.cardSeal) { viewModel.setShareCardSettings(card.copy(seal = it)) }
        SettingCheckRow(card.includeDate, words.cardDate) { viewModel.setShareCardSettings(card.copy(includeDate = it)) }
        SettingCheckRow(card.includeModel, words.cardModel) { viewModel.setShareCardSettings(card.copy(includeModel = it)) }
    }
    WatermarkSettingsCard(state, viewModel)
}
