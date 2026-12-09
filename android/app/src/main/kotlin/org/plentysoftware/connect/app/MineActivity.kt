package org.plentysoftware.connect.app

import android.app.Activity
import android.os.Bundle
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.serialization.json.JsonObject
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * 0.22.0: your own things on the server, for people who aren't admins (the Server tab): what you deleted in the last
 * 30 days, to put back, and a download of everything that's yours. Nothing of anyone else's, and nothing to change on
 * the server.
 */
class MineActivity : ConnectBaseActivity() {
    private lateinit var screen: PlentySettingsScreen
    private var deleted: JsonObject? = null
    private var problem: String? = null
    private var pending: ByteArray? = null

    private val saveFile = registerForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        val bytes = pending
        pending = null
        if (uri != null && bytes != null) ensureBackgroundThread {
            val ok = try {
                contentResolver.openOutputStream(uri)?.use { it.write(bytes) } != null
            } catch (_: Exception) {
                false
            }
            runOnUiThread { if (ok) Ui.done(this, s(R.string.cn_download_saved)) else Ui.problem(this, s(R.string.cn_download), s(R.string.cn_download_not_saved)) }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
        if (intent.getStringExtra(PlentySettingsScreen.EXTRA_PAGE) != DOWNLOAD) load()
    }

    private fun s(id: Int) = getString(id)
    private fun s(id: Int, vararg a: Any) = getString(id, *a)

    private fun load() {
        Api.call(this, "GET", "/api/v1/mine/deleted") { out, p ->
            deleted = out
            problem = if (out == null) p?.text ?: s(R.string.cn_err_unknown) else null
            if (!isDestroyed) screen.draw()
        }
    }

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN, DELETED -> deletedPage(id)
        DOWNLOAD -> downloadPage()
        else -> null
    }

    private fun deletedPage(id: String): SettingsPage {
        val l = deleted
        val sections = when {
            problem != null -> listOf(SettingsSection(null, listOf(SettingsRow.Note(s(R.string.cn_failed, problem!!)))))
            l == null -> listOf(SettingsSection(null, listOf(SettingsRow.Note(s(R.string.cn_loading)))))
            else -> listOf(
                SettingsSection(null, listOf(SettingsRow.Note(s(R.string.cn_deleted_yours_info)))),
                SettingsSection(null, l.list("items").map { it2 ->
                    val name = if (it2.bool("hidden")) s(R.string.cn_private_thing) else it2.str("name") ?: "?"
                    val left = ((it2.long("deleted") ?: 0) + 30L * 86_400_000 - System.currentTimeMillis()).coerceAtLeast(0) / 86_400_000
                    SettingsRow.Action(name, value = { "${it2.str("kind") ?: ""} · " + resources.getQuantityString(R.plurals.cn_days_left, left.toInt(), left.toInt()) }) { a ->
                        PlentyDialogs.show(a, s(R.string.cn_deleted_back), s(R.string.cn_deleted_back_sure, name), s(R.string.cn_deleted_back), {
                            Api.call(this, "POST", "/api/v1/mine/deleted/restore", Api.obj("c" to (it2.str("c") ?: ""), "id" to (it2.str("id") ?: ""))) { out, p ->
                                if (out == null) Ui.problem(this, s(R.string.cn_deleted), p?.text ?: s(R.string.cn_err_unknown)) else Ui.done(this, s(R.string.cn_deleted_back_done, name))
                                load()
                            }
                        }, s(org.fossify.commons.R.string.cancel))
                    }
                }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_deleted_none))) }),
            )
        }
        return SettingsPage(id, s(R.string.cn_deleted), org.fossify.commons.R.drawable.plenty_ic_bin, s(R.string.cn_deleted_yours_desc), sections)
    }

    private fun downloadPage(): SettingsPage = SettingsPage(
        DOWNLOAD, s(R.string.cn_download), R.drawable.cn_ic_download, s(R.string.cn_download_yours_desc), listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_download_everything), info = s(R.string.cn_download_yours_info), icon = R.drawable.cn_ic_download) { a -> download(a) },
            )),
        ),
    )

    private fun download(a: Activity) {
        Ui.done(a, s(R.string.cn_download_getting, s(R.string.cn_download_everything)))
        ensureBackgroundThread {
            val bytes = try {
                Api.client(this).download("/api/v1/mine/download/all")
            } catch (e: Exception) {
                val p = Api.problem(this, e)
                runOnUiThread { if (!isDestroyed) Ui.problem(this, s(R.string.cn_download), p.text) }
                null
            } ?: return@ensureBackgroundThread
            runOnUiThread {
                pending = bytes
                saveFile.launch("plenty-mine-" + SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date()) + ".zip")
            }
        }
    }

    companion object {
        const val DELETED = "deleted"
        const val DOWNLOAD = "download"

        fun open(activity: Activity, pageId: String) = PlentySettingsScreen.open(activity, MineActivity::class.java, pageId)
    }
}
