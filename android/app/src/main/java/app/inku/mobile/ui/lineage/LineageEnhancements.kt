package app.inku.mobile.ui.lineage

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.renderingCatalogId
import app.inku.mobile.data.lineage.LineageGraphEdge
import app.inku.mobile.data.lineage.LineageGraphNode
import app.inku.mobile.data.lineage.LineageGraphResult
import app.inku.mobile.data.model.ColorCatalogs
import app.inku.mobile.ui.positionLabel
import app.inku.mobile.ui.derivationKindIcon
import app.inku.mobile.ui.derivationKindLabel
import app.inku.mobile.ui.icons.IconBeside
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

internal data class LineageVisibility(
    val visibleNodes: List<LineageGraphNode>,
    val visibleEdges: List<LineageGraphEdge>,
    val hiddenDescendantCounts: Map<String, Int>,
)

/**
 * Computes the visible subgraph when [collapsedNodeIds] have their child
 * branches folded. Each collapsed node itself stays visible, while its
 * descendants are hidden and counted in [LineageVisibility.hiddenDescendantCounts].
 */
internal fun computeVisibleLineageNodes(
    graph: LineageGraphResult,
    collapsedNodeIds: Set<String>,
): LineageVisibility {
    if (collapsedNodeIds.isEmpty()) {
        return LineageVisibility(
            visibleNodes = graph.nodes,
            visibleEdges = graph.edges,
            hiddenDescendantCounts = emptyMap(),
        )
    }
    val childrenByParent = graph.edges.groupBy { it.parentNodeId }.mapValues { (_, edges) ->
        edges.map { it.childNodeId }
    }
    val hiddenNodes = mutableSetOf<String>()
    val hiddenCounts = mutableMapOf<String, Int>()

    fun collectDescendants(startId: String): Set<String> {
        val visited = mutableSetOf<String>()
        val queue = ArrayDeque<String>()
        childrenByParent[startId].orEmpty().forEach { queue.add(it) }
        while (queue.isNotEmpty()) {
            val current = queue.removeFirst()
            if (visited.add(current)) {
                childrenByParent[current].orEmpty().forEach { queue.add(it) }
            }
        }
        return visited
    }

    collapsedNodeIds.forEach { collapsedId ->
        val descendants = collectDescendants(collapsedId)
        if (descendants.isNotEmpty()) {
            hiddenCounts[collapsedId] = descendants.size
            hiddenNodes.addAll(descendants)
        }
    }

    val visibleNodes = graph.nodes.filterNot { it.id in hiddenNodes }
    val visibleIds = visibleNodes.map { it.id }.toSet()
    val visibleEdges = graph.edges.filter { it.parentNodeId in visibleIds && it.childNodeId in visibleIds }
    return LineageVisibility(
        visibleNodes = visibleNodes,
        visibleEdges = visibleEdges,
        hiddenDescendantCounts = hiddenCounts,
    )
}

/**
 * Walks from the root ancestor down to [focusNodeId] and formats a literary
 * colophon ("奥書") narrating how the work was derived.
 */
internal fun buildLineageColophon(
    graph: LineageGraphResult,
    focusNodeId: String,
    isEnglish: Boolean,
): String {
    val nodeById = graph.nodes.associateBy { it.id }
    val edgeByChild = graph.edges.associateBy { it.childNodeId }

    val chain = mutableListOf<LineageGraphNode>()
    var cursor: String? = focusNodeId
    val seen = mutableSetOf<String>()
    while (cursor != null && seen.add(cursor)) {
        val node = nodeById[cursor] ?: break
        chain.add(node)
        cursor = edgeByChild[cursor]?.parentNodeId
    }
    chain.reverse()

    if (chain.isEmpty()) {
        return if (isEnglish) "No lineage record available for this work." else "この作品の系譜記録はありません。"
    }

    val fmt = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US)
    val sb = StringBuilder()
    sb.appendLine(if (isEnglish) "— Colophon —" else "── 奥書 ──")
    sb.appendLine(
        if (isEnglish) "Generations: ${chain.size}" else "世代数：${chain.size}",
    )
    sb.appendLine()

    chain.forEachIndexed { index, node ->
        val gen = index + 1
        val edge = edgeByChild[node.id]
        val dateStr = if (node.at > 0L) fmt.format(Date(node.at)) else "—"
        val work = node as? LineageGraphNode.Work
        val item = work?.history?.item
        // A work drawn from instructions alone has no description; it is not a deleted one (Web `workText`).
        val title = item?.sourceText?.takeIf { it.isNotBlank() }
            ?: item?.originalInput?.takeIf { it.isNotBlank() }
            ?: (if (item != null) (if (isEnglish) InkuStringsEn else InkuStringsJa).lineageNoDescription
                else if (isEnglish) "(Deleted work)" else "（削除された作品）")
        val shortTitle = title.trim().replace("\n", " ").take(48)
        // The kind's name, as the lineage card says it, not its stored value.
        val kind = derivationKindLabel(edge?.derivationKind, if (isEnglish) InkuStringsEn else InkuStringsJa)
        val model = item?.stage1Model?.substringAfter(':')?.takeIf { it.isNotBlank() }
        val catalog = item?.let { h ->
            ColorCatalogs.all.firstOrNull { it.id == h.renderingCatalogId }?.name ?: h.renderingCatalogId
        }
        val hash = item?.renderHashShort?.takeIf { it.isNotBlank() }?.let { "F$it" }

        if (isEnglish) {
            sb.appendLine("Gen $gen · $kind ($dateStr)")
            sb.appendLine("  \"$shortTitle\"")
            val details = listOfNotNull(hash, model, catalog).joinToString(" · ")
            if (details.isNotBlank()) sb.appendLine("  [$details]")
        } else {
            sb.appendLine("第${gen}世代・$kind（$dateStr）")
            sb.appendLine("  「$shortTitle」")
            val details = listOfNotNull(hash, model, catalog).joinToString(" · ")
            if (details.isNotBlank()) sb.appendLine("  [$details]")
        }
        if (index < chain.lastIndex) sb.appendLine()
    }
    return sb.toString().trimEnd()
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LineageDetailSheet(
    node: LineageGraphNode,
    graph: LineageGraphResult,
    onSelectNode: (LineageGraphNode) -> Unit,
    onOpenColophon: (String) -> Unit,
    onOpenWorkActions: (HistoryItemEntity) -> Unit,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val nodeById = remember(graph) { graph.nodes.associateBy { it.id } }
    val parentEdge = remember(graph, node.id) { graph.edges.firstOrNull { it.childNodeId == node.id } }
    val parentNode = parentEdge?.parentNodeId?.let { nodeById[it] }
    val childEdges = remember(graph, node.id) { graph.edges.filter { it.parentNodeId == node.id } }
    val history = (node as? LineageGraphNode.Work)?.history
    val workItem = history?.item
    val fmt = remember { SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US) }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Dimens.spaceL)
                .padding(bottom = Dimens.spaceXl),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(
                text = if (isEn) "Lineage details" else "系譜の詳細",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Medium,
            )
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radiusCard),
                color = MaterialTheme.colorScheme.surfaceVariant,
                border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
                    verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
                ) {
                    Text(
                        text = workItem?.sourceText?.takeIf { it.isNotBlank() }
                            ?: workItem?.originalInput?.takeIf { it.isNotBlank() }
                            ?: (if (workItem != null) strings.lineageNoDescription else strings.lineageDeleted),
                        style = MaterialTheme.typography.bodyMedium,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                    DetailLine(if (isEn) "Node ID" else "ノード ID", node.id.take(12))
                    DetailLine(if (isEn) "State" else "状態", node.state)
                    DetailLine(if (isEn) "Recorded" else "記録時刻", if (node.at > 0L) fmt.format(Date(node.at)) else "—")
                    DetailLine(if (isEn) "Derivation" else "派生種別", derivationKindLabel(parentEdge?.derivationKind), icon = derivationKindIcon(parentEdge?.derivationKind))
                    history?.placement?.let { DetailLine(strings.positionNotation, it.positionLabel(strings)) }
                    if (parentEdge != null && parentEdge.metadata.length() > 0) {
                        DetailLine(if (isEn) "Metadata" else "派生メタデータ", parentEdge.metadata.toString())
                    }
                }
            }

            if (parentNode != null) {
                Text(if (isEn) "Parent" else "親作品", style = MaterialTheme.typography.labelMedium)
                LineageNeighborRow(
                    node = parentNode,
                    kind = parentEdge.derivationKind,
                    onClick = { onDismiss(); onSelectNode(parentNode) },
                )
            }

            if (childEdges.isNotEmpty()) {
                Text(
                    if (isEn) "Direct children (${childEdges.size})" else "直接の子作品（${childEdges.size}）",
                    style = MaterialTheme.typography.labelMedium,
                )
                childEdges.forEach { edge ->
                    val child = nodeById[edge.childNodeId] ?: return@forEach
                    LineageNeighborRow(
                        node = child,
                        kind = edge.derivationKind,
                        onClick = { onDismiss(); onSelectNode(child) },
                    )
                }
            }

            HorizontalDivider(color = LocalInkuColors.current.cardHairline)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                TextButton(onClick = { onDismiss(); onOpenColophon(node.id) }) {
                    Text(if (isEn) "Read colophon" else "奥書を読む")
                }
                if (workItem != null && !workItem.trashed) {
                    TextButton(onClick = { onDismiss(); onOpenWorkActions(workItem) }) {
                        Text(strings.reviseWork)
                    }
                }
                Spacer(Modifier.weight(1f))
                TextButton(onClick = onDismiss) {
                    Text(strings.close)
                }
            }
        }
    }
}

@Composable
private fun DetailLine(label: String, value: String, icon: String? = null) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        val words = @Composable {
            Text(
                text = value,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (icon == null) words() else IconBeside(icon) { words() }
    }
}

@Composable
private fun LineageNeighborRow(
    node: LineageGraphNode,
    /** The edge's derivation kind, shown as the lineage card shows it: the change badge and its name. */
    kind: String,
    onClick: () -> Unit,
) {
    val item = (node as? LineageGraphNode.Work)?.history?.item
    val label = item?.sourceText?.takeIf { it.isNotBlank() }
        ?: item?.originalInput?.takeIf { it.isNotBlank() }
        ?: (if (item != null) LocalStrings.current.lineageNoDescription else LocalStrings.current.lineageDeleted)
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(enabled = item != null, onClick = onClick),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(Dimens.spaceM),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs),
        ) {
            Text(label, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            IconBeside(derivationKindIcon(kind), tint = MaterialTheme.colorScheme.onSurfaceVariant) {
                Text(derivationKindLabel(kind), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
internal fun LineageColophonDialog(
    graph: LineageGraphResult,
    focusNodeId: String,
    onDismiss: () -> Unit,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    val context = LocalContext.current
    val colophon = remember(graph, focusNodeId, isEn) { buildLineageColophon(graph, focusNodeId, isEn) }
    var copied by remember { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isEn) "Colophon" else "奥書を読む") },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(colophon, style = MaterialTheme.typography.bodySmall)
                if (copied) {
                    Text(
                        if (isEn) "Copied to clipboard." else "クリップボードにコピーしました。",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                cm?.setPrimaryClip(ClipData.newPlainText("colophon", colophon))
                copied = true
            }) {
                Text(if (isEn) "Copy" else "コピー")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(strings.close) }
        },
    )
}
