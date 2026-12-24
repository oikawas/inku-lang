package app.inku.mobile.ui.phone

import android.content.pm.ActivityInfo
import android.os.Handler
import android.os.Looper
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.LifecycleStartEffect

/**
 * Who lets the screen turn. The work and its exhibit follow each other, so a
 * page that leaves waits one turn of the main loop: when the next one has taken
 * over by then, the screen does not swing upright in between.
 */
internal class PhoneTurning(private val later: (() -> Unit) -> Unit) {
    private var owner: Any? = null

    /** Allows the turn; the answer gives it back. */
    fun allow(turn: (Int) -> Unit): () -> Unit {
        val mine = Any()
        owner = mine
        turn(ActivityInfo.SCREEN_ORIENTATION_USER)
        return {
            later {
                if (owner === mine) {
                    owner = null
                    turn(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT)
                }
            }
        }
    }
}

private val turning = PhoneTurning { Handler(Looper.getMainLooper()).post(it) }

/** The phone may lie on its side while this page is on screen; behind another app and on every other page it is upright. */
@Composable
internal fun PhoneAllowsLandscape() {
    val activity = LocalActivity.current ?: return
    LifecycleStartEffect(activity) {
        val giveBack = turning.allow { activity.requestedOrientation = it }
        onStopOrDispose { giveBack() }
    }
}

/** The screen stays on and the system bars are away while this page is on screen. */
@Composable
internal fun PhoneWholeScreen() {
    val view = LocalView.current
    val window = LocalActivity.current?.window
    DisposableEffect(view, window) {
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        val behavior = bars?.systemBarsBehavior
        view.keepScreenOn = true
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose {
            view.keepScreenOn = false
            bars?.show(WindowInsetsCompat.Type.systemBars())
            if (behavior != null) bars.systemBarsBehavior = behavior
        }
    }
}
