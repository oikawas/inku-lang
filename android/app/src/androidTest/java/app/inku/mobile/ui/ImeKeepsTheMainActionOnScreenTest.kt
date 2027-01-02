package app.inku.mobile.ui

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.lifecycle.ViewModelProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import app.inku.mobile.MainActivity
import app.inku.mobile.ui.phone.PhoneSheet
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ImeKeepsTheMainActionOnScreenTest {
    @get:Rule val ui = createAndroidComposeRule<MainActivity>()

    @Test fun drawRemainsVisibleWhileWriting() {
        val activity = ui.activity
        ui.runOnIdle {
            ViewModelProvider(activity)[InkuViewModel::class.java].phone.navigation.openSheet(PhoneSheet.Make)
        }
        ui.waitUntil(10_000) { ui.onAllNodesWithTag("PhoneMake:Words").fetchSemanticsNodes().isNotEmpty() }
        ui.onNodeWithTag("PhoneMake:Words").performClick().performTextInput("赤い線を描く")
        ui.onNodeWithTag("PhoneMake:Words").assertIsFocused()
        ui.onNodeWithTag("PhoneMake:Draw").assertIsEnabled().assertIsDisplayed()
    }
}
