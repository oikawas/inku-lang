package app.inku.mobile.ui.phone

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.ui.HistoryThumbnailCache
import app.inku.mobile.ui.i18n.PhoneHomeStrings
import app.inku.mobile.ui.icons.InkuIcon
import app.inku.mobile.ui.theme.PhoneHomeTokens

/** What a long press on a tile offers. */
internal data class PhoneHomeAction(val kind: Kind, val enabled: Boolean) {
    enum class Kind { Star, Unstar, Refine, Share, Trash }

    fun label(strings: PhoneHomeStrings): String = when (kind) {
        Kind.Star -> strings.star
        Kind.Unstar -> strings.unstar
        Kind.Refine -> strings.refine
        Kind.Share -> strings.share
        Kind.Trash -> strings.trash
    }
}

/** A run takes the refinement and the trash away, not the star and the share. */
internal fun phoneHomeActions(starred: Boolean, running: Boolean, sharing: Boolean): List<PhoneHomeAction> = listOf(
    PhoneHomeAction(if (starred) PhoneHomeAction.Kind.Unstar else PhoneHomeAction.Kind.Star, enabled = true),
    PhoneHomeAction(PhoneHomeAction.Kind.Refine, enabled = !running),
    PhoneHomeAction(PhoneHomeAction.Kind.Share, enabled = !sharing),
    PhoneHomeAction(PhoneHomeAction.Kind.Trash, enabled = !running),
)

/** What the tile is called aloud: its words, then what the marks on its picture show. */
internal fun phoneTileName(series: PhoneSeries, strings: PhoneHomeStrings): String = listOfNotNull(
    series.title.text,
    strings.works(series.count).takeIf { series.count > 1 },
    strings.starred.takeIf { series.representative.starred },
).joinToString(strings.separator)

/** One series of the library: its newest work, how many it has, and its words. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun PhoneHomeTile(
    series: PhoneSeries,
    strings: PhoneHomeStrings,
    actions: List<PhoneHomeAction>,
    onOpen: () -> Unit,
    onAction: (PhoneHomeAction.Kind) -> Unit,
) {
    var menu by remember { mutableStateOf(false) }
    val name = phoneTileName(series, strings)
    Box {
        Column(
            Modifier.fillMaxWidth()
                .combinedClickable(onLongClickLabel = strings.tileActions, onLongClick = { menu = true }, onClick = onOpen)
                .semantics {
                    contentDescription = name
                    customActions = actions.filter { it.enabled }.map { action ->
                        CustomAccessibilityAction(action.label(strings)) { onAction(action.kind); true }
                    }
                }
                .testTag("PhoneHome:Tile:${series.representative.id}"),
            Arrangement.spacedBy(PhoneHomeTokens.titleGap),
        ) {
            Picture(series, strings)
            Text(
                series.title.text,
                Modifier.fillMaxWidth(),
                color = if (series.title.isWords) MaterialTheme.colorScheme.onBackground else MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Serif,
                    fontSize = PhoneHomeTokens.tileText.scaled(), lineHeight = PhoneHomeTokens.tileLine.scaled()),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        DropdownMenu(menu, onDismissRequest = { menu = false }) {
            actions.forEach { action ->
                DropdownMenuItem(
                    text = {
                        // The one that takes the work away, in the colour of a warning.
                        val color = if (action.kind == PhoneHomeAction.Kind.Trash && action.enabled) MaterialTheme.colorScheme.error else Color.Unspecified
                        Text(action.label(strings), color = color)
                    },
                    onClick = { menu = false; onAction(action.kind) },
                    enabled = action.enabled,
                )
            }
        }
    }
}

@Composable
private fun Picture(series: PhoneSeries, strings: PhoneHomeStrings) {
    val shape = RoundedCornerShape(PhoneHomeTokens.corner)
    Box(Modifier.fillMaxWidth().aspectRatio(1f).then(if (series.count > 1) Modifier.stacked() else Modifier).clip(shape)) {
        Thumbnail(series.representative)
        if (series.representative.starred) {
            Box(Modifier.align(Alignment.BottomStart).padding(PhoneHomeTokens.markInset)) {
                InkuIcon("btn-star-filled", Modifier.offset(y = PhoneHomeTokens.starShift).size(PhoneHomeTokens.tileStar), tint = PhoneHomeTokens.starEdge)
                InkuIcon("btn-star-filled", Modifier.size(PhoneHomeTokens.tileStar), tint = PhoneHomeTokens.star)
            }
        }
        if (series.count > 1) {
            Text(
                strings.works(series.count),
                Modifier.align(Alignment.BottomEnd).padding(PhoneHomeTokens.markInset).background(PhoneHomeTokens.badge, CircleShape)
                    .padding(horizontal = PhoneHomeTokens.badgeSide, vertical = PhoneHomeTokens.badgeEnd),
                color = PhoneHomeTokens.badgeInk,
                style = MaterialTheme.typography.labelSmall.copy(fontSize = PhoneHomeTokens.badgeText.scaled(), lineHeight = PhoneHomeTokens.badgeLine.scaled()),
                maxLines = 1,
            )
        }
    }
}

/** The works behind the newest one, opaque so that the two do not show through each other. */
@Composable
private fun Modifier.stacked(): Modifier {
    val paper = MaterialTheme.colorScheme.background
    val ink = MaterialTheme.colorScheme.onBackground
    val near = ink.copy(alpha = PhoneHomeTokens.STACK_NEAR).compositeOver(paper)
    val far = ink.copy(alpha = PhoneHomeTokens.STACK_FAR).compositeOver(paper)
    return drawBehind {
        val inset = PhoneHomeTokens.stackInset.toPx()
        listOf(far to 2, near to 1).forEach { (color, depth) ->
            val shift = PhoneHomeTokens.stackStep.toPx() * depth
            drawRoundRect(color, Offset(inset + shift, inset - shift), Size(size.width - inset * 2, size.height - inset * 2),
                CornerRadius(PhoneHomeTokens.corner.toPx()))
        }
    }
}

/** The saved picture over the whole square; the words beside it name the work. */
@Composable
private fun Thumbnail(work: HistoryListItem) {
    val context = LocalContext.current
    val picture by produceState<ImageBitmap?>(null, work.id, work.renderHash, work.thumbnailPath) {
        value = HistoryThumbnailCache.get(context, work.renderHash ?: work.id, work.thumbnailPath)
    }
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceVariant)) {
        picture?.let { Image(it, contentDescription = null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
    }
}
