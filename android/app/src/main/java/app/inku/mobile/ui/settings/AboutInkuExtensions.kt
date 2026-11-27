package app.inku.mobile.ui.settings

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalInkuColors

/**
 * The concept, glossary and project cards of "About inku".
 *
 * There is no third-party list here: a hand-written list named six libraries
 * as if it were every dependency (2026-11-27). The release notices are built
 * from the dependency inventory by `android/scripts/build_release_notices.py`;
 * a list on this screen should show that output, not a copy of it.
 */
@Composable
internal fun AboutInkuExtendedSections(
    modifier: Modifier = Modifier,
) {
    val isEn = LocalUiLanguage.current.isEnglish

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
