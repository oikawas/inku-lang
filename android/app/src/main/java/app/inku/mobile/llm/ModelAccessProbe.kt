package app.inku.mobile.llm

import app.inku.mobile.data.catalogRequest
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Whether Ollama Cloud has retired a model: `/api/show` only, no key and no model call. Used by the list refetch. */
internal object ModelAccessProbe {
    suspend fun checkDetailed(baseUrl: String, model: String,
        today: String = java.time.LocalDate.now(java.time.ZoneOffset.UTC).toString(),
        openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
    ): JSONObject = withContext(Dispatchers.IO) {
        ProviderUrlValidator.validateRemoteBaseUrl(baseUrl)
        val origin = baseUrl.trimEnd('/').removeSuffix("/v1")
        val show = runCatching {
            val connection = openConnection(URL("$origin/api/show"))
            try {
                configureRemoteConnection(connection, "POST", null, 20_000)
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
                connection.setRequestProperty("Accept", "application/json")
                connection.outputStream.use { it.write(JSONObject().put("model", model).toString().toByteArray(Charsets.UTF_8)) }
                val status = connection.responseCode
                val body = if (status == 410) connection.errorStream?.bufferedReader()?.use { reader ->
                    val buffer = CharArray(2048)
                    val count = reader.read(buffer)
                    if (count > 0) String(buffer, 0, count) else ""
                }.orEmpty() else ""
                catalogRequest("access_probe", JSONObject().put("stage", "show").put("status", status).put("text", body)
                    .put("today", today)).getJSONObject("answer")
            } finally { connection.disconnect() }
        }.getOrDefault(JSONObject())
        show
    }

    /** Every model once, at most [limit] at a time; a failed or unsettled one is left out. */
    suspend fun checkAll(baseUrl: String, models: List<String>, limit: Int,
        today: String = java.time.LocalDate.now(java.time.ZoneOffset.UTC).toString(),
        openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
    ): Map<String, JSONObject> = coroutineScope {
        val gate = Semaphore(maxOf(1, limit))
        models.map { id ->
            async { gate.withPermit { id to runCatching { checkDetailed(baseUrl, id, today, openConnection) }.getOrDefault(JSONObject()) } }
        }.awaitAll().filter { it.second.length() != 0 }.toMap()
    }
}
