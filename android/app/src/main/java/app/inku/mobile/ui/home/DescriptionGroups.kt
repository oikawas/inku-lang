package app.inku.mobile.ui.home

import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONArray
import org.json.JSONObject

/**
 * "Group by description" is the core's `description_groups`, as on Server,
 * Web and Swift: the key is taken from the whole `source_text` (else `input`),
 * image works and works with no description stay out, and groups and their
 * members come back newest first. A group of one is shown (`min_items` 1).
 *
 * `at` is the work's save time, `created_at` in milliseconds: the Server's
 * `history.at` (a work pack carries it as `at`), which starring or trashing
 * does not move, unlike `updated_at`.
 */
internal fun descriptionGroupsRequest(
    items: List<HistoryListItem>,
    facts: Map<String, DescriptionGroupFacts>,
): JSONObject {
    val rows = JSONArray()
    items.forEach { item ->
        val fact = facts[item.id]
        rows.put(
            JSONObject()
                .put("id", item.id)
                .put("input", item.originalInput)
                .put("source_text", fact?.sourceText ?: JSONObject.NULL)
                // The core reads only whether it is present, as Swift's "image" does.
                .put("image_provenance", if (fact?.imageWork == true) "image" else JSONObject.NULL)
                .put("at", item.createdAt)
                .put("starred", item.starred)
                .put("for_revision", item.forRevision),
        )
    }
    return JSONObject().put("action", "group").put("items", rows).put("min_items", 1)
}

/** The heading: the first line, up to 48 characters, of the group's newest work's description. */
internal fun descriptionGroupTitle(item: HistoryListItem, fact: DescriptionGroupFacts?): String =
    (fact?.sourceText ?: item.originalInput).trim().lineSequence().firstOrNull()?.take(48).orEmpty()

internal fun descriptionGroupsFromAnswer(
    answer: JSONObject,
    items: List<HistoryListItem>,
    facts: Map<String, DescriptionGroupFacts>,
): List<LibraryItemGroup> {
    check(answer.optString("outcome") == "ok") { "description_groups_failed: $answer" }
    val byId = items.associateBy { it.id }
    val groups = answer.getJSONArray("groups")
    return (0 until groups.length()).map { index ->
        val group = groups.getJSONObject(index)
        val anchor = byId.getValue(group.getString("anchor_id"))
        val memberIds = group.getJSONArray("member_ids")
        LibraryItemGroup(
            key = group.getString("key"),
            title = descriptionGroupTitle(anchor, facts[anchor.id]),
            items = (0 until memberIds.length()).map { byId.getValue(memberIds.getString(it)) },
        )
    }
}

internal fun groupLibraryItemsByDescription(
    items: List<HistoryListItem>,
    facts: Map<String, DescriptionGroupFacts>,
    core: (ByteArray) -> ByteArray = NativePipelineBridge::descriptionGroups,
): List<LibraryItemGroup> {
    val answer = JSONObject(core(descriptionGroupsRequest(items, facts).toString().toByteArray(Charsets.UTF_8)).decodeToString())
    return descriptionGroupsFromAnswer(answer, items, facts)
}
