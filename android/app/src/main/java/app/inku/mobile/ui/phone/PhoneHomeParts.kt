package app.inku.mobile.ui.phone

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import app.inku.mobile.ui.theme.PhoneHomeTokens

/** The one filled button of a phone screen: 「作る」 on the library, 「描く」 in its window (Swift `PhoneMainButtonLabel`). */
@Composable
internal fun PhoneMainButton(text: String, onClick: () -> Unit, height: Dp, side: Dp, modifier: Modifier = Modifier, enabled: Boolean = true, lift: Dp = PhoneHomeTokens.none) {
    val ink = MaterialTheme.colorScheme.onBackground
    val paper = MaterialTheme.colorScheme.background
    Button(
        onClick = onClick,
        modifier = modifier.heightIn(min = height),
        enabled = enabled,
        shape = CircleShape,
        colors = ButtonDefaults.buttonColors(containerColor = ink, contentColor = paper,
            disabledContainerColor = ink.copy(alpha = PhoneHomeTokens.MAIN_DISABLED), disabledContentColor = paper),
        elevation = ButtonDefaults.buttonElevation(defaultElevation = lift),
        contentPadding = PaddingValues(horizontal = side),
    ) { Text(text, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold) }
}
