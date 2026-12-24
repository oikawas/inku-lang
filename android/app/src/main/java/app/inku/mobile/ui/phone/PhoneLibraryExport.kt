package app.inku.mobile.ui.phone

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.inku.mobile.data.workpack.WorkPackSpool
import app.inku.mobile.data.workpack.WorkPackTooLarge
import java.io.OutputStream
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * 「全部の作品を書き出す…」. The pack is gathered in the cache first, so that one
 * that is too large is refused before a file is made, then its place is asked
 * and it is written there. What was gathered goes away however this ends.
 */
internal class PhoneLibraryExport(private val scope: CoroutineScope, private val gather: suspend () -> WorkPackSpool?) {
    enum class Step { Gathering, Choosing, Writing }

    sealed interface Outcome {
        data class Written(val works: Int) : Outcome
        data object NoWorks : Outcome
        data object TooLarge : Outcome
        data class Failed(val error: Throwable?) : Outcome
    }

    /** Null while no export is under way. */
    var step by mutableStateOf<Step?>(null)
        private set
    var outcome by mutableStateOf<Outcome?>(null)
        private set

    private var job: Job? = null
    private var spool: WorkPackSpool? = null

    /** [choose] opens the window that asks for the place; its answer comes to [write]. */
    fun start(choose: () -> Unit) {
        if (step != null) return
        run(Step.Gathering) {
            // Kept from inside: an answer that a stop overtakes would be lost with its files.
            withContext(Dispatchers.IO) { spool = gather() }
            if (spool == null) return@run Outcome.NoWorks
            step = Step.Choosing
            choose()
            null
        }
    }

    /** [open] is null when no place was chosen. */
    fun write(open: (() -> OutputStream)?) {
        if (open == null) return stop()
        val gathered = spool
        if (step != Step.Choosing || gathered == null) {
            // The app was started again under the window: what it had gathered is gone.
            if (step == null) outcome = Outcome.Failed(null)
            return
        }
        run(Step.Writing) {
            withContext(Dispatchers.IO) { open().use { output -> gathered.writeTo(output) { ensureActive() } } }
            Outcome.Written(gathered.works)
        }
    }

    fun stop() {
        job?.cancel()
        // A step under way ends by itself, in [run].
        if (step == Step.Choosing) end(null)
    }

    /** A null answer goes on. */
    private fun run(next: Step, block: suspend CoroutineScope.() -> Outcome?) {
        step = next
        outcome = null
        job = scope.launch {
            var ended: Outcome? = null
            var goesOn = false
            try {
                ended = block()
                goesOn = ended == null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: WorkPackTooLarge) {
                ended = Outcome.TooLarge
            } catch (error: Exception) {
                ended = Outcome.Failed(error)
            } finally {
                if (!goesOn) end(ended)
            }
        }
    }

    private fun end(how: Outcome?) {
        spool?.close()
        spool = null
        step = null
        outcome = how
    }
}
