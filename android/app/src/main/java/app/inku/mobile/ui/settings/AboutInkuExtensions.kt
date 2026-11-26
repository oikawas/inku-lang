package app.inku.mobile.ui.settings

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors

data class ThirdPartyNoticeItem(
    val name: String,
    val license: String,
    val note: String,
)

internal val THIRD_PARTY_NOTICES: List<ThirdPartyNoticeItem> = listOf(
    ThirdPartyNoticeItem("Jetpack Compose & AndroidX", "Apache-2.0", "UI toolkit, Activity, Lifecycle, Navigation, Room, Security"),
    ThirdPartyNoticeItem("Kotlin & kotlinx.coroutines", "Apache-2.0", "Language runtime and structured concurrency"),
    ThirdPartyNoticeItem("OkHttp", "Apache-2.0", "HTTP client for remote model providers"),
    ThirdPartyNoticeItem("resvg / usvg / tiny-skia", "MPL-2.0 / BSD-3-Clause", "SVG rasterization inside the shared Rust core"),
    ThirdPartyNoticeItem("Three.js (DDL 3D Viewer)", "MIT", "Interactive 3D view asset bundle"),
    ThirdPartyNoticeItem("LiteRT / MediaPipe", "Apache-2.0", "On-device local model inference runtime"),
)

@Composable
internal fun AboutInkuExtendedSections(
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish
    var thirdPartyOpen by remember { mutableStateOf(false) }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(Dimens.spaceL),
    ) {
        AboutCard(
            title = if (isEn) "Concept" else "コンセプト",
            body = if (isEn) {
                "inku turns short descriptions or photos into structured drawing instructions (DDL), compiles a deterministic score, and renders abstract brushwork as vector art."
            } else {
                "inku は短い言葉や写真から指示書（DDL）と楽譜を組み立て、筆致と色の調和から抽象画を描くアプリです。"
            },
        )

        AboutCard(
            title = if (isEn) "Glossary" else "用語集",
            body = if (isEn) {
                "• Description: the words you write.\n" +
                    "• Instructions (DDL): normalized drawing sentences.\n" +
                    "• Sketch from life: an intermediate observation step before writing DDL.\n" +
                    "• Refine: vary layout, color, ground, tool, or model from a saved work.\n" +
                    "• Series (Lineage): parent-child history of revisions.\n" +
                    "• Wild: lift stroke limits for freer brushwork."
            } else {
                "・記述：作者が書く言葉。\n" +
                    "・指示書（DDL）：絵を描くための正規化された文。\n" +
                    "・写生：記述から指示書を書く前の観察メモ。\n" +
                    "・推敲：保存済み作品から配置・色・地・画材・モデルを変えて練り直すこと。\n" +
                    "・系譜：親作品から派生した世代のつながり。\n" +
                    "・Wild（筆致制限を外す）：筆致の上限を緩めて自由に描く設定。"
            },
        )

        AboutCard(
            title = if (isEn) "Author & Project" else "作者・プロジェクト",
            body = if (isEn) {
                "inku is designed and built with a shared Rust core across Web, Apple, and Android so the same instructions render the same artwork everywhere."
            } else {
                "inku は Web・Apple・Android で共通の Rust コアを共有し、同じ指示書からどの環境でも同じ作品を再現できるように作られています。"
            },
        )

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
        ) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Text(
                    if (isEn) "Third-party notices" else "第三者ライセンス",
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Medium,
                )
                Text(
                    if (isEn) {
                        "Open-source libraries and components used by inku Android."
                    } else {
                        "inku Android が利用しているオープンソースライブラリとコンポーネントの一覧です。"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(
                    onClick = { thirdPartyOpen = true },
                    shape = RoundedCornerShape(Dimens.radiusCard),
                ) {
                    Text(if (isEn) "View notices (${THIRD_PARTY_NOTICES.size})" else "ライセンス一覧を見る（${THIRD_PARTY_NOTICES.size}件）")
                }
            }
        }
    }

    if (thirdPartyOpen) {
        ThirdPartyNoticesDialog(onDismiss = { thirdPartyOpen = false })
    }
}

@Composable
private fun AboutCard(title: String, body: String) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(Dimens.radiusCard),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(Dimens.hairline, LocalInkuColors.current.cardHairline),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(Dimens.spaceL),
            verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
        ) {
            Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
            Text(body, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun ThirdPartyNoticesDialog(onDismiss: () -> Unit) {
    val isEn = LocalUiLanguage.current.isEnglish
    val strings = LocalStrings.current
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize().padding(Dimens.spaceL),
            shape = RoundedCornerShape(Dimens.radiusCard),
            color = MaterialTheme.colorScheme.surface,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(Dimens.spaceL),
                verticalArrangement = Arrangement.spacedBy(Dimens.spaceM),
            ) {
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        if (isEn) "Third-party notices" else "第三者ライセンス",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = onDismiss) { Text(strings.close) }
                }
                THIRD_PARTY_NOTICES.forEachIndexed { index, entry ->
                    if (index > 0) HorizontalDivider(color = LocalInkuColors.current.cardHairline)
                    Column(verticalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
                        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                entry.name,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                entry.license,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                        Text(
                            entry.note,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}
