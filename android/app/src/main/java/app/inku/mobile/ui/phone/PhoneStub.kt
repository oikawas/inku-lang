package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import app.inku.mobile.ui.i18n.LocalStrings
import app.inku.mobile.ui.i18n.LocalUiLanguage
import app.inku.mobile.ui.i18n.phoneSeamStrings
import app.inku.mobile.ui.theme.PhoneSeamTokens

/** A page not built yet: it can be left, and says so. Goes with the last page that uses it. */
@Composable
internal fun PhoneStubPage(name: String, onBack: () -> Unit) {
    val strings = phoneSeamStrings(LocalUiLanguage.current)
    Column(
        modifier = Modifier.fillMaxSize().safeDrawingPadding().padding(PhoneSeamTokens.pageInset).testTag("PhonePage:$name"),
        verticalArrangement = Arrangement.spacedBy(PhoneSeamTokens.gap),
    ) {
        TextButton(onClick = onBack) { Text(LocalStrings.current.back) }
        Text(strings.notBuiltYet, style = MaterialTheme.typography.bodyLarge)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PhoneStubSheet(name: String, onClose: () -> Unit) {
    ModalBottomSheet(onDismissRequest = onClose) {
        Text(
            phoneSeamStrings(LocalUiLanguage.current).notBuiltYet,
            modifier = Modifier.fillMaxWidth().padding(PhoneSeamTokens.pageInset).testTag("PhoneSheet:$name"),
            style = MaterialTheme.typography.bodyLarge,
        )
    }
}
