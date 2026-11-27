package app.inku.mobile.ui.camera

/** The words on the saved original photo of a work drawn from the camera. */
internal data class CameraOriginalPhotoWords(
    val label: String,
    val enlarge: String,
    val close: String,
)

internal fun cameraOriginalPhotoWords(isJapanese: Boolean): CameraOriginalPhotoWords =
    if (isJapanese) {
        CameraOriginalPhotoWords("元の写真", "元の写真を拡大", "閉じる")
    } else {
        CameraOriginalPhotoWords("Original photo", "Enlarge original photo", "Close")
    }
