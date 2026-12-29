package app.inku.mobile.ui.refinement

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import org.json.JSONObject

data class CompositionChoice(
    val id: String?,
    val labelJa: String,
    val labelEn: String,
)

/** "Auto" plus the core's forms (`composition_names` forms[].name.ja/en), in the core's order. */
internal fun compositionFormChoices(namesJson: String): List<CompositionChoice> {
    val auto = CompositionChoice(null, "おまかせ", "Auto")
    val forms = runCatching { JSONObject(namesJson).getJSONArray("forms") }.getOrNull() ?: return listOf(auto)
    return listOf(auto) + (0 until forms.length()).mapNotNull { index ->
        val form = forms.optJSONObject(index) ?: return@mapNotNull null
        val name = form.optJSONObject("name") ?: return@mapNotNull null
        val id = form.optString("id").takeIf(String::isNotEmpty) ?: return@mapNotNull null
        CompositionChoice(id, name.optString("ja"), name.optString("en"))
    }
}

internal val COMPOSITION_MAIN_LAW_CHOICES: List<CompositionChoice> = listOf(
    CompositionChoice(null, "おまかせ", "Auto"),
    CompositionChoice("B1", "B1 黄金分割", "B1 Golden section"),
    CompositionChoice("B2", "B2 三分割", "B2 Rule of thirds"),
    CompositionChoice("B3", "B3 対角線", "B3 Diagonal"),
    CompositionChoice("B4", "B4 水平垂直", "B4 Grid axes"),
    CompositionChoice("B5", "B5 対称", "B5 Symmetry"),
    CompositionChoice("B6", "B6 放射", "B6 Radial"),
    CompositionChoice("B8", "B8 疎密", "B8 Density contrast"),
    CompositionChoice("B10", "B10 孤立と群れ", "B10 Stray & flock"),
)

data class PlaceUnitView(
    val title: String,
    val at: String?,
    val places: Map<String, String>,
)

data class PlaceBoxesView(
    val units: List<PlaceUnitView>,
    val freeLines: Boolean,
    val error: String? = null,
)

internal fun parsePlaceBoxesResponse(rawJson: String): PlaceBoxesView {
    val obj = runCatching { JSONObject(rawJson) }.getOrNull()
        ?: return PlaceBoxesView(emptyList(), false, "Invalid response")
    if (obj.optString("outcome") != "ok") {
        val reason = obj.optString("detail").ifBlank { obj.optString("reason").ifBlank { obj.optString("error", "unavailable") } }
        return PlaceBoxesView(emptyList(), false, reason)
    }
    val arr = obj.optJSONArray("units")
    val units = if (arr == null) emptyList() else (0 until arr.length()).mapNotNull { i ->
        val u = arr.optJSONObject(i) ?: return@mapNotNull null
        val title = u.optString("title").takeIf { it.isNotBlank() } ?: return@mapNotNull null
        val at = u.optString("at").takeIf { it.isNotBlank() && it != "null" }
        val placesObj = u.optJSONObject("places")
        val places = buildMap {
            if (placesObj != null) {
                placesObj.keys().forEach { k -> put(k, placesObj.optString(k)) }
            }
        }
        PlaceUnitView(title = title, at = at, places = places)
    }
    return PlaceBoxesView(units = units, freeLines = obj.optBoolean("free_lines", false))
}

internal fun placeSlotPoint(slotId: String): Pair<Float, Float> = when (slotId) {
    "golden_ul" -> 0.382f to 0.382f
    "golden_ur" -> 0.618f to 0.382f
    "golden_ll" -> 0.382f to 0.618f
    "golden_lr" -> 0.618f to 0.618f
    "third_top" -> 0.5f to (1f / 3f)
    "third_bottom" -> 0.5f to (2f / 3f)
    "third_left" -> (1f / 3f) to 0.5f
    "third_right" -> (2f / 3f) to 0.5f
    else -> 0.5f to 0.5f
}

internal fun placeSlotLabel(slotId: String, isEn: Boolean): String = when (slotId) {
    "golden_ul" -> if (isEn) "Golden upper-left" else "黄金分割・左上"
    "golden_ur" -> if (isEn) "Golden upper-right" else "黄金分割・右上"
    "golden_ll" -> if (isEn) "Golden lower-left" else "黄金分割・左下"
    "golden_lr" -> if (isEn) "Golden lower-right" else "黄金分割・右下"
    "third_top" -> if (isEn) "Upper third" else "三分割・上"
    "third_bottom" -> if (isEn) "Lower third" else "三分割・下"
    "third_left" -> if (isEn) "Left third" else "三分割・左"
    "third_right" -> if (isEn) "Right third" else "三分割・右"
    "center" -> if (isEn) "Center" else "中心"
    else -> slotId
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
internal fun CompositionFormSheet(
    item: HistoryItemEntity,
    state: InkuUiState,
    viewModel: InkuViewModel,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val formChoices = remember { compositionFormChoices(app.inku.mobile.pipeline.NativePipelineBridge.compositionNames()) }
    var selectedForm by remember(item.id) { mutableStateOf<String?>(null) }
    var selectedMainLaw by remember(item.id) { mutableStateOf<String?>(null) }
    // The switch starts from the work's record and is this window's alone.
    var wild by remember(item.id) { mutableStateOf(item.drawnWild) }

    ModalBottomSheet(onDismissRequest = viewModel::closeCompositionFormSheet) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (isEn) "Change composition & laws" else "構図と法則を変える",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = viewModel::closeCompositionFormSheet) { Text(strings.close) }
            }

            RefinementTargetWorkCard(item = item)

            Text(
                if (isEn) "Composition form" else "画の型（構図）",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                formChoices.forEach { choice ->
                    val active = selectedForm == choice.id
                    Surface(
                        shape = RoundedCornerShape(100),
                        color = if (active) MaterialTheme.colorScheme.primaryContainer else LocalInkuColors.current.chipSurface,
                        border = BorderStroke(
                            Dimens.hairline,
                            if (active) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
                        ),
                        modifier = Modifier
                            .semantics { selected = active }
                            .clickable(enabled = !state.isRunning, role = Role.RadioButton) { selectedForm = choice.id },
                    ) {
                        Text(
                            if (isEn) choice.labelEn else choice.labelJa,
                            modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
                            style = MaterialTheme.typography.labelMedium,
                            color = if (active) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface,
                        )
                    }
                }
            }

            Text(
                if (isEn) "Main law" else "主の法則",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                COMPOSITION_MAIN_LAW_CHOICES.forEach { choice ->
                    val active = selectedMainLaw == choice.id
                    Surface(
                        shape = RoundedCornerShape(100),
                        color = if (active) MaterialTheme.colorScheme.primaryContainer else LocalInkuColors.current.chipSurface,
                        border = BorderStroke(
                            Dimens.hairline,
                            if (active) MaterialTheme.colorScheme.primary else LocalInkuColors.current.cardHairline,
                        ),
                        modifier = Modifier
                            .semantics { selected = active }
                            .clickable(enabled = !state.isRunning, role = Role.RadioButton) { selectedMainLaw = choice.id },
                    ) {
                        Text(
                            if (isEn) choice.labelEn else choice.labelJa,
                            modifier = Modifier.padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceM),
                            style = MaterialTheme.typography.labelMedium,
                            color = if (active) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface,
                        )
                    }
                }
            }

            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(strings.wildToggle, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
                Switch(
                    checked = wild,
                    onCheckedChange = { wild = it },
                    enabled = !state.isRunning,
                )
            }

            Button(
                onClick = { viewModel.redrawWithCompositionForm(item, selectedForm, selectedMainLaw, wild) },
                enabled = !state.isRunning && (selectedForm != null || selectedMainLaw != null),
                shape = RoundedCornerShape(Dimens.radiusPill),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(if (isEn) "Draw with this composition" else "この構図と法則で描く")
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun RefinementPlaceSheet(
    item: HistoryItemEntity,
    state: InkuUiState,
    viewModel: InkuViewModel,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    var loading by remember(item.id) { mutableStateOf(true) }
    var boxes by remember(item.id) { mutableStateOf(PlaceBoxesView(emptyList(), false)) }
    var selectedIndex by remember(item.id) { mutableIntStateOf(0) }

    LaunchedEffect(item.id) {
        loading = true
        boxes = viewModel.loadWorkPlaceBoxes(item)
        selectedIndex = 0
        loading = false
    }

    ModalBottomSheet(onDismissRequest = viewModel::closeWorkPlaceSheet) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (isEn) "Move thing to place" else "物の置き場を変える",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = viewModel::closeWorkPlaceSheet) { Text(strings.close) }
            }

            RefinementTargetWorkCard(item = item)

            if (loading) {
                Box(modifier = Modifier.fillMaxWidth().padding(Dimens.spaceL), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else if (boxes.error != null || boxes.units.isEmpty()) {
                Text(
                    boxes.error ?: (if (isEn) "No movable things were found in this work." else "この作品には移動できる物が見つかりませんでした。"),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                val selectedUnit = boxes.units[selectedIndex.coerceIn(0, boxes.units.lastIndex)]
                Text(
                    if (isEn) "Thing to move" else "動かす物",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                    boxes.units.forEachIndexed { idx, unit ->
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !state.isRunning) { selectedIndex = idx },
                            shape = RoundedCornerShape(Dimens.radiusCard),
                            color = if (idx == selectedIndex) LocalInkuColors.current.activeRowTint else MaterialTheme.colorScheme.surface,
                            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(horizontal = Dimens.spaceM, vertical = Dimens.spaceXs),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                RadioButton(selected = idx == selectedIndex, onClick = { selectedIndex = idx }, enabled = !state.isRunning)
                                Text(
                                    unit.title,
                                    style = MaterialTheme.typography.bodySmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                unit.at?.let { currentAt ->
                                    Text(
                                        placeSlotLabel(currentAt, isEn),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                    }
                }

                Text(
                    if (isEn) "Choose destination (draws locally without LLM)" else "置き場を選ぶ（LLM 送信なしで描き直します）",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
                ) {
                    PlacePadCard(
                        title = if (isEn) "Golden" else "黄金分割",
                        guideFractions = listOf(0.382f, 0.618f),
                        slots = listOf("golden_ul", "golden_ur", "golden_ll", "golden_lr"),
                        unit = selectedUnit,
                        enabled = !state.isRunning,
                        onPick = { slot -> viewModel.applyWorkPlaceMove(item, selectedUnit.title, slot) },
                        modifier = Modifier.weight(1f),
                    )
                    PlacePadCard(
                        title = if (isEn) "Thirds" else "三分割",
                        guideFractions = listOf(1f / 3f, 2f / 3f),
                        slots = listOf("third_top", "third_left", "third_right", "third_bottom"),
                        unit = selectedUnit,
                        enabled = !state.isRunning,
                        onPick = { slot -> viewModel.applyWorkPlaceMove(item, selectedUnit.title, slot) },
                        modifier = Modifier.weight(1f),
                    )
                    PlacePadCard(
                        title = if (isEn) "Center" else "中心",
                        guideFractions = emptyList(),
                        slots = listOf("center"),
                        unit = selectedUnit,
                        enabled = !state.isRunning,
                        onPick = { slot -> viewModel.applyWorkPlaceMove(item, selectedUnit.title, slot) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}

@Composable
private fun PlacePadCard(
    title: String,
    guideFractions: List<Float>,
    slots: List<String>,
    unit: PlaceUnitView,
    enabled: Boolean,
    onPick: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val lineColor = LocalInkuColors.current.cardHairline
    val dotColor = MaterialTheme.colorScheme.primary
    val disabledColor = MaterialTheme.colorScheme.outlineVariant
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(title, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .border(Dimens.hairline, lineColor, RoundedCornerShape(Dimens.radiusCard))
                .background(MaterialTheme.colorScheme.surface, RoundedCornerShape(Dimens.radiusCard)),
        ) {
            val padW = maxWidth
            val padH = maxHeight
            Canvas(modifier = Modifier.fillMaxSize()) {
                val dash = PathEffect.dashPathEffect(floatArrayOf(6f, 6f))
                guideFractions.forEach { f ->
                    drawLine(lineColor, Offset(size.width * f, 0f), Offset(size.width * f, size.height), pathEffect = dash)
                    drawLine(lineColor, Offset(0f, size.height * f), Offset(size.width, size.height * f), pathEffect = dash)
                }
            }
            slots.forEach { slot ->
                val stateText = unit.places[slot]
                val allowed = stateText == "ok" || stateText == "clamped"
                val isCurrent = unit.at == slot
                val (px, py) = placeSlotPoint(slot)
                Box(
                    modifier = Modifier
                        .offset(
                            x = padW * px - Dimens.spaceM,
                            y = padH * py - Dimens.spaceM,
                        )
                        .size(Dimens.spaceL)
                        .background(if (allowed) dotColor else disabledColor, RoundedCornerShape(100))
                        .then(
                            if (isCurrent) {
                                Modifier.border(Dimens.rangeFrameStroke, MaterialTheme.colorScheme.onSurface, RoundedCornerShape(100))
                            } else Modifier,
                        )
                        .clickable(enabled = enabled && allowed) { onPick(slot) },
                )
            }
        }
    }
}
