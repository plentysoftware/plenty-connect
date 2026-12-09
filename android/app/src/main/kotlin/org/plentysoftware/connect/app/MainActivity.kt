package org.plentysoftware.connect.app

import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.activity.result.contract.ActivityResultContracts
import org.plentysoftware.PlentyApps
import org.plentysoftware.connect.ConnectAutoJoinActivity
import org.plentysoftware.connect.ConnectFamily
import org.plentysoftware.connect.ConnectTrust
import org.plentysoftware.share.PlentyScanActivity
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyBottomBar
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import org.fossify.commons.activities.BaseSimpleActivity
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance

/**
 * Plenty Connect on the phone (0.22.0: in the web page's shape). Four tabs, named as on the web page's side menu:
 *
 *  - Home: the server and you, and the Plenty apps on this phone (Restock too). Tap one for its page (Sync now,
 *    Resync, Open, Leave for this app only). Join them all in one go.
 *  - Apps: which apps sync for the household. Admins turn them on and off on each app's page.
 *  - People: who's on the server. Admins add, change and remove people and their devices.
 *  - Server: Home Assistant, Download data, Recently deleted, Backups and the server's Settings, as on the web page.
 *    People who aren't admins see their own: what they deleted, their own download, and whether Home Assistant is linked.
 *
 * Before this phone joins, there's only the welcome and the join card, with no tabs.
 */
class MainActivity : ConnectBaseActivity() {
    private lateinit var top: PlentyTopBar
    private lateinit var list: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var tabs: PlentyBottomBar
    private var tab = HOME
    private var hello: kotlinx.serialization.json.JsonObject? = null
    private var problem: String? = null
    private var checking = false
    /** 0.22.0: what each app on this phone says through its door (joined, last synced), by package. */
    private val status = HashMap<String, ConnectFamily.Status?>()
    /** Admins: the server's apps (names, what they keep, on or off), from the web page's own route. */
    private var serverApps: List<kotlinx.serialization.json.JsonObject>? = null

    /** Join once: what happened to each app, by package (the words, and how it went). */
    private val appState = LinkedHashMap<String, Pair<String, AppState>>()

    private enum class AppState { WAITING, JOINED, PROBLEM }
    private var queue = ArrayList<Pair<String, String>>() // package to its join link
    private var joinedNow = 0
    private var alreadyNow = 0

    private val joinOne = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val pkg = queue.removeFirstOrNull()?.first
        if (pkg != null) {
            val already = r.data?.getBooleanExtra(ConnectAutoJoinActivity.EXTRA_ALREADY, false) == true
            appState[pkg] = when {
                r.resultCode == RESULT_OK && already -> (getString(R.string.cn_app_already) to AppState.JOINED).also { alreadyNow++ }
                r.resultCode == RESULT_OK -> (getString(R.string.cn_app_joined) to AppState.JOINED).also { joinedNow++ }
                else -> getString(R.string.cn_app_failed, r.data?.getStringExtra(ConnectAutoJoinActivity.EXTRA_PROBLEM) ?: getString(R.string.cn_app_old)) to AppState.PROBLEM
            }
        }
        draw()
        nextJoin()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = savedInstanceState?.getString(KEY_TAB) ?: HOME
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        root.addView(top)
        list = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(PlentyUi.dp(context, 16), PlentyUi.dp(context, 12), PlentyUi.dp(context, 16), PlentyUi.dp(context, 32))
        }
        scroll = ScrollView(this).apply { addView(list) }
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        tabs = PlentyBottomBar(this)
        tabs.onSelect = { id ->
            tab = id
            scroll.scrollTo(0, 0)
            draw()
            if (id != HOME) loadServerApps()
        }
        tabs.onReselect = { scroll.smoothScrollTo(0, 0) }
        root.addView(tabs, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        setContentView(root)
        TwoStep.reset()
        // first open: the same welcome as every Plenty app (its last step is joining the server)
        org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(KEY_TAB, tab)
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        tabs.colour()
        val bar = PlentyTheme.shownBarColor(this)
        window.setStatusBarAppearance(bar)
        window.setNavigationBarAppearance(bar)
        window.decorView.setBackgroundColor(getProperBackgroundColor())
        draw()
        check()
    }

    private fun check() {
        if (!Api.client(this).isJoined || checking) return
        checking = true
        // the shared hello: this phone's group (so the server shows this app on the same device as the phone's other
        // Plenty apps) and which install this is (a reinstall takes over from the old one); then each app's own word on
        // how it's doing, through its door
        org.fossify.commons.helpers.ensureBackgroundThread {
            val (out, p) = try {
                Api.client(this).hello() to null
            } catch (e: Exception) {
                null to Api.problem(this, e).text
            }
            val st = installedApps().associate { (pkg, _) -> pkg to ConnectFamily.status(this, pkg) }
            runOnUiThread {
                checking = false
                if (out != null) hello = out
                problem = p
                status.clear()
                status.putAll(st)
                if (!isDestroyed) {
                    draw()
                    if (tab != HOME) loadServerApps()
                }
            }
        }
    }

    /** Admins: the server's list of apps (names, what each keeps, on or off), for the Apps tab. */
    private fun loadServerApps() {
        if (!admin) return
        Api.call(this, "GET", "/api/v1/web/apps") { out, _ ->
            if (out != null) {
                serverApps = out.list("apps")
                if (!isDestroyed && tab == APPS) draw()
            }
        }
    }

    private val admin get() = hello.obj("you").obj("person").bool("admin")

    // ------------------------------------------------------------------ drawing

    private fun draw() {
        list.removeAllViews()
        top.clearActions()
        val client = Api.client(this)
        if (!client.isJoined) {
            top.setTitle(getString(R.string.app_name))
            top.setSubtitle(null)
            top.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.cn_settings)) { openSettings() }
            tabs.visibility = android.view.View.GONE
            card(getString(R.string.cn_start_title), getString(R.string.cn_start_body)) {
                button(it, getString(R.string.cn_start_scan), true) { PlentyScanActivity.start(this, PlentyScanActivity.JOIN) }
                it.addView(small(getString(R.string.cn_start_no_server)))
            }
            return
        }
        tabs.visibility = android.view.View.VISIBLE
        if (tabs.selected == null || tabs.selected != tab) {
            tabs.setTabs(listOf(
                PlentyBottomBar.Tab(HOME, org.fossify.commons.R.drawable.plenty_ic_home, getString(R.string.cn_tab_home)),
                PlentyBottomBar.Tab(APPS, R.drawable.cn_ic_apps, getString(R.string.cn_tab_apps)),
                PlentyBottomBar.Tab(PEOPLE, R.drawable.cn_ic_people, getString(R.string.cn_tab_people)),
                PlentyBottomBar.Tab(SERVER, R.drawable.cn_ic_server, getString(R.string.cn_tab_server)),
            ), select = tab)
            tabs.select(tab)
        }
        val you = client.personName ?: ""
        val house = client.serverName ?: getString(R.string.app_name)
        top.setSubtitle(if (admin) getString(R.string.cn_top_admin, house, you) else getString(R.string.cn_top_you, house, you))
        if (tab == HOME) top.addAction(org.fossify.commons.R.drawable.plenty_ic_sync, getString(R.string.cn_refresh)) { check() }
        top.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.cn_settings)) { openSettings() }
        when (tab) {
            APPS -> drawApps()
            PEOPLE -> drawPeople()
            SERVER -> drawServer()
            else -> drawHome()
        }
    }

    private fun openSettings() = startActivity(Intent(this, ConnectSettingsActivity::class.java))

    private fun drawHome() {
        val client = Api.client(this)
        top.setTitle(getString(R.string.app_name))
        // the server
        card(when {
            problem != null -> getString(R.string.cn_home_problem)
            hello == null -> getString(R.string.cn_status_checking)
            else -> getString(R.string.cn_home_connected)
        }, null) { c ->
            val line = when {
                problem != null -> getString(R.string.cn_status_problem, problem)
                hello == null -> null
                else -> {
                    val people = (hello?.get("people") as? JsonArray)?.size ?: 0
                    getString(R.string.cn_status_ok_short, hello.str("version") ?: "?") + if (people > 0) " · " + resources.getQuantityString(R.plurals.cn_status_people, people, people) else ""
                }
            }
            if (line != null) c.addView(small(line + if (client.isEncrypted) "  ·  " + getString(R.string.cn_status_encrypted) else ""))
            // the server's addresses, in the same words as Settings and the join code
            client.home?.let { c.addView(small(getString(R.string.cn_home_line, it))) }
            client.away?.let { c.addView(small(getString(R.string.cn_away_line, it))) }
        }

        // the apps on this phone, each with its page; join the rest in one go
        val apps = installedApps()
        val joinedHere = hello.obj("you").list("apps").mapNotNull { it.str("app") }.map { it.removePrefix("org.plentysoftware.").removeSuffix(".debug") }.toSet()
        label(getString(R.string.cn_home_apps))
        card(null, null) { c ->
            if (apps.isEmpty()) {
                c.addView(small(getString(R.string.cn_apps_none)))
                return@card
            }
            apps.forEach { (pkg, name) ->
                val key = PlentyApps.id(pkg).substringAfterLast('.')
                val st = status[pkg]
                val (words, state) = appState[pkg] ?: when {
                    st?.joined == true || key in joinedHere -> (if ((st?.lastSync ?: 0) > 0) getString(R.string.cn_app_synced_when, PlentyUi.ago(this, st!!.lastSync)) else getString(R.string.cn_app_already)) to AppState.JOINED
                    else -> getString(R.string.cn_app_waiting) to AppState.WAITING
                }
                c.addView(appRow(pkg, name, words, state) { AppPageActivity.open(this, pkg = pkg) })
            }
            // only the ones that aren't joined yet (joining one that is just says so)
            val waiting = apps.map { it.first }.filter { pkg -> status[pkg]?.joined != true && PlentyApps.id(pkg).substringAfterLast('.') !in joinedHere }
            if (waiting.isNotEmpty() || appState.isNotEmpty()) {
                val words = if (waiting.size == 1) getString(R.string.cn_apps_join_one, apps.first { it.first == waiting[0] }.second) else getString(R.string.cn_apps_join)
                button(c, words, true) { joinAll(waiting.ifEmpty { apps.map { it.first } }) }
            }
        }
    }

    private fun drawApps() {
        top.setTitle(getString(R.string.cn_tab_apps))
        val on = hello.obj("apps")
        list.addView(small(getString(R.string.cn_apps_tab_info)).apply { setPadding(PlentyUi.dp(context, 4), 0, PlentyUi.dp(context, 4), PlentyUi.dp(context, 8)) })
        // admins: the server's own list (names, what each keeps); everyone else: the switches hello says
        val rows: List<Triple<String, String, String?>> = serverApps?.map { Triple(it.str("key") ?: "", it.str("name") ?: "", it.str("syncs")) }
            ?: AppPageActivity.NAMES.map { (k, n) -> Triple(k, n, null) }
        val isOn = { key: String -> serverApps?.firstOrNull { it.str("key") == key }?.bool("on") ?: (on == null || on.bool(key)) }
        val yes = rows.filter { isOn(it.first) }
        val no = rows.filterNot { isOn(it.first) }
        if (yes.isNotEmpty()) {
            label(getString(R.string.cn_apps_on_count, yes.size, rows.size))
            card(null, null) { c -> yes.forEach { (k, n, syncs) -> c.addView(serverAppRow(k, n, syncs, true)) } }
        }
        if (no.isNotEmpty()) {
            label(getString(R.string.cn_apps_more))
            card(null, null) { c -> no.forEach { (k, n, syncs) -> c.addView(serverAppRow(k, n, syncs, false)) } }
        }
    }

    private fun drawPeople() {
        top.setTitle(getString(R.string.cn_tab_people))
        val me = hello.obj("you").obj("person").str("id")
        val people = hello.list("people")
        label(resources.getQuantityString(R.plurals.cn_status_people, people.size, people.size))
        card(null, null) { c ->
            people.forEach { p ->
                val id = p.str("id") ?: ""
                val name = if (id == me) getString(R.string.cn_you, p.str("name") ?: "?") else p.str("name") ?: "?"
                val sub = if (p.bool("admin")) getString(R.string.cn_admin_yes) else getString(R.string.cn_person_not_admin)
                c.addView(rowView(name, sub, R.drawable.cn_ic_people, tappable = admin) { open(AdminActivity.PERSON + id) })
            }
        }
        if (admin) {
            card(null, null) { c ->
                c.addView(rowView(getString(R.string.cn_phones), null, R.drawable.cn_ic_device) { open(AdminActivity.PHONES) })
                c.addView(rowView(getString(R.string.cn_people_manage), null, org.fossify.commons.R.drawable.plenty_ic_person) { open(AdminActivity.PEOPLE) })
            }
        } else {
            list.addView(small(getString(R.string.cn_people_not_admin)).apply { setPadding(PlentyUi.dp(context, 4), PlentyUi.dp(context, 4), PlentyUi.dp(context, 4), 0) })
        }
    }

    private fun drawServer() {
        top.setTitle(getString(R.string.cn_tab_server))
        val ha = hello.obj("ha")
        val haWords = if (ha?.bool("connected") == true) getString(R.string.cn_ha_linked) else getString(R.string.cn_ha_not_linked)
        if (admin) {
            label(getString(R.string.cn_tab_server))
            card(null, null) { c ->
                c.addView(rowView(getString(R.string.cn_ha), haWords, org.fossify.commons.R.drawable.plenty_ic_home) { open(AdminActivity.HA) })
                c.addView(rowView(getString(R.string.cn_download), null, R.drawable.cn_ic_download) { open(AdminActivity.DOWNLOAD) })
                c.addView(rowView(getString(R.string.cn_deleted), null, org.fossify.commons.R.drawable.plenty_ic_bin) { open(AdminActivity.DELETED) })
                c.addView(rowView(getString(R.string.cn_backups), null, org.fossify.commons.R.drawable.plenty_ic_backup) { open(AdminActivity.BACKUPS) })
                c.addView(rowView(getString(R.string.cn_server_settings), null, R.drawable.cn_ic_server) { open(AdminActivity.SERVER_SETTINGS) })
            }
            label(getString(R.string.cn_web_title))
            card(null, null) { c ->
                c.addView(rowView(getString(R.string.cn_web_scan), getString(R.string.cn_web_short), R.drawable.cn_ic_qr) { PlentyScanActivity.start(this, PlentyScanActivity.SIGNIN) })
            }
        } else {
            // not an admin: your own things, and how Home Assistant is (nothing to change)
            label(getString(R.string.cn_server_yours))
            card(null, null) { c ->
                c.addView(rowView(getString(R.string.cn_ha), haWords, org.fossify.commons.R.drawable.plenty_ic_home, tappable = false) {})
                c.addView(rowView(getString(R.string.cn_download), getString(R.string.cn_download_yours), R.drawable.cn_ic_download) { MineActivity.open(this, MineActivity.DOWNLOAD) })
                c.addView(rowView(getString(R.string.cn_deleted), getString(R.string.cn_deleted_yours), org.fossify.commons.R.drawable.plenty_ic_bin) { MineActivity.open(this, MineActivity.DELETED) })
            }
            list.addView(small(getString(R.string.cn_server_not_admin)).apply { setPadding(PlentyUi.dp(context, 4), PlentyUi.dp(context, 4), PlentyUi.dp(context, 4), 0) })
        }
        list.addView(small(getString(if (Api.client(this).isEncrypted) R.string.cn_server_encrypted else R.string.cn_server_storage)).apply {
            setPadding(PlentyUi.dp(context, 4), PlentyUi.dp(context, 16), PlentyUi.dp(context, 4), 0)
        })
    }

    private fun open(pageId: String) = org.plentysoftware.settings.PlentySettingsScreen.open(this, AdminActivity::class.java, pageId)

    // ------------------------------------------------------------------ pieces

    /** A label between cards, as on settings pages. */
    private fun label(text: String) {
        list.addView(PlentyUi.text(this, text.uppercase(), 0.8f, Ui.secondary(this, getProperBackgroundColor()), bold = true).apply {
            letterSpacing = 0.06f
            setPadding(PlentyUi.dp(context, 6), PlentyUi.dp(context, 10), PlentyUi.dp(context, 6), PlentyUi.dp(context, 6))
            androidx.core.view.ViewCompat.setAccessibilityHeading(this, true)
        })
    }

    private fun card(title: String?, body: String?, fill: (LinearLayout) -> Unit) {
        val c = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val v = if (title == null) 4 else 16
            setPadding(PlentyUi.dp(context, if (title == null) 4 else 18), PlentyUi.dp(context, v), PlentyUi.dp(context, if (title == null) 4 else 18), PlentyUi.dp(context, v))
            PlentyUi.card(this, 20)
        }
        if (title != null) c.addView(PlentyUi.text(this, title, 1.15f, bold = true).apply { androidx.core.view.ViewCompat.setAccessibilityHeading(this, true) })
        if (body != null) c.addView(PlentyUi.text(this, body, 0.92f, Ui.secondary(this)).apply { setPadding(0, PlentyUi.dp(context, 4), 0, PlentyUi.dp(context, 6)) })
        fill(c)
        list.addView(c, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = PlentyUi.dp(this@MainActivity, 12) })
    }

    /** A second line on a card: a colour that reads on the card (worked out, not faded). */
    private fun small(t: String) = PlentyUi.text(this, t, 0.85f, Ui.secondary(this)).apply { setPadding(0, PlentyUi.dp(context, 4), 0, 0) }

    private fun button(holder: LinearLayout, label: String, main: Boolean, onClick: () -> Unit) {
        holder.addView(Ui.button(this, label, main, onClick), LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = PlentyUi.dp(this@MainActivity, 10)
            leftMargin = PlentyUi.dp(this@MainActivity, 10)
            rightMargin = PlentyUi.dp(this@MainActivity, 10)
            bottomMargin = PlentyUi.dp(this@MainActivity, 8)
        })
    }

    /** One row: an icon on a tile, its name, a second line, and a chevron when it opens something. */
    private fun rowView(title: String, sub: String?, icon: Int, tappable: Boolean = true, onClick: () -> Unit): LinearLayout {
        val pic = ImageView(this).apply {
            setImageResource(icon)
            val accent = PlentyTheme.readableAccent(PlentyTheme.buttonColor(context), PlentyUi.cardColor(context), true)
            imageTintList = ColorStateList.valueOf(accent)
            background = PlentyUi.rounded(context, PlentyTheme.mix(accent, PlentyUi.cardColor(context), 0.85f), 11)
            val pad = PlentyUi.dp(context, 8)
            setPadding(pad, pad, pad, pad)
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        return row(pic, title, sub, tappable, onClick)
    }

    /** An app on this phone: its own icon, its name and how it's doing. */
    private fun appRow(pkg: String, name: String, words: String, state: AppState, onClick: () -> Unit): LinearLayout {
        val pic = ImageView(this).apply {
            try {
                setImageDrawable(packageManager.getApplicationIcon(pkg))
            } catch (_: Exception) {
                setImageResource(R.drawable.cn_ic_apps)
            }
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val r = row(pic, name, words, true, onClick)
        if (state == AppState.PROBLEM) (r.getChildAt(1) as? LinearLayout)?.getChildAt(1)?.let { (it as? android.widget.TextView)?.setTextColor(PlentyTheme.readableAccent(0xFFC62828.toInt(), PlentyUi.cardColor(this), true)) }
        return r
    }

    /** An app on the server (the Apps tab): its icon if it's on this phone, its name, what it keeps, on or off. */
    private fun serverAppRow(key: String, name: String, syncs: String?, on: Boolean): LinearLayout {
        val pkg = installedApps().firstOrNull { PlentyApps.id(it.first).substringAfterLast('.') == key || AppPageActivity.keyOf(it.first) == key }?.first
        val pic = ImageView(this).apply {
            try {
                if (pkg != null) setImageDrawable(packageManager.getApplicationIcon(pkg)) else setImageResource(R.drawable.cn_ic_apps)
            } catch (_: Exception) {
                setImageResource(R.drawable.cn_ic_apps)
            }
            if (pkg == null) {
                val accent = PlentyTheme.readableAccent(PlentyTheme.buttonColor(context), PlentyUi.cardColor(context), true)
                imageTintList = ColorStateList.valueOf(accent)
                background = PlentyUi.rounded(context, PlentyTheme.mix(accent, PlentyUi.cardColor(context), 0.85f), 11)
                val pad = PlentyUi.dp(context, 8)
                setPadding(pad, pad, pad, pad)
            }
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val sub = syncs?.replaceFirstChar { it.uppercase() } ?: getString(if (on) R.string.cn_app_on else R.string.cn_app_off_short)
        return row(pic, name, sub, true) { AppPageActivity.open(this, key = key, pkg = pkg) }
    }

    private fun row(pic: ImageView, title: String, sub: String?, tappable: Boolean, onClick: () -> Unit): LinearLayout {
        val faint = Ui.secondary(this)
        return LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = PlentyUi.dp(context, 56)
            setPadding(PlentyUi.dp(context, 12), PlentyUi.dp(context, 8), PlentyUi.dp(context, 12), PlentyUi.dp(context, 8))
            addView(pic, LinearLayout.LayoutParams(PlentyUi.dp(context, 38), PlentyUi.dp(context, 38)).apply { marginEnd = PlentyUi.dp(context, 14) })
            val texts = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
            texts.addView(PlentyUi.text(context, title, 1f, bold = true))
            if (!sub.isNullOrEmpty()) texts.addView(PlentyUi.text(context, sub, 0.85f, faint))
            addView(texts, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            contentDescription = listOfNotNull(title, sub).joinToString(", ")
            if (tappable) {
                addView(ImageView(context).apply {
                    setImageResource(org.fossify.commons.R.drawable.ic_chevron_right_vector)
                    imageTintList = ColorStateList.valueOf(faint)
                    importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }, LinearLayout.LayoutParams(PlentyUi.dp(context, 20), PlentyUi.dp(context, 20)))
                isClickable = true
                isFocusable = true
                val out = android.util.TypedValue()
                context.theme.resolveAttribute(android.R.attr.selectableItemBackground, out, true)
                setBackgroundResource(out.resourceId)
                setOnClickListener { onClick() }
            } else {
                isFocusable = true
            }
        }
    }

    // ------------------------------------------------------------------ join once

    /** The other Plenty apps on this phone (Restock too), each with its name. Debug builds go with debug builds. */
    private fun installedApps(): List<Pair<String, String>> {
        val debug = packageName.endsWith(".debug")
        return PlentyApps.SYNCING.mapNotNull { id ->
            val pkg = if (debug) "$id.debug" else id
            try {
                val info = packageManager.getApplicationInfo(pkg, 0)
                // Restock has its own signing key: only the real one (its pinned key) is listed
                if (id == PlentyApps.RESTOCK && !ConnectTrust.trusts(this, pkg)) return@mapNotNull null
                pkg to packageManager.getApplicationLabel(info).toString()
            } catch (_: PackageManager.NameNotFoundException) {
                null
            }
        }
    }

    private fun joinAll(packages: List<String>) {
        if (queue.isNotEmpty()) return
        packages.forEach { appState[it] = getString(R.string.cn_app_joining) to AppState.WAITING }
        joinedNow = 0
        alreadyNow = 0
        draw()
        Api.call(this, "POST", "/api/v1/join-codes", Api.obj("apps" to JsonArray(packages.map { JsonPrimitive(PlentyApps.id(it)) }))) { out, p ->
            if (out == null) {
                packages.forEach { appState[it] = getString(R.string.cn_app_failed, p?.text ?: getString(R.string.cn_err_unknown)) to AppState.PROBLEM }
                draw()
                return@call
            }
            val codes = out.obj("codes")
            queue = ArrayList(packages.mapNotNull { pkg -> codes.str(PlentyApps.id(pkg))?.let { pkg to it } })
            nextJoin()
        }
    }

    private fun nextJoin() {
        val (pkg, link) = queue.firstOrNull() ?: run {
            if (joinedNow + alreadyNow > 0) Ui.done(this, getString(R.string.cn_apps_done, joinedNow, alreadyNow))
            check()
            return
        }
        // 0.22.0: Restock joins through its door (it has no join screen of the family's kind)
        if (PlentyApps.id(pkg) == PlentyApps.RESTOCK) {
            val device = org.plentysoftware.connect.Connect.deviceName()
            org.fossify.commons.helpers.ensureBackgroundThread {
                val problem = ConnectFamily.joinThroughDoor(this, pkg, link, device, org.plentysoftware.connect.Connect.syncMinutes(this))
                runOnUiThread {
                    queue.removeFirstOrNull()
                    appState[pkg] = if (problem == null) (getString(R.string.cn_app_joined) to AppState.JOINED).also { joinedNow++ } else getString(R.string.cn_app_failed, problem) to AppState.PROBLEM
                    if (!isDestroyed) draw()
                    nextJoin()
                }
            }
            return
        }
        val intent = Intent(ConnectAutoJoinActivity.ACTION).setPackage(pkg)
            .putExtra(ConnectAutoJoinActivity.EXTRA_LINK, link)
            .putExtra(ConnectAutoJoinActivity.EXTRA_DEVICE_NAME, org.plentysoftware.connect.Connect.deviceName())
        try {
            joinOne.launch(intent)
        } catch (_: Exception) {
            queue.removeFirstOrNull()
            appState[pkg] = getString(R.string.cn_app_old) to AppState.PROBLEM
            draw()
            nextJoin()
        }
    }

    private companion object {
        const val KEY_TAB = "tab"
        const val HOME = "home"
        const val APPS = "apps"
        const val PEOPLE = "people"
        const val SERVER = "server"
    }
}

/** Every Plenty Connect screen: Fossify's base screen with Plenty Connect's name and icon. */
abstract class ConnectBaseActivity : BaseSimpleActivity() {
    override fun getAppIconIDs() = arrayListOf(R.mipmap.ic_launcher)
    override fun getAppLauncherName() = getString(R.string.app_launcher_name)
    override fun getRepositoryName() = null

    /** Whether this screen asks about two-step sign-ins while it's open (the see-through sign-in screen doesn't). */
    protected open val asksTwoStep = true

    override fun onResume() {
        super.onResume()
        if (asksTwoStep) TwoStep.resumed(this)
    }

    override fun onPause() {
        TwoStep.paused(this)
        super.onPause()
    }
}

