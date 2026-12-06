package org.plentysoftware.connect.app

import android.app.Activity
import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectClient
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * Talking to the server from the app. Every request is signed with this phone's key and goes over the encrypted
 * link (ConnectClient). The admin side uses the same routes as the web page: the server lets an admin's phone
 * use them, and nobody else's.
 */
object Api {
    fun client(context: Context) = Connect.client(context)

    /**
     * What went wrong, in words for people: [code] is the server's error code (which field was wrong, "name-taken",
     * "slow"...), [status] its HTTP status (0 when the server wasn't reached).
     */
    class Problem(val code: String?, val status: Int, val text: String) {
        override fun toString() = text
    }

    /** Runs [path] in the background; [done] gets the answer or the problem, on the main thread. */
    fun call(activity: Activity, method: String, path: String, body: JsonElement? = null, done: (JsonObject?, Problem?) -> Unit) {
        ensureBackgroundThread {
            val (out, problem) = try {
                (client(activity).call(method, path, body) as? JsonObject ?: JsonObject(emptyMap())) to null
            } catch (e: Exception) {
                null to problem(activity, e)
            }
            activity.runOnUiThread {
                if (!activity.isDestroyed) done(out, problem)
            }
        }
    }

    /** [e] in plain words: the cases the app words itself (see [wordsFor]), otherwise the server's own message. */
    fun problem(context: Context, e: Exception): Problem {
        val ce = e as? ConnectClient.ConnectException
        val code = ce?.code
        val status = ce?.status ?: 0
        val own = wordsFor(code, status)
        val text = when {
            own != null -> context.getString(own)
            !e.message.isNullOrBlank() -> e.message!!
            else -> context.getString(R.string.cn_err_unknown)
        }
        return Problem(code, status, text)
    }

    /**
     * The answers the app explains in its own words (0.20.0 servers): the encrypted link is needed (400 box), the app
     * is too old for the server's signatures (426), the name is taken (409), too many tries for now (429). Null:
     * the server's own message says it well enough.
     */
    fun wordsFor(code: String?, status: Int): Int? = when {
        status == 426 || code == "update-app" -> R.string.cn_err_update_app
        status == 400 && code == "box" -> R.string.cn_err_box
        code == "name-taken" -> R.string.cn_err_name_taken
        status == 429 || code == "slow" -> R.string.cn_err_slow
        else -> null
    }

    fun obj(vararg pairs: Pair<String, Any?>) = JsonObject(pairs.associate { (k, v) -> k to json(v) })

    @Suppress("UNCHECKED_CAST")
    fun json(v: Any?): JsonElement = when (v) {
        null -> JsonNull
        is JsonElement -> v
        is String -> JsonPrimitive(v)
        is Number -> JsonPrimitive(v)
        is Boolean -> JsonPrimitive(v)
        is Map<*, *> -> JsonObject((v as Map<String, Any?>).mapValues { json(it.value) })
        is List<*> -> JsonArray(v.map { json(it) })
        else -> JsonPrimitive(v.toString())
    }
}

fun JsonObject?.str(k: String): String? = (this?.get(k) as? JsonPrimitive)?.contentOrNull
fun JsonObject?.bool(k: String): Boolean = (this?.get(k) as? JsonPrimitive)?.booleanOrNull ?: false
fun JsonObject?.long(k: String): Long? = (this?.get(k) as? JsonPrimitive)?.longOrNull
fun JsonObject?.int(k: String): Int? = (this?.get(k) as? JsonPrimitive)?.intOrNull
fun JsonObject?.obj(k: String): JsonObject? = this?.get(k) as? JsonObject
fun JsonObject?.list(k: String): List<JsonObject> = (this?.get(k) as? JsonArray)?.mapNotNull { it as? JsonObject } ?: emptyList()
fun JsonObject?.strings(k: String): List<String> = (this?.get(k) as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull } ?: emptyList()
fun JsonElement.asObj(): JsonObject? = this as? JsonObject
