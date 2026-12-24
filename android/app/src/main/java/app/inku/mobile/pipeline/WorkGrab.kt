package app.inku.mobile.pipeline

/** Fractions of the paper's width and height. */
data class GrabBox(val left: Double, val top: Double, val right: Double, val bottom: Double)

/** What moves with one hold: the instruction lines and the drawn instructions, their box, and how far they may go. */
data class GrabPiece(
    val lines: List<Int>,
    val instructions: List<Int>,
    val box: GrabBox,
    val dx: ClosedRange<Double>,
    val dy: ClosedRange<Double>,
)

/** One thing of a picture that can be held. [together] contains [alone], and equals it when nothing comes along. */
data class GrabUnit(val id: Int, val title: String?, val text: String, val alone: GrabPiece, val together: GrabPiece)

/** The things that can be moved; [picked] is the id of the one under the finger. */
class GrabFound(val units: List<GrabUnit>, val picked: Int?)

/** The picture in the order it is painted: under the held thing, the thing itself, and over it. SVG. */
class GrabLayers(val below: String?, val held: String, val above: String?)

sealed interface GrabTo {
    data class By(val dx: Double, val dy: Double) : GrabTo

    /** One of the nine places, for the middle of the lines [about]. */
    data class Place(val at: String, val about: List<Int>) : GrabTo
}

/** The core's own name of why it does not do this. */
class GrabRefused(val reason: String) : Exception(reason)
