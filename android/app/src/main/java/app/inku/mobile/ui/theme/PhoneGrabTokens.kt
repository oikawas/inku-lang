package app.inku.mobile.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Moving the things of a picture on the phone's work page, which is black in both themes. */
internal object PhoneGrabTokens {
    /** How far from a thing a finger still takes it. */
    val reach = 14.dp

    /** The light around the held thing, outside its colored one. */
    val rim = Color(0xD9FFFFFF)
    /** The frame that stands for the held thing until its pictures are drawn. */
    val frameStroke = 2.dp
    val frameHalo = 8.dp
    val frameCorner = 4.dp
    const val HALO_ALPHA = 0.35f

    val bandInset = 22.dp
    val bandVertical = 10.dp
    val bandGap = 8.dp
    val button = 44.dp
    val buttonGap = 10.dp
    val buttonSide = 12.dp
    val scopeGap = 4.dp
    val scopeInset = 3.dp
    val scopeGround = Color(0x1FFFFFFF)
    val scopeChosen = Color(0x3DFFFFFF)
    val cancel = Color(0x29FFFFFF)
    val keep = Color(0xFFFFFFFF)
    val keepInk = Color(0xFF000000)
    val spinner = 20.dp
    val spinnerStroke = 2.dp
    const val DISABLED = 0.4f

    /** Why nothing was taken, over the picture. */
    val refusalGround = Color(0xB8000000)
    val refusalCorner = 18.dp
    val refusalInset = 14.dp
    val refusalSide = 16.dp
    val refusalVertical = 10.dp

    val listInset = 16.dp
    val listBottom = 32.dp
    val row = 48.dp
}
