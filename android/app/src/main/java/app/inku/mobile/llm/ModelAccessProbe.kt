package app.inku.mobile.llm

import app.inku.mobile.data.catalogRequest
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** An explicit check of whether Ollama Cloud has retired one model: `/api/show` only, no key and no model call. */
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
}
