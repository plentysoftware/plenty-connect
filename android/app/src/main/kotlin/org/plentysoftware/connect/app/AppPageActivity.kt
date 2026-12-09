package org.plentysoftware.connect.app

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.PlentyApps
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectAutoJoinActivity
import org.plentysoftware.connect.ConnectFamily
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi

/**
 * 0.22.0: one app's page, from Home (an app on this phone) or Apps (an app on the server). As the web page's page for
 * each app, with what only this phone can do:
 *
 *  - How it's doing on this phone (asked through its door): joined as whom, on which household, when it last synced,
 *    what it keeps on the server, and whether the household has it turned on.
 *  - Sync now and Resync (a forced resync: everything fetched again and sent again, matched so nothing doubles,
 *    nothing deleted). Hidden, never greyed out, for an app too old to do them.
 *  - Open the app. Join it, if it isn't joined. Leave Plenty Connect for this app only.
 *  - Admins: the household's switch for it, its phones, and its own pages (the household's calendars, Music…).
 */
class AppPageActivity : ConnectBaseActivity() {
    private lateinit var screen: PlentySettingsScreen
    private val key get() = intent.getStringExtra(EXTRA_KEY) ?: intent.getStringExtra(EXTRA_PKG)?.let { keyOf(it) } ?: ""
    private val pkg get() = intent.getStringExtra(EXTRA_PKG)
    private var status: ConnectFamily.Status? = null
    private var statusAsked = false
    private var hello: JsonObject? = null
    private var server: JsonObject? = null
    private var busy: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
        load()
    }

    private fun s(id: Int) = getString(id)
    private fun s(id: Int, vararg a: Any) = getString(id, *a)
    private val cancel get() = s(org.fossify.commons.R.string.cancel)
    private val admin get() = hello.obj("you").obj("person").bool("admin")
    private val installed get() = pkg?.let { p ->
        try {
            packageManager.getApplicationInfo(p, 0)
            true
        } catch (_: Exception) {
            false
        }
    } == true
    private val name: String get() = server.str("name") ?: pkg?.takeIf { installed }?.let { ConnectFamily.appName(this, it) } ?: NAMES[key] ?: key

    private fun load() {
        ensureBackgroundThread {
            val st = pkg?.takeIf { installed }?.let { ConnectFamily.status(this, it) }
            val h = try {
                Api.client(this).hello()
            } catch (_: Exception) {
                null
            }
            runOnUiThread {
                status = st
                statusAsked = true
                if (h != null) hello = h
                if (!isDestroyed) screen.draw()
                if (admin) loadServer()
            }
        }
    }

    private fun loadServer() {
        Api.call(this, "GET", "/api/v1/web/apps") { out, _ ->
            server = out.list("apps").firstOrNull { it.str("key") == key }
            if (!isDestroyed) screen.draw()
        }
    }

    private fun page(id: String): SettingsPage? {
        if (id != PlentySettingsScreen.MAIN) return null
        val st = status
        val joined = st?.joined == true
        val on = server?.let { it.bool("on") } ?: hello.obj("apps")?.let { it.bool(key) } ?: true
        val syncs = pkg?.takeIf { installed }?.let { ConnectFamily.whatItSyncs(this, it) } ?: server.str("syncs")?.replaceFirstChar { it.uppercase() }
        val sections = ArrayList<SettingsSection>()

        // how it's doing on this phone
        if (installed) {
            val rows = ArrayList<SettingsRow>()
            rows += SettingsRow.Action(s(R.string.cn_page_status), tappable = false, value = {
                when {
                    !statusAsked -> s(R.string.cn_loading)
                    st == null -> s(R.string.cn_page_old)
                    joined -> s(R.string.cn_page_joined_as, st.person ?: "?", st.house ?: s(R.string.app_name))
                    else -> s(R.string.cn_app_waiting)
                }
            }) {}
            if (joined) rows += SettingsRow.Action(s(R.string.cn_page_last), tappable = false, value = {
                st!!.lastSync.takeIf { it > 0 }?.let { PlentyUi.ago(this, it).toString() } ?: s(R.string.cn_never)
            }) {}
            if (!st?.problem.isNullOrBlank() && joined) rows += SettingsRow.Note(s(R.string.cn_page_problem, st!!.problem!!))
            if (!syncs.isNullOrBlank()) rows += SettingsRow.Action(s(R.string.cn_page_syncs), tappable = false, value = { syncs }) {}
            rows += SettingsRow.Action(s(R.string.cn_page_household), tappable = false, value = { s(if (on) R.string.cn_app_on else R.string.cn_app_off_short) }) {}
            if (!on) rows += SettingsRow.Note(s(R.string.cn_page_off_note))
            sections += SettingsSection(null, rows)

            // what you can do from here
            val acts = ArrayList<SettingsRow>()
            if (joined && ConnectFamily.SYNC in st!!.can) acts += SettingsRow.Action(s(R.string.cn_page_sync), icon = org.fossify.commons.R.drawable.plenty_ic_sync, value = { busy?.takeIf { it == ConnectFamily.SYNC }?.let { s(R.string.cn_page_syncing) } }) { a ->
                run(a, ConnectFamily.SYNC, s(R.string.cn_page_sync_done, name))
            }
            if (joined && ConnectFamily.RESYNC in st!!.can) acts += SettingsRow.Action(s(R.string.cn_page_resync), info = s(R.string.cn_page_resync_info), icon = R.drawable.cn_ic_download, value = { busy?.takeIf { it == ConnectFamily.RESYNC }?.let { s(R.string.cn_page_syncing) } }) { a ->
                PlentyDialogs.show(a, s(R.string.cn_page_resync_title, name), s(R.string.cn_page_resync_info), s(R.string.cn_page_resync), {
                    run(a, ConnectFamily.RESYNC, s(R.string.cn_page_resync_done, name))
                }, cancel)
            }
            if (!joined && statusAsked && on) acts += SettingsRow.Action(s(R.string.cn_page_join, name), icon = org.fossify.commons.R.drawable.plenty_ic_sync) { a -> join(a) }
            acts += SettingsRow.Action(s(R.string.cn_page_open, name), icon = R.drawable.cn_ic_apps) { a ->
                pkg?.let { packageManager.getLaunchIntentForPackage(it) }?.let { a.startActivity(it) }
            }
            sections += SettingsSection(null, acts)
        } else if (pkg == null) {
            sections += SettingsSection(null, listOfNotNull(
                if (!syncs.isNullOrBlank()) SettingsRow.Action(s(R.string.cn_page_syncs), tappable = false, value = { syncs }) {} else null,
                SettingsRow.Action(s(R.string.cn_page_household), tappable = false, value = { s(if (on) R.string.cn_app_on else R.string.cn_app_off_short) }) {},
                SettingsRow.Note(s(R.string.cn_page_not_here, NAMES[key] ?: name)),
            ))
        }

        // admins: the household's switch, its phones and its own pages
        if (admin && server != null) {
            val sv = server!!
            val rows = ArrayList<SettingsRow>()
            rows += SettingsRow.Toggle(s(R.string.cn_page_on), s(R.string.cn_page_on_info), get = { sv.bool("on") }, set = { want ->
                fun go() = Api.call(this, "PUT", "/api/v1/web/apps/$key", Api.obj("on" to want)) { out, p ->
                    if (out == null) Ui.problem(this, name, p?.text ?: s(R.string.cn_err_unknown))
                    loadServer()
                }
                if (want) go() else PlentyDialogs.show(this, s(R.string.cn_app_off_title, name), s(R.string.cn_app_off_sure), s(R.string.cn_app_off), { go() }, cancel, { screen.draw() })
            }, summary = { sv.obj("wanted")?.str("name")?.let { s(R.string.cn_app_wanted, it) } })
            val devices = sv.list("devices")
            sections += SettingsSection(s(R.string.cn_page_for_household), rows)
            sections += SettingsSection(s(R.string.cn_page_devices), devices.map { d ->
                SettingsRow.Action(d.str("name") ?: "?", tappable = false, value = {
                    listOfNotNull(d.str("person"), d.long("synced")?.let { PlentyUi.ago(this, it).toString() }).joinToString(" · ")
                }) {}
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_page_no_devices))) })
            val pages = AdminActivity.pagesFor(key)
            if (pages.isNotEmpty()) sections += SettingsSection(s(R.string.cn_page_admin), pages.map { (title, pageId) ->
                SettingsRow.Action(s(title), icon = R.drawable.cn_ic_server) { a -> PlentySettingsScreen.open(a, AdminActivity::class.java, pageId) }
            })
        }

        // leaving, for this app only
        if (installed && joined) sections += SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_page_leave, name), danger = true) { a ->
            PlentyDialogs.show(a, s(R.string.cn_page_leave, name), s(R.string.cn_page_leave_sure, name), s(R.string.cn_page_leave_yes), { leave(a) }, cancel)
        }))
        return SettingsPage(PlentySettingsScreen.MAIN, name, R.drawable.cn_ic_apps, syncs ?: s(R.string.cn_page_desc), sections)
    }

    /** Sync now or Resync, through the app's door. It runs on in the app; this says it started (or why it didn't). */
    private fun run(a: Activity, method: String, started: String) {
        val p = pkg ?: return
        busy = method
        screen.draw()
        ensureBackgroundThread {
            val problem = ConnectFamily.syncThrough(this, p, method)
            runOnUiThread {
                busy = null
                if (isDestroyed) return@runOnUiThread
                if (problem == null) Ui.done(a, started) else Ui.problem(a, name, problem)
                load()
            }
        }
    }

    /** Joins this one app: a code from the server, handed to the app (Restock through its door, the rest by its join screen). */
    private fun join(a: Activity) {
        val p = pkg ?: return
        Api.call(this, "POST", "/api/v1/join-codes", Api.obj("apps" to JsonArray(listOf(JsonPrimitive(PlentyApps.id(p)))))) { out, problem ->
            val link = out.obj("codes").str(PlentyApps.id(p))
            if (link == null) {
                Ui.problem(a, name, problem?.text ?: s(R.string.cn_err_unknown))
                return@call
            }
            if (PlentyApps.id(p) == PlentyApps.RESTOCK) {
                ensureBackgroundThread {
                    val no = ConnectFamily.joinThroughDoor(this, p, link, Connect.deviceName(), Connect.syncMinutes(this))
                    runOnUiThread {
                        if (no == null) Ui.done(a, s(R.string.cn_app_joined)) else Ui.problem(a, name, no)
                        load()
                    }
                }
            } else try {
                startActivity(Intent(ConnectAutoJoinActivity.ACTION).setPackage(p)
                    .putExtra(ConnectAutoJoinActivity.EXTRA_LINK, link)
                    .putExtra(ConnectAutoJoinActivity.EXTRA_DEVICE_NAME, Connect.deviceName()))
            } catch (_: Exception) {
                Ui.problem(a, name, s(R.string.cn_app_old))
            }
        }
    }

    /** This app leaves Plenty Connect; what it has stays on the phone, and what it sent stays on the server. */
    private fun leave(a: Activity) {
        val p = pkg ?: return
        ensureBackgroundThread {
            val ok = try {
                a.contentResolver.call(android.net.Uri.parse("content://$p.plentyconnect"), "leave", null, null)?.getBoolean("ok") == true
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                if (ok) Ui.done(a, s(R.string.cn_page_left, name)) else Ui.problem(a, name, s(R.string.cn_app_old))
                load()
            }
        }
    }

    companion object {
        const val EXTRA_KEY = "app_key"
        const val EXTRA_PKG = "app_pkg"

        /** The server's app names, for people who aren't admins (admins get them from the server). As in apps.mjs. */
        val NAMES = linkedMapOf(
            "calendar" to "Calendar", "notes" to "Notes", "todo" to "To Do", "talk" to "Talk", "restock" to "Restock",
            "recipes" to "Recipes", "wallet" to "Wallet", "budget" to "Budget", "pricetracker" to "Price Tracker",
            "music" to "Music", "maps" to "Maps", "plants" to "Plants", "clock" to "Clock", "recorder" to "Voice Recorder",
            "warranty" to "Warranty", "weather" to "Weather", "mail" to "Mail", "files" to "Files", "gallery" to "Gallery",
        )

        /** The server's key for an app on this phone (Phone, Messages and Contacts are Talk's). */
        fun keyOf(pkg: String): String = when (val k = PlentyApps.id(pkg).substringAfterLast('.')) {
            "phone", "messages", "contacts" -> "talk"
            else -> k
        }

        fun open(activity: Activity, key: String? = null, pkg: String? = null) {
            activity.startActivity(org.plentysoftware.security.PlentyInside.mark(Intent(activity, AppPageActivity::class.java).apply {
                key?.let { putExtra(EXTRA_KEY, it) }
                pkg?.let { putExtra(EXTRA_PKG, it) }
            }))
        }
    }
}
