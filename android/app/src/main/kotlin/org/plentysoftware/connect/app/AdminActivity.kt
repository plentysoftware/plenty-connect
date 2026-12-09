package org.plentysoftware.connect.app

import android.app.Activity
import android.os.Bundle
import android.text.format.DateUtils
import android.text.format.Formatter
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.serialization.json.JsonObject
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.settings.ColourDialog
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.choose
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Running the server from the phone, for admins: the same settings as the server's web page, as Plenty settings
 * pages. What's on them comes from the server (the web page's own routes, signed by this phone), and every change
 * goes straight back to it.
 *
 * The main page follows the web page's Settings order and the family's grouping: People and devices, the household's
 * things, what the server does for the Plenty apps (Home Assistant, Music, Plants, Warranties, Maps), the server
 * (its address and updates), Privacy and security (two-step sign-in, signing in with a phone from away, your
 * passphrase), then Your data (Recently deleted, Backups, Download data).
 */
class AdminActivity : ConnectBaseActivity() {
    private lateinit var screen: PlentySettingsScreen
    private val data = HashMap<String, JsonObject>()
    private val loading = HashSet<String>()
    private val problems = HashMap<String, String>()
    private var pendingDownload: ByteArray? = null
    /** Whose data Download gets: a person's id, or null for everyone. */
    private var downloadWho: String? = null
    private var whoPicked = false

    private val pickMap = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) uploadMap(uri) }

    private val saveFile = registerForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        val bytes = pendingDownload
        pendingDownload = null
        if (uri != null && bytes != null) {
            ensureBackgroundThread {
                val ok = try {
                    contentResolver.openOutputStream(uri)?.use { it.write(bytes) } != null
                } catch (_: Exception) {
                    false
                }
                runOnUiThread {
                    if (ok) Ui.done(this, s(R.string.cn_download_saved)) else Ui.problem(this, s(R.string.cn_download), s(R.string.cn_download_not_saved))
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        // fresh from the server each time a page is shown
        data.clear()
        problems.clear()
        screen.onResume()
    }

    private fun s(id: Int) = getString(id)
    private fun s(id: Int, vararg a: Any) = getString(id, *a)
    private val cancel get() = s(org.fossify.commons.R.string.cancel)

    // ------------------------------------------------------------------ loading and changing

    /** The server's answer for [key] (a GET path), loading it first if need be (the page redraws when it comes). */
    private fun get(key: String): JsonObject? {
        data[key]?.let { return it }
        if (key !in loading && key !in problems) {
            loading.add(key)
            Api.call(this, "GET", key) { out, p ->
                loading.remove(key)
                if (out != null) data[key] = out else problems[key] = p?.text ?: s(R.string.cn_err_unknown)
                screen.draw()
            }
        }
        return null
    }

    private fun forget(keys: List<String>) = keys.forEach { data.remove(it); problems.remove(it) }

    /** A change: sends it, then reloads what it touched and redraws. What went wrong is said in a dialog. */
    private fun change(method: String, path: String, body: JsonObject? = null, reload: List<String> = listOf(OVERVIEW), then: (JsonObject) -> Unit = {}) {
        Api.call(this, method, path, body) { out, p ->
            if (out == null) {
                Ui.problem(this, s(R.string.cn_admin), p?.text ?: s(R.string.cn_err_unknown))
            } else {
                then(out)
            }
            forget(reload)
            screen.draw()
        }
    }

    /**
     * A change made in a [Form]: what went wrong stays in the form, by its box (the server's error code names the box),
     * and the form closes once the server says yes.
     */
    private fun form(
        title: String, intro: String?, fields: List<Field>, yes: String,
        method: String, path: String, reload: List<String> = listOf(OVERVIEW),
        codes: Map<String, String> = emptyMap(),
        body: (Map<String, String>) -> JsonObject,
        then: (JsonObject) -> Unit = {},
    ) {
        Form.show(this, title, intro, fields, yes, codes) { values, back ->
            Api.call(this, method, path, body(values)) { out, p ->
                back(p)
                if (out != null) {
                    forget(reload)
                    screen.draw()
                    then(out)
                }
            }
        }
    }

    /** A dangerous change, asked first. */
    private fun sure(a: Activity, title: String, text: String, yes: String, go: () -> Unit) {
        PlentyDialogs.show(a, title, text, yes, go, cancel)
    }

    /** A note while a page waits for the server, or what went wrong. */
    private fun waiting(key: String): List<SettingsSection> =
        listOf(SettingsSection(null, listOf(SettingsRow.Note(problems[key]?.let { s(R.string.cn_failed, it) } ?: s(R.string.cn_loading)))))

    private fun ago(ms: Long?): String = if (ms == null || ms <= 0) s(R.string.cn_never)
    else DateUtils.getRelativeTimeSpanString(ms, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString()

    private fun note(text: String) = SettingsSection(null, listOf(SettingsRow.Note(text)))

    // ------------------------------------------------------------------ pages

    private fun page(id: String): SettingsPage? = when {
        id == PlentySettingsScreen.MAIN -> main()
        id == PEOPLE -> people()
        id.startsWith(PERSON) -> person(id.removePrefix(PERSON))
        id == BIN -> bin()
        id.startsWith(BIN_PERSON) -> binPerson(id.removePrefix(BIN_PERSON))
        id == PHONES -> phones()
        id.startsWith(PHONE) -> phone(id.removePrefix(PHONE))
        id.startsWith(HOUSE) -> house(id.removePrefix(HOUSE))
        id.startsWith(ITEM) -> item(id.removePrefix(ITEM))
        id == HA -> ha()
        id == MUSIC -> music()
        id == PLANTS -> plants()
        id == WARRANTIES -> warranties()
        id == PARCELS -> parcels()
        id == SESSIONS -> sessions()
        id.startsWith(FEED) -> feed(id.removePrefix(FEED))
        id == LINKS -> links()
        id.startsWith(LINK) -> link(id.removePrefix(LINK))
        id == BACKUPS -> backups()
        id == DELETED -> deleted()
        id == APPS -> apps()
        id == SERVER_SETTINGS -> serverSettings()
        id == RESTOCK -> restock()
        id.startsWith(RESTOCK_PHONE) -> restockPhone(id.removePrefix(RESTOCK_PHONE))
        id.startsWith(PUBLIC) -> publicLink(id.removePrefix(PUBLIC))
        id == MAPS -> maps()
        id == ADDRESSES -> addresses()
        id == DOWNLOAD -> download(id)
        id.startsWith("$DOWNLOAD:") -> {
            if (!whoPicked) downloadWho = id.removePrefix("$DOWNLOAD:")
            whoPicked = true
            download(id)
        }
        else -> null
    }

    private fun main(): SettingsPage {
        val o = get(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else listOfNotNull(
            SettingsSection(
                s(R.string.cn_people_label), listOf(
                    SettingsRow.Page(s(R.string.cn_people), org.fossify.commons.R.drawable.plenty_ic_person, PEOPLE, summary = { o.list("people").size.toString() }),
                    SettingsRow.Page(s(R.string.cn_phones), R.drawable.cn_ic_device, PHONES, summary = { o.list("users").sumOf { it.list("devices").size }.toString() }),
                    SettingsRow.Action(s(R.string.cn_add_phone), s(R.string.cn_add_phone_info), icon = R.drawable.cn_ic_qr) { addPhone(null) },
                )
            ),
            SettingsSection(
                s(R.string.cn_apps_label), listOf(
                    SettingsRow.Page(s(R.string.cn_apps_page), R.drawable.cn_ic_apps, APPS, summary = { resources.getQuantityString(R.plurals.cn_apps_on, o.list("apps").count { it.bool("on") }, o.list("apps").count { it.bool("on") }) }),
                    SettingsRow.Page(s(R.string.cn_restock), org.fossify.commons.R.drawable.plenty_ic_checklist, RESTOCK, visible = { o["apps"] != null && appOn(o, "restock") }),
                ).filter { o["apps"] != null }
            ).takeIf { o["apps"] != null },
            SettingsSection(
                s(R.string.cn_household_label), listOf(
                    SettingsRow.Page(s(R.string.cn_house_calendars), R.drawable.cn_ic_calendar, HOUSE + "calendars", visible = { appOn(o, "calendar") }),
                    SettingsRow.Page(s(R.string.cn_links), R.drawable.cn_ic_link, LINKS, visible = { appOn(o, "calendar") }),
                    SettingsRow.Page(s(R.string.cn_house_notes), R.drawable.cn_ic_note, HOUSE + "notes", visible = { appOn(o, "notes") }),
                    SettingsRow.Page(s(R.string.cn_house_lists), org.fossify.commons.R.drawable.plenty_ic_checklist, HOUSE + "todo", visible = { appOn(o, "todo") }),
                    SettingsRow.Page(s(R.string.cn_house_contacts), R.drawable.cn_ic_people, HOUSE + "contacts", visible = { appOn(o, "talk") }),
                )
            ).takeIf { listOf("calendar", "notes", "todo", "talk").any { appOn(o, it) } },
            SettingsSection(
                s(R.string.cn_for_apps_label), listOf(
                    SettingsRow.Page(s(R.string.cn_ha), org.fossify.commons.R.drawable.plenty_ic_home, HA),
                    SettingsRow.Page(s(R.string.cn_music), R.drawable.cn_ic_music, MUSIC, visible = { appOn(o, "music") }),
                    SettingsRow.Page(s(R.string.cn_plants), R.drawable.cn_ic_plant, PLANTS, visible = { appOn(o, "plants") }),
                    SettingsRow.Page(s(R.string.cn_warranties), R.drawable.cn_ic_receipt, WARRANTIES, visible = { appOn(o, "warranty") }),
                    SettingsRow.Page(s(R.string.cn_maps), R.drawable.cn_ic_map, MAPS, visible = { appOn(o, "maps") }),
                    SettingsRow.Page(s(R.string.cn_parcels), org.fossify.commons.R.drawable.plenty_ic_send, PARCELS, visible = { appOn(o, "files") || appOn(o, "gallery") }),
                )
            ),
            SettingsSection(
                s(R.string.cn_server_label), listOf(
                    SettingsRow.Page(s(R.string.cn_addresses), org.fossify.commons.R.drawable.plenty_ic_globe, ADDRESSES),
                    updateRow(),
                )
            ),
            securitySection(o),
            SettingsSection(
                s(R.string.cn_data_label), listOf(
                    SettingsRow.Page(s(R.string.cn_deleted), org.fossify.commons.R.drawable.plenty_ic_bin, DELETED),
                    SettingsRow.Page(s(R.string.cn_backups), org.fossify.commons.R.drawable.plenty_ic_backup, BACKUPS),
                    SettingsRow.Page(s(R.string.cn_download), R.drawable.cn_ic_download, DOWNLOAD),
                )
            ),
        )
        return SettingsPage(PlentySettingsScreen.MAIN, o.str("house") ?: s(R.string.cn_admin), R.drawable.cn_ic_server, s(R.string.cn_admin_desc), sections)
    }

    /**
     * 0.22.0: the Server tab's Settings, as on the web page: the server's addresses and updates, then Privacy and
     * security. (People, the apps, Home Assistant, backups and the rest have their own tabs and pages.)
     */
    private fun serverSettings(): SettingsPage {
        val o = get(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else listOf(
            SettingsSection(
                s(R.string.cn_server_label), listOf(
                    SettingsRow.Page(s(R.string.cn_addresses), org.fossify.commons.R.drawable.plenty_ic_globe, ADDRESSES),
                    updateRow(),
                )
            ),
            securitySection(o),
        )
        return SettingsPage(SERVER_SETTINGS, s(R.string.cn_server_settings), R.drawable.cn_ic_server, s(R.string.cn_server_settings_desc), sections)
    }

    /**
     * Privacy and security, as on the web page: two-step sign-in (servers 0.13 and newer say how it's set in the
     * overview), signing in with a phone from away from home, and your own passphrase.
     */
    private fun securitySection(o: JsonObject): SettingsSection {
        val rows = ArrayList<SettingsRow>()
        val ts = o.obj("twoStep")
        val path = "/api/v1/web/two-step"
        if (ts == null) {
            rows.add(SettingsRow.Note(s(R.string.cn_ts_old_server)))
        } else {
            val on = ts.bool("on")
            // turning it on needs a Plenty Connect app of your own (where you say yes): this one, once it's joined
            val canTurnOn = on || ts.bool("yours") || ts["yours"] == null
            val without = ts.strings("adminsWithout")
            rows.add(SettingsRow.Toggle(s(R.string.cn_ts_setting), s(R.string.cn_ts_setting_info), get = { on }, set = { want ->
                if (want && !canTurnOn) {
                    PlentyDialogs.show(this, s(R.string.cn_ts_setting), s(R.string.cn_ts_needs_app), s(R.string.cn_add_phone), { addPhone(o.obj("me").str("id")) }, cancel)
                    screen.draw()
                } else {
                    change("PUT", path, Api.obj("on" to want, "away" to true))
                }
            }))
            if (on) {
                rows.add(SettingsRow.Toggle(s(R.string.cn_ts_away), s(R.string.cn_ts_away_info), get = { ts.bool("away") }, set = { want ->
                    change("PUT", path, Api.obj("away" to want))
                }))
                rows.add(SettingsRow.Toggle(s(R.string.cn_ts_home), s(R.string.cn_ts_home_info), get = { ts.bool("home") }, set = { want ->
                    change("PUT", path, Api.obj("home" to want))
                }))
                if (without.isNotEmpty()) rows.add(SettingsRow.Note(resources.getQuantityString(R.plurals.cn_ts_without, without.size, without.joinToString(", "))))
            }
        }
        if (o["signInAway"] != null) rows.add(SettingsRow.Toggle(s(R.string.cn_signin_away), s(R.string.cn_signin_away_info), get = { o.bool("signInAway") }, set = { want ->
            change("PUT", "/api/v1/web/signin-away", Api.obj("on" to want))
        }))
        rows.add(SettingsRow.Page(s(R.string.cn_sessions), org.fossify.commons.R.drawable.plenty_ic_lock, SESSIONS))
        rows.add(SettingsRow.Action(s(R.string.cn_your_pass), s(R.string.cn_your_pass_info), icon = org.fossify.commons.R.drawable.plenty_ic_key) { _ ->
            form(
                s(R.string.cn_your_pass), s(R.string.cn_your_pass_intro, o.obj("me").str("name") ?: ""),
                listOf(passField()), s(R.string.cn_change_pass), "POST", "/api/v1/web/passphrase", reload = emptyList(),
                body = { v -> Api.obj("passphrase" to v["passphrase"]) },
            ) { Ui.done(this, s(R.string.cn_pass_changed)) }
        })
        return SettingsSection(s(R.string.cn_security_label), rows)
    }

    private fun passField() = Field(
        "passphrase", s(R.string.cn_set_pass_hint), help = s(R.string.cn_pass_help), kind = Field.Kind.NEW_PASSPHRASE,
        minLength = 12, tooShort = s(R.string.cn_pass_short), maxLength = 200,
    )

    // ---- people
    private fun people(): SettingsPage {
        val o = get(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else {
            val me = o.obj("me").str("id")
            val users = o.list("users").associateBy { it.str("id") }
            listOf(
                SettingsSection(null, o.list("people").map { p ->
                    val id = p.str("id") ?: ""
                    val count = users[id].list("devices").size
                    SettingsRow.Page(
                        if (id == me) s(R.string.cn_you, p.str("name") ?: "?") else p.str("name") ?: "?",
                        org.fossify.commons.R.drawable.plenty_ic_person, PERSON + id,
                        summary = { listOfNotNull(if (p.bool("admin")) s(R.string.cn_admin_yes) else null, resources.getQuantityString(R.plurals.cn_devices_count, count, count)).joinToString(" · ") },
                    )
                }),
                SettingsSection(null, listOf(
                    SettingsRow.Action(s(R.string.cn_add_person), s(R.string.cn_add_person_info), icon = org.fossify.commons.R.drawable.plenty_ic_person) { _ ->
                        form(
                            s(R.string.cn_add_person), null, listOf(Field("name", s(R.string.cn_name_hint), help = s(R.string.cn_add_person_help), maxLength = 60)),
                            s(R.string.cn_add_person_yes), "POST", "/api/v1/web/people",
                            body = { v -> Api.obj("name" to v["name"]) },
                        ) { out -> (out.obj("person") ?: out).str("id")?.let { id -> addPhone(id) } }
                    },
                    SettingsRow.Page(s(R.string.cn_bin), org.fossify.commons.R.drawable.plenty_ic_bin, BIN,
                        summary = { o.list("removed").size.takeIf { it > 0 }?.toString() }),
                )),
            )
        }
        return SettingsPage(PEOPLE, s(R.string.cn_people), org.fossify.commons.R.drawable.plenty_ic_person, s(R.string.cn_people_desc), sections)
    }

    private fun person(id: String): SettingsPage {
        val o = get(OVERVIEW)
        val p = o.list("people").firstOrNull { it.str("id") == id }
        val name = p.str("name") ?: "?"
        val isMe = o.obj("me").str("id") == id
        val path = "/api/v1/web/people/$id"
        val sections = if (o == null) waiting(OVERVIEW) else if (p == null) listOf(note(s(R.string.cn_gone))) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_rename), value = { name }) { _ ->
                    form(s(R.string.cn_rename), null, listOf(Field("name", s(R.string.cn_name_hint), initial = name, maxLength = 60)), s(R.string.cn_save),
                        "PATCH", path, body = { v -> Api.obj("name" to v["name"]) })
                },
                SettingsRow.Toggle(s(R.string.cn_is_admin), s(R.string.cn_is_admin_info), get = { p.bool("admin") }, set = { on ->
                    if (on) {
                        PlentyDialogs.show(this, s(R.string.cn_is_admin), s(R.string.cn_make_admin_sure, name), s(R.string.cn_make_admin), {
                            change("PATCH", path, Api.obj("admin" to true))
                        }, cancel, { screen.draw() })
                    } else {
                        change("PATCH", path, Api.obj("admin" to false))
                    }
                }, visible = { !isMe }),
                SettingsRow.Action(s(R.string.cn_set_pass), s(R.string.cn_set_pass_info),
                    value = { s(if (p.bool("hasPassphrase")) R.string.cn_pass_set else R.string.cn_pass_not_set) },
                    visible = { p.bool("admin") && !isMe }) { _ ->
                    form(s(R.string.cn_set_pass), s(R.string.cn_set_pass_intro, name), listOf(passField()), s(R.string.cn_save),
                        "PATCH", path, body = { v -> Api.obj("passphrase" to v["passphrase"]) }) { Ui.done(this, s(R.string.cn_pass_changed)) }
                },
                SettingsRow.Action(s(R.string.cn_add_phone_for, name), s(R.string.cn_add_phone_info), icon = R.drawable.cn_ic_qr) { addPhone(id) },
                SettingsRow.Action(s(R.string.cn_download_theirs), icon = R.drawable.cn_ic_download) { a ->
                    PlentySettingsScreen.open(a, AdminActivity::class.java, "$DOWNLOAD:$id")
                },
            )),
            personExtras(id, name),
            SettingsSection(s(R.string.cn_their_phones), o.list("users").firstOrNull { it.str("id") == id }.list("devices").map { d ->
                SettingsRow.Page(d.str("name") ?: "?", R.drawable.cn_ic_device, PHONE + (d.str("id") ?: ""),
                    summary = { d.list("apps").mapNotNull { appName(it.str("app")) }.joinToString(", ") + " · " + ago(d.long("synced")) })
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_no_devices))) }),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_remove_person), s(R.string.cn_remove_person_info), danger = true, visible = { !isMe }) { a ->
                    removePerson(a, id, name)
                },
            )),
        )
        return SettingsPage(PERSON + id, name, org.fossify.commons.R.drawable.plenty_ic_person, s(R.string.cn_person_desc), sections)
    }

    /**
     * What the web page shows under each person (0.20.0): whether they may share calendar links, their Mail settings
     * backups (never what's in them, with Delete), who they are on the music servers, and files waiting for them.
     */
    private fun personExtras(id: String, name: String): SettingsSection {
        val u = get(USERS).list("users").firstOrNull { it.str("id") == id }
        if (u == null) return SettingsSection(null, waiting(USERS).flatMap { it.rows })
        val rows = ArrayList<SettingsRow>()
        rows.add(SettingsRow.Toggle(s(R.string.cn_share_links), s(R.string.cn_share_links_info), get = { u["shareLinks"] == null || u.bool("shareLinks") }, set = { on ->
            change("PATCH", "/api/v1/web/people/$id", Api.obj("shareLinks" to on), reload = listOf(OVERVIEW, USERS))
        }))
        u.list("mailBackups").forEach { b ->
            val n = b.int("accounts")
            val line = listOfNotNull(b.str("phone") ?: s(R.string.cn_a_phone), s(R.string.cn_made_when, ago(b.long("at"))), n?.let { resources.getQuantityString(R.plurals.cn_accounts, it, it) }, s(R.string.cn_mail_locked)).joinToString(" · ")
            rows.add(SettingsRow.Action(s(R.string.cn_mail_backup), line) { a ->
                sure(a, s(R.string.cn_mail_backup_delete), s(R.string.cn_mail_backup_delete_sure, name), s(R.string.cn_house_delete)) {
                    change("DELETE", "/api/v1/web/records/mailsettings/" + android.net.Uri.encode(b.str("id") ?: ""), reload = listOf(USERS))
                }
            })
        }
        u.obj("music").list("links").forEach { l ->
            rows.add(SettingsRow.Note(s(R.string.cn_music_is, l.str("server") ?: "?", l.str("user") ?: "?")))
        }
        u.obj("parcels")?.let { pc ->
            val waiting = pc.int("waiting") ?: 0
            if (waiting > 0) rows.add(SettingsRow.Note(resources.getQuantityString(R.plurals.cn_parcels_waiting, waiting, waiting, Formatter.formatShortFileSize(this, pc.long("waitingBytes") ?: 0))))
        }
        return SettingsSection(null, rows)
    }

    // ---- sending files (Plenty Files and Plenty Gallery): how big, and how much may wait
    private fun parcels(): SettingsPage {
        val p = get(PARCELS_PATH)
        val l = p.obj("limits")
        val sections = if (p == null || l == null) waiting(PARCELS_PATH) else {
            val max = l.long("maxBytes") ?: 2 * GB
            val person = l.long("perPersonBytes") ?: 10 * GB
            fun sizes(list: List<Long>, now: Long) = (list + now).distinct().sorted().map { b -> b to Formatter.formatShortFileSize(this, b) }
            fun save(m: Long, pp: Long) = change("PUT", PARCELS_PATH, Api.obj("maxBytes" to m, "perPersonBytes" to pp), reload = listOf(PARCELS_PATH))
            listOf(
                note(s(R.string.cn_parcels_intro)),
                SettingsSection(null, listOf(
                    SettingsRow.Choice(s(R.string.cn_parcels_max), options = { sizes(listOf(256 * MB, GB / 2, GB, 2 * GB, 4 * GB, 8 * GB), max) }, get = { max }, set = { v -> save(v, person) }),
                    SettingsRow.Choice(s(R.string.cn_parcels_person), s(R.string.cn_parcels_person_info), options = { sizes(listOf(GB, 2 * GB, 5 * GB, 10 * GB, 20 * GB, 50 * GB), person) }, get = { person }, set = { v -> save(max, v) }),
                )),
                note(s(R.string.cn_parcels_note)),
            )
        }
        return SettingsPage(PARCELS, s(R.string.cn_parcels), org.fossify.commons.R.drawable.plenty_ic_send, s(R.string.cn_parcels_desc), sections)
    }

    // ---- where the web page is signed in, with Sign out for each
    private fun sessions(): SettingsPage {
        val l = get(SESSIONS_PATH)
        val sections = if (l == null) waiting(SESSIONS_PATH) else listOf(
            SettingsSection(null, l.list("sessions").map { x ->
                val browser = x.str("browser") ?: "?"
                val who = x.str("person") ?: ""
                SettingsRow.Action(browser, s(R.string.cn_session_line, who, date(x.long("made")), ago(x.long("seen"))), value = { s(R.string.cn_sign_out) }) { a ->
                    sure(a, s(R.string.cn_session_out_title, browser), s(R.string.cn_session_out_sure, who), s(R.string.cn_sign_out)) {
                        change("DELETE", "$SESSIONS_PATH/" + (x.str("id") ?: ""), reload = listOf(SESSIONS_PATH)) { Ui.done(this, s(R.string.cn_session_out_done)) }
                    }
                }
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_sessions_none))) }),
            note(s(R.string.cn_sessions_note)),
        )
        return SettingsPage(SESSIONS, s(R.string.cn_sessions), org.fossify.commons.R.drawable.plenty_ic_lock, s(R.string.cn_sessions_desc), sections)
    }

    // ---- a household calendar's view-only link for people outside the house
    /** When a new link stops working, in days (null: never), picked before making it. */
    private var feedDays: Int? = null

    private fun feed(id: String): SettingsPage {
        val path = "/api/v1/web/feeds/calendars/$id"
        val f = get(path)
        val reload = listOf(path, "/api/v1/web/list/calendars")
        val label = get("/api/v1/web/list/calendars").list("items").firstOrNull { it.str("id") == id }.str("label") ?: s(R.string.cn_house_calendars)
        fun make(renew: Boolean) = change("POST", path, Api.obj("renew" to renew, "expiresDays" to feedDays), reload = reload)
        val until = SettingsRow.Choice<Int?>(s(R.string.cn_feed_until), options = {
            listOf<Pair<Int?, String>>(null to s(R.string.cn_never), 1 to s(R.string.cn_feed_1_day), 7 to s(R.string.cn_feed_1_week), 30 to s(R.string.cn_feed_1_month), 90 to s(R.string.cn_feed_3_months), 365 to s(R.string.cn_feed_1_year))
        }, get = { feedDays }, set = { feedDays = it })
        val sections = when {
            f == null -> waiting(path)
            f.str("token") == null -> listOf(
                note(s(R.string.cn_feed_desc)),
                SettingsSection(null, listOf(until, SettingsRow.Action(s(R.string.cn_feed_make), icon = R.drawable.cn_ic_link) { _ -> make(false) })),
            )
            else -> {
                val url = f.str("url")
                val line = listOfNotNull(
                    s(R.string.cn_made_when, ago(f.long("made"))),
                    f.long("used")?.let { s(R.string.cn_feed_used, ago(it)) } ?: s(R.string.cn_feed_not_used),
                    f.long("expires")?.let { s(R.string.cn_feed_stops, date(it)) } ?: s(R.string.cn_feed_forever),
                    if (f.bool("outside")) null else s(R.string.cn_feed_home_only),
                ).joinToString(" · ")
                listOf(
                    note(s(R.string.cn_feed_desc)),
                    SettingsSection(null, listOfNotNull(
                        SettingsRow.Note((url ?: s(R.string.cn_feed_no_public)) + "\n" + line),
                        if (url != null) SettingsRow.Action(s(R.string.cn_copy_link), icon = R.drawable.cn_ic_link) { a ->
                            if (JoinQr.copyLink(a, url)) Ui.done(a, s(R.string.cn_copied)) else Ui.problem(a, s(R.string.cn_feed), s(R.string.cn_copy_failed))
                        } else null,
                    )),
                    SettingsSection(s(R.string.cn_feed_new_label), listOf(
                        until,
                        SettingsRow.Action(s(R.string.cn_feed_new), s(R.string.cn_feed_new_info)) { a ->
                            sure(a, s(R.string.cn_feed_new), s(R.string.cn_feed_new_sure), s(R.string.cn_feed_new)) { make(true) }
                        },
                    )),
                    SettingsSection(null, listOf(
                        SettingsRow.Action(s(R.string.cn_feed_off), danger = true) { a ->
                            sure(a, s(R.string.cn_feed_off), s(R.string.cn_feed_off_sure), s(R.string.cn_feed_off)) { change("DELETE", path, reload = reload) }
                        },
                    )),
                )
            }
        }
        return SettingsPage(FEED + id, s(R.string.cn_feed_title, label), R.drawable.cn_ic_link, s(R.string.cn_feed_page_desc), sections)
    }

    /** Taking someone off: keep their data, or have it deleted in 30 days (with a last warning). Either way, to the recycle bin. */
    private fun removePerson(a: Activity, id: String, name: String) {
        PlentyDialogs.choose(a, s(R.string.cn_remove_person_title, name), s(R.string.cn_remove_person_sure, name), listOf(
            PlentyChoice(s(R.string.cn_remove_keep), s(R.string.cn_remove_keep_info)) {
                change("DELETE", "/api/v1/web/people/$id?data=keep") { finishPage() }
            },
            PlentyChoice(s(R.string.cn_remove_delete), s(R.string.cn_remove_delete_info), danger = true) {
                sure(a, s(R.string.cn_are_you_sure), s(R.string.cn_remove_delete_sure, name), s(R.string.cn_remove_delete)) {
                    change("DELETE", "/api/v1/web/people/$id?data=delete") { finishPage() }
                }
            },
        ))
    }

    /** The recycle bin: people who left or were removed, with their data kept or waiting to be deleted. */
    private fun bin(): SettingsPage {
        val o = get(OVERVIEW)
        val removed = o.list("removed")
        val sections = if (o == null) waiting(OVERVIEW) else listOf(
            SettingsSection(null, removed.map { p ->
                val pid = p.str("id") ?: ""
                val pname = p.str("name") ?: "?"
                val at = p.long("deleteAt")
                SettingsRow.Page(pname, org.fossify.commons.R.drawable.plenty_ic_person, BIN_PERSON + pid,
                    summary = { if (at != null && at > 0) s(R.string.cn_bin_deleted_on, android.text.format.DateFormat.getMediumDateFormat(this).format(Date(at))) else s(R.string.cn_bin_kept) })
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_bin_empty))) }),
            note(s(R.string.cn_bin_note)),
        )
        return SettingsPage(BIN, s(R.string.cn_bin), org.fossify.commons.R.drawable.plenty_ic_bin, s(R.string.cn_bin_desc), sections)
    }

    private fun binPerson(id: String): SettingsPage {
        val o = get(OVERVIEW)
        val p = o.list("removed").firstOrNull { it.str("id") == id }
        val name = p.str("name") ?: "?"
        val at = p.long("deleteAt")?.takeIf { it > 0 }
        val reload = listOf(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else if (p == null) listOf(note(s(R.string.cn_bin_empty))) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Note(if (at != null) s(R.string.cn_bin_deleted_on, android.text.format.DateFormat.getMediumDateFormat(this).format(Date(at))) else s(R.string.cn_bin_kept)),
                SettingsRow.Action(s(R.string.cn_download_theirs), icon = R.drawable.cn_ic_download) { a ->
                    PlentySettingsScreen.open(a, AdminActivity::class.java, "$DOWNLOAD:$id")
                },
                SettingsRow.Action(s(R.string.cn_bin_back), s(R.string.cn_bin_back_info)) { a ->
                    sure(a, s(R.string.cn_bin_back), s(R.string.cn_bin_back_sure, name), s(R.string.cn_bin_back)) {
                        change("POST", "/api/v1/web/people/$id/back", reload = reload) { addPhone(id, then = { finishPage() }) }
                    }
                },
                if (at != null) SettingsRow.Action(s(R.string.cn_bin_keep)) { _ ->
                    change("POST", "/api/v1/web/people/$id/keep", reload = reload)
                } else SettingsRow.Action(s(R.string.cn_bin_delete_later)) { a ->
                    sure(a, s(R.string.cn_bin_delete_later), s(R.string.cn_bin_delete_later_sure, name), s(R.string.cn_bin_delete_later)) {
                        change("POST", "/api/v1/web/people/$id/delete-later", reload = reload)
                    }
                },
            )),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_bin_delete_now), danger = true) { a ->
                    sure(a, s(R.string.cn_are_you_sure), s(R.string.cn_bin_delete_now_sure, name), s(R.string.cn_bin_delete_now)) {
                        change("DELETE", "/api/v1/web/people/$id?now=1", reload = reload) { finishPage() }
                    }
                },
            )),
        )
        return SettingsPage(BIN_PERSON + id, name, org.fossify.commons.R.drawable.plenty_ic_person, s(R.string.cn_bin_person_desc), sections)
    }

    // ---- devices
    private fun phones(): SettingsPage {
        val o = get(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else {
            listOf(
                SettingsSection(null, o.list("users").flatMap { u -> u.list("devices").map { u to it } }.map { (u, d) ->
                    SettingsRow.Page(d.str("name") ?: "?", R.drawable.cn_ic_device, PHONE + (d.str("id") ?: ""),
                        summary = { (u.str("name") ?: "") + " · " + d.list("apps").mapNotNull { appName(it.str("app")) }.joinToString(", ") })
                }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_no_devices))) }),
                SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_add_phone), s(R.string.cn_add_phone_info), icon = R.drawable.cn_ic_qr) { addPhone(null) })),
            )
        }
        return SettingsPage(PHONES, s(R.string.cn_phones), R.drawable.cn_ic_device, s(R.string.cn_phones_desc), sections)
    }

    private fun phone(id: String): SettingsPage {
        val o = get(OVERVIEW)
        val d = o.list("users").flatMap { it.list("devices") }.firstOrNull { it.str("id") == id }
        val name = d.str("name") ?: "?"
        // the phone you're holding (the server says, by any of its apps): not offered for removing
        val mine = d.bool("here") || d.list("apps").any { it.str("device") == Api.client(this).deviceId }
        val sections = if (o == null) waiting(OVERVIEW) else if (d == null) listOf(note(s(R.string.cn_gone))) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_last_seen), value = { ago(d.long("seen")) }) {},
                SettingsRow.Action(s(R.string.cn_rename), value = { name }) { _ ->
                    form(s(R.string.cn_rename), null, listOf(Field("name", s(R.string.cn_name_hint), initial = name, maxLength = 60)), s(R.string.cn_save),
                        "PATCH", "/api/v1/web/devices/$id", body = { v -> Api.obj("name" to v["name"]) })
                },
            )),
            SettingsSection(s(R.string.cn_apps_on_it), d.list("apps").map { a ->
                SettingsRow.Note(s(R.string.cn_app_synced, appName(a.str("app")) ?: "?", a.str("version") ?: "", ago(a.long("synced"))))
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_no_apps))) }),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_remove_phone), danger = true, visible = { !mine }) { a ->
                    sure(a, s(R.string.cn_remove_phone), s(R.string.cn_remove_phone_sure, name), s(R.string.cn_remove_phone)) {
                        change("DELETE", "/api/v1/web/devices/$id") { finishPage() }
                    }
                },
            )),
        )
        return SettingsPage(PHONE + id, name, R.drawable.cn_ic_device, s(R.string.cn_phone_desc), sections)
    }

    private fun finishPage() {
        if (intent.getStringExtra(PlentySettingsScreen.EXTRA_PAGE) != null) finish()
    }

    /** Add a device: the same dialog as the web page's (whose it is, the QR code, the addresses, Copy link, New code). */
    private fun addPhone(person: String?, then: () -> Unit = {}) {
        val o = data[OVERVIEW]
        if (o == null) {
            // not loaded yet: load it, then come back here
            Api.call(this, "GET", OVERVIEW) { out, p ->
                if (out == null) return@call Ui.problem(this, s(R.string.cn_add_phone), p?.text ?: s(R.string.cn_err_unknown))
                data[OVERVIEW] = out
                addPhone(person, then)
            }
            return
        }
        JoinQr(this, o.list("people"), person, openAddresses = { PlentySettingsScreen.open(this, AdminActivity::class.java, ADDRESSES) }) {
            // someone may have joined while it showed
            forget(listOf(OVERVIEW))
            screen.draw()
            then()
        }.show()
    }

    // ---- Home Assistant
    private fun ha(): SettingsPage {
        val h = get(HA_PATH)
        val sections = when {
            h == null -> waiting(HA_PATH)
            !h.bool("connected") -> listOf(
                note(s(R.string.cn_ha_desc_long)),
                SettingsSection(null, listOf(
                    SettingsRow.Action(s(R.string.cn_ha_connect), icon = org.fossify.commons.R.drawable.plenty_ic_home) { _ ->
                        form(
                            s(R.string.cn_ha_connect), null, listOf(
                                Field("url", s(R.string.cn_ha_url), example = "http://homeassistant.local:8123", initial = "http://homeassistant.local:8123", help = s(R.string.cn_ha_url_help), kind = Field.Kind.ADDRESS),
                                Field("token", s(R.string.cn_ha_token_hint), help = s(R.string.cn_ha_token_note), kind = Field.Kind.SECRET),
                            ),
                            s(R.string.cn_connect), "PUT", HA_PATH, reload = listOf(HA_PATH),
                            body = { v -> Api.obj("url" to v["url"], "token" to v["token"], "auto" to true) },
                        )
                    },
                )),
            )
            else -> listOfNotNull(
                SettingsSection(null, listOf(
                    SettingsRow.Note(h.str("error")?.let { s(R.string.cn_failed, it) } ?: s(R.string.cn_ha_connected, h.str("url") ?: "", ago(h.long("lastOk")))),
                    SettingsRow.Action(s(R.string.cn_ha_sync), icon = org.fossify.commons.R.drawable.plenty_ic_sync) { _ ->
                        change("POST", "$HA_PATH/sync", reload = listOf(HA_PATH)) { out ->
                            val r = out.obj("result")
                            r.str("error")?.let { Ui.problem(this, s(R.string.cn_ha), it) }
                                ?: Ui.done(this, s(R.string.cn_ha_synced, r.int("sent") ?: 0, r.int("read") ?: 0))
                        }
                    },
                )),
                haAccess(h),
                SettingsSection(s(R.string.cn_ha_lists), listOf<SettingsRow>(
                    SettingsRow.Toggle(s(R.string.cn_ha_auto), s(R.string.cn_ha_auto_info), get = { h.bool("auto") }, set = { on ->
                        change("PATCH", HA_PATH, Api.obj("auto" to on), reload = listOf(HA_PATH))
                    }),
                ) + h.list("lists").map { l ->
                    val e = l.str("entity") ?: ""
                    SettingsRow.Toggle(l.str("name") ?: e, e, get = { l.bool("on") }, set = { on ->
                        change("PATCH", HA_PATH, Api.obj("lists" to mapOf(e to on)), reload = listOf(HA_PATH))
                    })
                }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_ha_no_lists))) }),
                SettingsSection(s(R.string.cn_ha_calendars), listOf<SettingsRow>(
                    SettingsRow.Toggle(s(R.string.cn_ha_calendar_sync), s(R.string.cn_ha_calendar_sync_info), get = { h.bool("calendarSync") }, set = { on ->
                        change("PATCH", HA_PATH, Api.obj("calendarSync" to on), reload = listOf(HA_PATH)) {
                            if (on) change("POST", "$HA_PATH/sync", reload = listOf(HA_PATH))
                        }
                    }),
                ) + (if (h.bool("calendarSync")) h.list("calendars").map { c ->
                    val e = c.str("entity") ?: ""
                    val n = c.int("count") ?: 0
                    SettingsRow.Toggle(c.str("name") ?: e, "$e · " + resources.getQuantityString(R.plurals.cn_events, n, n), get = { c.bool("on") }, set = { on ->
                        change("PATCH", HA_PATH, Api.obj("calendars" to mapOf(e to on)), reload = listOf(HA_PATH))
                    })
                } else emptyList()) + listOf(SettingsRow.Note(s(R.string.cn_ha_notes)))),
            ) + haEntities() + listOf(
                SettingsSection(null, listOf(
                    SettingsRow.Action(s(R.string.cn_ha_disconnect), danger = true) { a ->
                        sure(a, s(R.string.cn_ha_disconnect), s(R.string.cn_ha_disconnect_sure), s(R.string.cn_ha_disconnect)) {
                            change("DELETE", HA_PATH, reload = listOf(HA_PATH))
                        }
                    },
                )),
            )
        }
        return SettingsPage(HA, s(R.string.cn_ha), org.fossify.commons.R.drawable.plenty_ic_home, s(R.string.cn_ha_desc), sections)
    }

    /**
     * For apps (0.20.0): what apps like Plenty Clock may turn on and off, only what's ticked here, for people who have
     * Home Assistant. Scenes first (with the tip to make a few, like Wake up and Bedtime), then lights, scripts and
     * switches; switches carry a warning, because a switch can run anything plugged into it.
     */
    private fun haEntities(): List<SettingsSection> {
        val e = get(HA_ENTITIES)
        if (e == null) return listOf(SettingsSection(s(R.string.cn_ha_apps), waiting(HA_ENTITIES).flatMap { it.rows }))
        val all = e.list("entities")
        val ticked = all.count { it.bool("on") }
        val out = ArrayList<SettingsSection>()
        out.add(SettingsSection(s(R.string.cn_ha_apps), listOf(
            SettingsRow.Note(s(R.string.cn_ha_apps_desc) + " " + if (ticked > 0) resources.getQuantityString(R.plurals.cn_ha_ticked, ticked, ticked) else s(R.string.cn_ha_none_ticked)),
            SettingsRow.Note(s(R.string.cn_ha_apps_tip)),
        )))
        val groups = listOf("scene" to R.string.cn_ha_scenes, "light" to R.string.cn_ha_lights, "script" to R.string.cn_ha_scripts, "switch" to R.string.cn_ha_switches)
        for ((domain, title) in groups) {
            val list = all.filter { it.str("domain") == domain }
            if (list.isEmpty()) continue
            val rows = ArrayList<SettingsRow>()
            if (domain == "switch") rows.add(SettingsRow.Note(s(R.string.cn_ha_switch_warning)))
            list.forEach { x ->
                val id = x.str("entity") ?: return@forEach
                rows.add(SettingsRow.Toggle(x.str("name") ?: id, id, get = { x.bool("on") }, set = { on ->
                    change("PATCH", HA_PATH, Api.obj("control" to mapOf(id to on)), reload = listOf(HA_PATH, HA_ENTITIES))
                }))
            }
            out.add(SettingsSection(s(title), rows))
        }
        if (all.isEmpty()) out.add(note(s(R.string.cn_ha_no_entities)))
        return out
    }

    /** Who gets Home Assistant: everyone, or the people picked (and whether new people get it). */
    private fun haAccess(h: JsonObject): SettingsSection {
        val a = h.obj("access")
        val everyone = a?.let { it.bool("everyone") } ?: true
        val picked = a.strings("people")
        val people = get(OVERVIEW).list("people")
        fun save(vararg x: Pair<String, Any?>) = change("PATCH", HA_PATH, Api.obj("access" to mapOf(*x)), reload = listOf(HA_PATH))
        val rows = ArrayList<SettingsRow>()
        rows.add(SettingsRow.Toggle(s(R.string.cn_ha_everyone), s(R.string.cn_ha_everyone_info), get = { everyone }, set = { on ->
            save("everyone" to on, "people" to if (!on && picked.isEmpty()) people.mapNotNull { it.str("id") } else picked)
        }))
        if (!everyone) {
            people.forEach { p ->
                val id = p.str("id") ?: return@forEach
                rows.add(SettingsRow.Toggle(p.str("name") ?: "?", get = { id in picked }, set = { on -> save("people" to if (on) picked + id else picked - id) }))
            }
            rows.add(SettingsRow.Toggle(s(R.string.cn_ha_new_users), s(R.string.cn_ha_new_users_info), get = { a.bool("newUsers") }, set = { on -> save("newUsers" to on) }))
        }
        return SettingsSection(s(R.string.cn_ha_access), rows)
    }

    // ---- Music (Plenty Music): requests through Lidarr, Music Assistant's speakers, Odesli links
    private fun music(): SettingsPage {
        val m = get(MUSIC_PATH)
        val reload = listOf(MUSIC_PATH)
        val sections = ArrayList<SettingsSection>()
        if (m == null) {
            sections.addAll(waiting(MUSIC_PATH))
        } else {
            val lidarr = m.obj("lidarr")
            if (lidarr == null) {
                sections.add(SettingsSection(s(R.string.cn_lidarr), listOf(
                    SettingsRow.Note(s(R.string.cn_lidarr_desc)),
                    SettingsRow.Action(s(R.string.cn_lidarr_connect), icon = R.drawable.cn_ic_music) { _ ->
                        form(
                            s(R.string.cn_lidarr_connect), null, listOf(
                                Field("url", s(R.string.cn_lidarr_url), example = "http://192.168.1.10:8686", help = s(R.string.cn_lidarr_url_help), kind = Field.Kind.ADDRESS),
                                Field("key", s(R.string.cn_api_key), help = s(R.string.cn_lidarr_key_help), kind = Field.Kind.SECRET),
                            ),
                            s(R.string.cn_connect), "PUT", "$MUSIC_PATH/lidarr", reload = reload,
                            body = { v -> Api.obj("url" to v["url"], "key" to v["key"]) },
                        )
                    },
                )))
            } else {
                val ch = lidarr.obj("choices")
                val rows = ArrayList<SettingsRow>()
                rows.add(SettingsRow.Note(ch.str("error")?.let { s(R.string.cn_failed, it) } ?: s(R.string.cn_lidarr_connected, lidarr.str("version") ?: "", lidarr.str("url") ?: "")))
                val roots = ch.list("roots").mapNotNull { r -> r.str("path")?.let { it to it } }
                if (roots.isNotEmpty()) rows.add(SettingsRow.Choice(s(R.string.cn_lidarr_root), options = { roots }, get = { lidarr.str("rootFolder") ?: roots.first().first }, set = { v ->
                    change("PATCH", MUSIC_PATH, Api.obj("rootFolder" to v), reload = reload)
                }))
                val quality = ch.list("quality").mapNotNull { q -> q.int("id")?.let { it to (q.str("name") ?: "$it") } }
                if (quality.isNotEmpty()) rows.add(SettingsRow.Choice(s(R.string.cn_lidarr_quality), options = { quality }, get = { lidarr.int("qualityProfileId") ?: quality.first().first }, set = { v ->
                    change("PATCH", MUSIC_PATH, Api.obj("qualityProfileId" to v), reload = reload)
                }))
                val meta = ch.list("metadata").mapNotNull { q ->
                    val albums = q.strings("albums")
                    q.int("id")?.let { it to (q.str("name") ?: "$it") + if (albums.isNotEmpty()) " (${albums.joinToString(", ")})" else "" }
                }
                if (meta.isNotEmpty()) rows.add(SettingsRow.Choice(s(R.string.cn_lidarr_metadata), options = { meta }, get = { lidarr.int("metadataProfileId") ?: meta.first().first }, set = { v ->
                    change("PATCH", MUSIC_PATH, Api.obj("metadataProfileId" to v), reload = reload)
                }))
                rows.add(SettingsRow.Toggle(s(R.string.cn_lidarr_approval), s(R.string.cn_lidarr_approval_info), get = { lidarr.bool("approval") }, set = { on ->
                    change("PATCH", MUSIC_PATH, Api.obj("approval" to on), reload = reload)
                }))
                rows.add(SettingsRow.Toggle(s(R.string.cn_lidarr_whole), s(R.string.cn_lidarr_whole_info), get = { lidarr.bool("wholeArtist") }, set = { on ->
                    change("PATCH", MUSIC_PATH, Api.obj("wholeArtist" to on), reload = reload)
                }))
                rows.add(SettingsRow.Note(s(R.string.cn_lidarr_note)))
                rows.add(SettingsRow.Action(s(R.string.cn_lidarr_disconnect), danger = true) { a ->
                    sure(a, s(R.string.cn_lidarr_disconnect_title), s(R.string.cn_lidarr_disconnect_sure), s(R.string.cn_ha_disconnect)) {
                        change("DELETE", "$MUSIC_PATH/lidarr", reload = reload)
                    }
                })
                sections.add(SettingsSection(s(R.string.cn_lidarr), rows))
                sections.add(SettingsSection(s(R.string.cn_requests), m.list("requests").map { r ->
                    val title = s(R.string.cn_request_title, r.str("title") ?: "?", r.str("artist") ?: "?")
                    val line = listOfNotNull(r.str("kind"), r.str("who"), ago(r.long("at") ?: r.str("at")?.toLongOrNull()), requestState(r.str("status")), r.str("message")).joinToString(" · ")
                    val id = r.str("id") ?: ""
                    if (r.str("status") == "waiting") {
                        SettingsRow.Action(title, value = { requestState("waiting") }) { a ->
                            PlentyDialogs.choose(a, title, line, listOf(
                                PlentyChoice(s(R.string.cn_request_approve)) { change("POST", "$MUSIC_PATH/requests/$id/approve", reload = reload) },
                                PlentyChoice(s(R.string.cn_request_refuse), danger = true) { change("POST", "$MUSIC_PATH/requests/$id/refuse", reload = reload) },
                            ))
                        }
                    } else {
                        SettingsRow.Note("$title\n$line")
                    }
                }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_requests_none))) }))
            }

            // Music Assistant: its speakers for every phone (or the people picked)
            val ma = m.obj("musicAssistant")
            val maRows = ArrayList<SettingsRow>()
            maRows.add(SettingsRow.Note(if (ma != null) s(R.string.cn_ma_shared, ma.str("url") ?: "") else s(R.string.cn_ma_desc)))
            maRows.add(SettingsRow.Action(s(if (ma != null) R.string.cn_ma_change else R.string.cn_ma_connect), icon = R.drawable.cn_ic_music) { _ ->
                form(
                    s(if (ma != null) R.string.cn_ma_change else R.string.cn_ma_connect), s(R.string.cn_ma_own_user), listOf(
                        Field("url", s(R.string.cn_ma_url), example = "http://homeassistant.local:8095", initial = ma.str("url") ?: "http://homeassistant.local:8095", help = s(R.string.cn_ma_url_help), kind = Field.Kind.ADDRESS),
                        Field("token", s(R.string.cn_token), help = s(if (ma != null) R.string.cn_ma_token_keep else R.string.cn_ma_token_help), kind = Field.Kind.SECRET, optional = ma != null),
                    ),
                    s(if (ma != null) R.string.cn_save else R.string.cn_connect), "PUT", "$MUSIC_PATH/assistant", reload = reload, codes = mapOf("ma-token" to "token", "ma" to "url"),
                    body = { v -> Api.obj("url" to v["url"], "token" to v["token"]) },
                ) { out -> Ui.done(this, resources.getQuantityString(R.plurals.cn_ma_speakers, out.int("players") ?: 0, out.int("players") ?: 0)) }
            })
            if (ma != null) {
                val access = ma.obj("access")
                val everyone = access?.let { it.bool("everyone") } ?: true
                val picked = access.strings("people")
                val people = get(OVERVIEW).list("people")
                fun save(vararg x: Pair<String, Any?>) = change("PATCH", MUSIC_PATH, Api.obj("maAccess" to mapOf(*x)), reload = reload)
                maRows.add(SettingsRow.Toggle(s(R.string.cn_ma_everyone), s(R.string.cn_ma_everyone_info), get = { everyone }, set = { on ->
                    save("everyone" to on, "people" to if (!on && picked.isEmpty()) people.mapNotNull { it.str("id") } else picked)
                }))
                if (!everyone) people.forEach { p ->
                    val id = p.str("id") ?: return@forEach
                    maRows.add(SettingsRow.Toggle(p.str("name") ?: "?", get = { id in picked }, set = { on -> save("people" to if (on) picked + id else picked - id) }))
                }
                maRows.add(SettingsRow.Action(s(R.string.cn_ma_stop), danger = true) { a ->
                    sure(a, s(R.string.cn_ma_stop_title), s(R.string.cn_ma_stop_sure), s(R.string.cn_ma_stop)) {
                        change("DELETE", "$MUSIC_PATH/assistant", reload = reload)
                    }
                })
            }
            sections.add(SettingsSection(s(R.string.cn_ma), maRows))
            sections.addAll(musicServers(m))

            // Odesli: one key for the household's "open in other apps" lookups
            val odesli = m.bool("odesli")
            sections.add(SettingsSection(s(R.string.cn_odesli), listOfNotNull(
                SettingsRow.Note(s(R.string.cn_odesli_desc)),
                SettingsRow.Action(s(R.string.cn_odesli_key), value = { s(if (odesli) R.string.cn_key_set else R.string.cn_key_not_set) }) { _ ->
                    form(
                        s(R.string.cn_odesli_key), null, listOf(Field("key", s(R.string.cn_odesli_key), help = s(R.string.cn_odesli_key_help), kind = Field.Kind.SECRET)),
                        s(R.string.cn_save), "PATCH", MUSIC_PATH, reload = reload, codes = mapOf("odesliKey" to "key"),
                        body = { v -> Api.obj("odesliKey" to v["key"]) },
                    )
                },
                if (odesli) SettingsRow.Action(s(R.string.cn_odesli_remove), danger = true) { a ->
                    sure(a, s(R.string.cn_odesli_remove), s(R.string.cn_odesli_remove_sure), s(R.string.cn_odesli_remove)) {
                        change("PATCH", MUSIC_PATH, Api.obj("odesliKey" to ""), reload = reload)
                    }
                } else null,
            )))
        }
        return SettingsPage(MUSIC, s(R.string.cn_music), R.drawable.cn_ic_music, s(R.string.cn_music_desc), sections)
    }

    private fun requestState(status: String?) = when (status) {
        "waiting" -> s(R.string.cn_request_waiting)
        "refused" -> s(R.string.cn_request_refused)
        "added", "sent" -> s(R.string.cn_request_added)
        "failed" -> s(R.string.cn_request_failed)
        else -> status
    }

    /**
     * The household's music servers (0.20.0): Jellyfin or Emby, set up once with an admin API key that stays on the
     * server. Each person then adds it in Plenty Music as their own user there (Jellyfin's Quick Connect, no password).
     * For each: whether Quick Connect works, "Let people pick who they are", and Who's who (each person's user).
     */
    private fun musicServers(m: JsonObject): List<SettingsSection> {
        val reload = listOf(MUSIC_PATH)
        val people = get(OVERVIEW).list("people")
        val servers = m.list("servers")
        val out = ArrayList<SettingsSection>()
        out.add(SettingsSection(s(R.string.cn_music_servers), listOf(
            SettingsRow.Note(s(R.string.cn_music_servers_desc)),
            SettingsRow.Action(s(if (servers.isEmpty()) R.string.cn_music_server_add else R.string.cn_music_server_add_more), icon = R.drawable.cn_ic_server) { a -> musicServerForm(a, null) },
        )))
        servers.forEach { x ->
            val id = x.str("id") ?: return@forEach
            val name = x.str("name") ?: "?"
            val emby = x.str("kind") == "emby"
            val rows = ArrayList<SettingsRow>()
            rows.add(SettingsRow.Note(listOfNotNull(s(if (emby) R.string.cn_emby else R.string.cn_jellyfin), x.str("url"), x.str("awayUrl"), x.str("version")?.let { v -> s(R.string.cn_version_n, v) }).joinToString(" · ")))
            rows.add(SettingsRow.Note(x.str("error")?.let { e -> s(R.string.cn_failed, e) } ?: s(when {
                emby -> R.string.cn_music_emby_password
                x.bool("quickConnect") -> R.string.cn_music_qc_on
                else -> R.string.cn_music_qc_off
            })))
            rows.add(SettingsRow.Toggle(s(R.string.cn_music_self_pick), s(R.string.cn_music_self_pick_info), get = { x.bool("selfPick") }, set = { on ->
                change("PATCH", "$MUSIC_PATH/servers/$id", Api.obj("selfPick" to on), reload = reload)
            }))
            val users = x.list("users").mapNotNull { u -> u.str("id")?.let { uid -> uid to (u.str("name") ?: uid) } }
            val links = x.obj("links")
            people.forEach { p ->
                val pid = p.str("id") ?: return@forEach
                rows.add(SettingsRow.Choice<String?>(
                    p.str("name") ?: "?",
                    options = { listOf<Pair<String?, String>>(null to s(R.string.cn_music_not_picked)) + users },
                    get = { links.obj(pid).str("id") },
                    set = { v -> change("PATCH", "$MUSIC_PATH/servers/$id", Api.obj("links" to mapOf(pid to v)), reload = reload) },
                ))
            }
            rows.add(SettingsRow.Action(s(R.string.cn_music_server_change, name)) { a -> musicServerForm(a, x) })
            rows.add(SettingsRow.Action(s(R.string.cn_music_server_remove), danger = true) { a ->
                sure(a, s(R.string.cn_music_server_remove_title, name), s(R.string.cn_music_server_remove_sure), s(R.string.cn_music_server_remove)) {
                    change("DELETE", "$MUSIC_PATH/servers/$id", reload = reload)
                }
            })
            out.add(SettingsSection(s(R.string.cn_music_whos_who, name), rows))
        }
        return out
    }

    /** Adding (Jellyfin or Emby first) or changing a music server: one form, the key checked by the server. */
    private fun musicServerForm(a: Activity, x: JsonObject?) {
        fun open(kind: String) {
            form(
                if (x == null) s(R.string.cn_music_server_add) else s(R.string.cn_music_server_change, x.str("name") ?: ""), null, listOf(
                    Field("name", s(R.string.cn_name_hint), example = s(if (kind == "emby") R.string.cn_emby else R.string.cn_jellyfin), initial = x.str("name") ?: "", help = s(R.string.cn_music_name_help), maxLength = 60),
                    Field("url", s(R.string.cn_music_url), example = "http://192.168.1.10:8096", initial = x.str("url") ?: "", help = s(R.string.cn_music_url_help), kind = Field.Kind.ADDRESS),
                    Field("awayUrl", s(R.string.cn_music_away_url), example = "https://jellyfin.example.com", initial = x.str("awayUrl") ?: "", help = s(R.string.cn_music_away_help), kind = Field.Kind.ADDRESS, optional = true),
                    Field("key", s(R.string.cn_music_key), help = s(if (x != null) R.string.cn_music_key_keep else R.string.cn_music_key_help), kind = Field.Kind.SECRET, optional = x != null),
                ),
                s(if (x == null) R.string.cn_connect else R.string.cn_save), "PUT", "$MUSIC_PATH/servers", reload = listOf(MUSIC_PATH),
                body = { v -> Api.obj("id" to x.str("id"), "kind" to kind, "name" to v["name"], "url" to v["url"], "awayUrl" to v["awayUrl"], "key" to v["key"]) },
            )
        }
        if (x != null) return open(x.str("kind") ?: "jellyfin")
        PlentyDialogs.choose(a, s(R.string.cn_music_server_add), s(R.string.cn_music_kind), listOf(
            PlentyChoice(s(R.string.cn_jellyfin), s(R.string.cn_jellyfin_info)) { open("jellyfin") },
            PlentyChoice(s(R.string.cn_emby), s(R.string.cn_emby_info)) { open("emby") },
        ))
    }

    // ---- Plants (Plenty Plants): identifying plants with one Pl@ntNet key, the household's own AI
    private fun plants(): SettingsPage {
        val p = get(PLANTS_PATH)
        val reload = listOf(PLANTS_PATH)
        val sections = if (p == null) waiting(PLANTS_PATH) else {
            val idSet = p.obj("identify").bool("set")
            val ai = p.obj("ai")
            val aiSet = ai.bool("set")
            listOf(
                SettingsSection(s(R.string.cn_identify), listOfNotNull(
                    SettingsRow.Note(s(if (idSet) R.string.cn_identify_on else R.string.cn_identify_desc)),
                    SettingsRow.Action(s(R.string.cn_plantnet_key), value = { s(if (idSet) R.string.cn_key_set else R.string.cn_key_not_set) }, icon = R.drawable.cn_ic_plant) { _ ->
                        form(
                            s(R.string.cn_plantnet_key), null, listOf(Field("key", s(R.string.cn_plantnet_key), help = s(R.string.cn_plantnet_help), kind = Field.Kind.SECRET)),
                            s(R.string.cn_save), "PUT", "$PLANTS_PATH/identify", reload = reload, codes = mapOf("plantnetKey" to "key"),
                            body = { v -> Api.obj("plantnetKey" to v["key"]) },
                        )
                    },
                    if (idSet) SettingsRow.Action(s(R.string.cn_identify_stop), danger = true) { a ->
                        sure(a, s(R.string.cn_identify_stop_title), s(R.string.cn_identify_stop_sure), s(R.string.cn_stop)) {
                            change("PUT", "$PLANTS_PATH/identify", Api.obj("plantnetKey" to ""), reload = reload)
                        }
                    } else null,
                )),
                SettingsSection(s(R.string.cn_ai), listOfNotNull(
                    SettingsRow.Note(if (aiSet) s(R.string.cn_ai_using, ai.str("model") ?: "", ai.str("url") ?: "") else s(R.string.cn_ai_desc)),
                    SettingsRow.Action(s(if (aiSet) R.string.cn_ai_change else R.string.cn_ai_connect), icon = R.drawable.cn_ic_plant) { _ ->
                        form(
                            s(if (aiSet) R.string.cn_ai_change else R.string.cn_ai_connect), null, listOf(
                                Field("url", s(R.string.cn_ai_url), example = "http://192.168.1.10:11434", initial = ai.str("url") ?: "", help = s(R.string.cn_ai_url_help), kind = Field.Kind.ADDRESS),
                                Field("model", s(R.string.cn_ai_model), example = "gemma3", initial = ai.str("model") ?: "", help = s(R.string.cn_ai_model_help), kind = Field.Kind.ADDRESS),
                                Field("key", s(R.string.cn_ai_key), help = s(if (aiSet) R.string.cn_ai_key_keep else R.string.cn_ai_key_help), kind = Field.Kind.SECRET, optional = true),
                            ),
                            s(if (aiSet) R.string.cn_save else R.string.cn_connect), "PUT", "$PLANTS_PATH/ai", reload = reload,
                            body = { v -> Api.obj("url" to v["url"], "model" to v["model"], "key" to v["key"]) },
                        )
                    },
                    if (aiSet) SettingsRow.Action(s(R.string.cn_ai_stop), danger = true) { a ->
                        sure(a, s(R.string.cn_ai_stop_title), s(R.string.cn_ai_stop_sure), s(R.string.cn_stop)) {
                            change("PUT", "$PLANTS_PATH/ai", Api.obj("url" to ""), reload = reload)
                        }
                    } else null,
                )),
                SettingsSection(s(R.string.cn_sensors), listOf(
                    SettingsRow.Note(s(if (p.obj("sensors").bool("haConnected")) R.string.cn_sensors_on else R.string.cn_sensors_off)),
                )),
            )
        }
        return SettingsPage(PLANTS, s(R.string.cn_plants), R.drawable.cn_ic_plant, s(R.string.cn_plants_desc), sections)
    }

    // ---- Warranties (Plenty Warranty): reminders for everyone, until each person picks their own
    private fun warranties(): SettingsPage {
        val w = get(WARRANTY_PATH)
        val d = w.obj("defaults")
        val sections = if (w == null || d == null) waiting(WARRANTY_PATH) else {
            val remind = d["remind"]?.let { (it as? kotlinx.serialization.json.JsonArray)?.mapNotNull { x -> (x as? kotlinx.serialization.json.JsonPrimitive)?.content?.toIntOrNull() } }.orEmpty()
            // the whole set goes back each time (the server keeps one record for the household)
            fun save(vararg x: Pair<String, Any?>) {
                val now = linkedMapOf<String, Any?>(
                    "remind" to remind, "hour" to (d.int("hour") ?: 9), "soonDays" to (d.int("soonDays") ?: 30), "expired" to (d["expired"] == null || d.bool("expired")),
                    "claimDays" to (d.int("claimDays") ?: 14), "newPlace" to (d.str("newPlace") ?: "private"), "defaultMonths" to (d.int("defaultMonths") ?: 12),
                )
                x.forEach { (k, v) -> now[k] = v }
                change("PUT", WARRANTY_PATH, Api.obj(*now.toList().toTypedArray()), reload = listOf(WARRANTY_PATH))
            }
            val days = listOf(90, 60, 30, 14, 7, 3, 1, 0)
            listOf(
                note(s(R.string.cn_warranty_intro)),
                SettingsSection(null, listOf(
                    SettingsRow.Choice(s(R.string.cn_warranty_months), s(R.string.cn_warranty_months_info),
                        options = { (listOf(3, 6, 12, 24, 36, 60) + (d.int("defaultMonths") ?: 12)).distinct().sorted().map { m -> m to resources.getQuantityString(R.plurals.cn_months_n, m, m) } },
                        get = { d.int("defaultMonths") ?: 12 }, set = { v -> save("defaultMonths" to v) }),
                )),
                SettingsSection(s(R.string.cn_warranty_remind), days.map { n ->
                    SettingsRow.Toggle(if (n == 0) s(R.string.cn_warranty_on_day) else resources.getQuantityString(R.plurals.cn_days_before, n, n), get = { n in remind }, set = { on ->
                        val want = (if (on) remind + n else remind - n).distinct().sortedDescending()
                        if (want.size > MAX_REMINDERS) {
                            Ui.problem(this, s(R.string.cn_warranty_remind), s(R.string.cn_warranty_too_many, MAX_REMINDERS))
                            screen.draw()
                        } else {
                            save("remind" to want)
                        }
                    })
                }),
                SettingsSection(null, listOf(
                    SettingsRow.Choice(s(R.string.cn_warranty_hour), options = { (6..21).map { hr -> hr to hourName(hr) } },
                        get = { d.int("hour") ?: 9 }, set = { v -> save("hour" to v) }),
                    SettingsRow.Choice(s(R.string.cn_warranty_soon), s(R.string.cn_warranty_soon_info), options = { listOf(7, 14, 30, 60, 90).map { n -> n to s(R.string.cn_days_or_less, n) } },
                        get = { d.int("soonDays") ?: 30 }, set = { v -> save("soonDays" to v) }),
                    SettingsRow.Toggle(s(R.string.cn_warranty_expired), get = { d["expired"] == null || d.bool("expired") }, set = { on -> save("expired" to on) }),
                    SettingsRow.Choice(s(R.string.cn_warranty_claims), options = { listOf(0 to s(R.string.cn_never_nudge)) + listOf(7, 14, 30).map { n -> n to s(R.string.cn_every_days, n) } },
                        get = { d.int("claimDays") ?: 14 }, set = { v -> save("claimDays" to v) }),
                    SettingsRow.Choice(s(R.string.cn_warranty_new), options = { listOf("private" to s(R.string.cn_warranty_new_private), "household" to s(R.string.cn_warranty_new_household)) },
                        get = { d.str("newPlace") ?: "private" }, set = { v -> save("newPlace" to v) }),
                )),
            )
        }
        return SettingsPage(WARRANTIES, s(R.string.cn_warranties), R.drawable.cn_ic_receipt, s(R.string.cn_warranties_desc), sections)
    }

    /** An hour of the day as this phone shows times ("9:00 am" or "09:00"). */
    private fun hourName(hour: Int): String {
        val at = java.util.Calendar.getInstance().apply {
            set(java.util.Calendar.HOUR_OF_DAY, hour)
            set(java.util.Calendar.MINUTE, 0)
        }
        return android.text.format.DateFormat.getTimeFormat(this).format(at.time)
    }

    // ---- updating the server (through the updater container next to it)
    private var updating = false

    private fun updateRow(): SettingsRow {
        val u = get(UPDATE_PATH)
        val now = u.str("version") ?: ""
        val latest = u.str("latest")
        val available = u.bool("available")
        return SettingsRow.Action(
            s(R.string.cn_update), s(R.string.cn_update_info),
            value = {
                when {
                    updating -> s(R.string.cn_updating)
                    u == null -> s(R.string.cn_loading)
                    available && latest != null -> s(R.string.cn_update_to, latest)
                    else -> s(R.string.cn_update_latest, now)
                }
            },
            icon = R.drawable.cn_ic_update,
        ) { a ->
            when {
                updating || u == null -> {}
                u.bool("canUpdate") != true -> Ui.problem(a, s(R.string.cn_update), u.str("how") ?: s(R.string.cn_update_no_updater))
                else -> sure(a, s(R.string.cn_update),
                    if (available && latest != null) s(R.string.cn_update_sure, now, latest) else s(R.string.cn_update_sure_same, now),
                    s(R.string.cn_update_now)) {
                    change("POST", UPDATE_PATH, reload = emptyList()) {
                        updating = true
                        screen.draw()
                        waitForServer(now, System.currentTimeMillis())
                    }
                }
            }
        }
    }

    /** Asks the server for its version every few seconds until it's back (a new version, or the same one restarted). */
    private fun waitForServer(was: String, since: Long) {
        android.os.Handler(mainLooper).postDelayed({
            if (isDestroyed) return@postDelayed
            Api.call(this, "GET", "/api/v1/health") { out, _ ->
                val v = out.str("version")
                val gone = System.currentTimeMillis() - since
                when {
                    v != null && (v != was || gone > 60_000) -> {
                        updating = false
                        forget(listOf(UPDATE_PATH, OVERVIEW))
                        screen.draw()
                        PlentyDialogs.show(this, s(R.string.cn_update), if (v != was) s(R.string.cn_update_done, v) else s(R.string.cn_update_same, v), s(org.fossify.commons.R.string.ok), {})
                    }
                    gone > 5 * 60_000 -> {
                        updating = false
                        screen.draw()
                        Ui.problem(this, s(R.string.cn_update), s(R.string.cn_update_slow))
                    }
                    else -> waitForServer(was, since)
                }
            }
        }, 4000)
    }

    // ---- the household's own things: calendars, notes, to-do lists, family contacts
    private fun houseTitle(coll: String) = s(when (coll) {
        "calendars" -> R.string.cn_house_calendars
        "notes" -> R.string.cn_house_notes
        "todo" -> R.string.cn_house_lists
        else -> R.string.cn_house_contacts
    })

    private fun houseIcon(coll: String) = when (coll) {
        "calendars" -> R.drawable.cn_ic_calendar
        "notes" -> R.drawable.cn_ic_note
        "todo" -> org.fossify.commons.R.drawable.plenty_ic_checklist
        else -> R.drawable.cn_ic_people
    }

    private fun shareChoices() = listOf("private" to s(R.string.cn_share_private), "household:view" to s(R.string.cn_share_view), "household" to s(R.string.cn_share_edit))

    /** The household's colours to start from (the web page's default first), and the family's accent colours. */
    private fun colours() = (listOf(0xFF3A8F5C.toInt()) + PlentyTheme.ACCENT_COLORS).distinct()

    /** Recently deleted (server 0.11.1): everything deleted in the last 30 days, each with Put back. */
    private fun deleted(): SettingsPage {
        val key = "/api/v1/web/deleted"
        val l = get(key)
        val sections = if (l == null) waiting(key) else listOf(
            note(s(R.string.cn_deleted_info)),
            SettingsSection(null, l.list("items").map { it2 ->
                // private things are never named, here or on the web page (0.21.0)
                val name = if (it2.bool("hidden")) s(R.string.cn_private_thing) else it2.str("name") ?: "?"
                val by = it2.str("by")?.let { s(R.string.cn_deleted_by, it) } ?: ""
                val old = if (it2.bool("oldInstall")) " · " + s(R.string.cn_deleted_old) else ""
                SettingsRow.Action(name, "${it2.str("kind") ?: ""} · ${it2.str("owner") ?: ""} · ${s(R.string.cn_deleted_when, ago(it2.long("deleted")))}$by$old") { a ->
                    sure(a, s(R.string.cn_deleted_back), s(R.string.cn_deleted_back_sure, name), s(R.string.cn_deleted_back)) {
                        change("POST", "/api/v1/web/deleted/restore", Api.obj("c" to (it2.str("c") ?: ""), "id" to (it2.str("id") ?: "")), reload = listOf(key)) {
                            Ui.done(this, s(R.string.cn_deleted_back_done, name))
                        }
                    }
                }
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_deleted_none))) }),
        )
        return SettingsPage(DELETED, s(R.string.cn_deleted), org.fossify.commons.R.drawable.plenty_ic_bin, s(R.string.cn_deleted_desc), sections)
    }

    /** Is the app called [key] turned on? (Servers before 0.21.0 have no switches: everything's on.) */
    private fun appOn(o: JsonObject?, key: String) = o?.get("apps") == null || o.list("apps").any { it.str("key") == key && it.bool("on") }

    /** Which apps the server syncs, each with a switch (0.21.0). */
    private fun apps(): SettingsPage {
        val o = get(OVERVIEW)
        fun row(a: JsonObject): SettingsRow {
            val key = a.str("key") ?: ""
            val name = a.str("name") ?: key
            val syncs = a.str("syncs")
            val info = if (syncs.isNullOrBlank()) null else s(R.string.cn_app_syncs, syncs)
            return SettingsRow.Toggle(name, info, get = { a.bool("on") }, set = { on ->
                fun go() = change("PUT", "/api/v1/web/apps/$key", Api.obj("on" to on), reload = listOf(OVERVIEW))
                if (on) go() else PlentyDialogs.show(this, s(R.string.cn_app_off_title, name), s(R.string.cn_app_off_sure), s(R.string.cn_app_off), { go() }, cancel, { screen.draw() })
            }, summary = {
                a.obj("wanted")?.str("name")?.let { s(R.string.cn_app_wanted, it) } ?: a.long("synced")?.takeIf { a.bool("on") }?.let { s(R.string.cn_app_last, ago(it)) }
            })
        }
        val sections = if (o == null) waiting(OVERVIEW) else {
            val on = o.list("apps").filter { it.bool("on") }
            val off = o.list("apps").filterNot { it.bool("on") }
            listOfNotNull(
                if (on.isEmpty()) null else SettingsSection(s(R.string.cn_apps_yours), on.map { row(it) }),
                if (off.isEmpty()) null else SettingsSection(s(R.string.cn_apps_more), off.map { row(it) }),
            )
        }
        return SettingsPage(APPS, s(R.string.cn_apps_page), R.drawable.cn_ic_apps, s(R.string.cn_apps_desc), sections)
    }

    /** A calendar's, note's or list's public link (0.21.0): on or off, read only or read and write, and when it stops. [ref]: "notes:<id>". */
    private fun publicLink(ref: String): SettingsPage {
        val path = "/api/v1/web/public/" + ref.substringBefore(':') + "/" + ref.substringAfter(':')
        val f = get(path)
        val l = f.obj("link")
        fun put(vararg x: Pair<String, Any?>) = change("PUT", path, Api.obj(*x), reload = listOf(path))
        val sections = when {
            f == null -> waiting(path)
            l == null -> listOf(note(s(R.string.cn_public_desc)), SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_feed_make), icon = R.drawable.cn_ic_link) { _ -> put("mode" to "read") })))
            else -> {
                val on = l.bool("on")
                val url = l.str("url")
                val sub = l.str("subscribe")
                val line = listOfNotNull(
                    l.long("used")?.let { s(R.string.cn_feed_used, ago(it)) } ?: s(R.string.cn_feed_not_used),
                    l.long("expires")?.let { s(R.string.cn_feed_stops, date(it)) } ?: s(R.string.cn_feed_forever),
                    if (l.bool("outside")) null else s(R.string.cn_feed_home_only),
                ).joinToString(" · ")
                fun copy(title: Int, link: String) = SettingsRow.Action(s(title), icon = R.drawable.cn_ic_link) { a ->
                    if (JoinQr.copyLink(a, link)) Ui.done(a, s(R.string.cn_copied)) else Ui.problem(a, s(R.string.cn_public), s(R.string.cn_copy_failed))
                }
                listOfNotNull(
                    SettingsSection(null, listOf(SettingsRow.Toggle(s(R.string.cn_public_on), get = { on }, set = { want -> put("on" to want) }))),
                    if (!on) null else SettingsSection(null, listOfNotNull(
                        SettingsRow.Choice(s(R.string.cn_public_mode), options = { listOf("read" to s(R.string.cn_public_read), "write" to s(R.string.cn_public_write)) }, get = { l.str("mode") ?: "read" }, set = { v -> put("mode" to v) }),
                        SettingsRow.Choice(s(R.string.cn_feed_until), options = {
                            listOf(KEEP_UNTIL to (l.long("expires")?.let { date(it) } ?: s(R.string.cn_never)), 1 to s(R.string.cn_feed_1_day), 7 to s(R.string.cn_feed_1_week), 30 to s(R.string.cn_feed_1_month), 90 to s(R.string.cn_feed_3_months), 365 to s(R.string.cn_feed_1_year)) +
                                (if (l.long("expires") != null) listOf(0 to s(R.string.cn_never)) else emptyList())
                        }, get = { KEEP_UNTIL }, set = { v -> if (v != KEEP_UNTIL) put("expiresDays" to v.takeIf { it > 0 }) }),
                        if (l.str("mode") == "write") SettingsRow.Note(s(R.string.cn_public_write_note)) else null,
                        SettingsRow.Note((url ?: s(R.string.cn_feed_no_public)) + "\n" + line),
                        url?.let { copy(R.string.cn_copy_link, it) },
                        sub?.let { copy(R.string.cn_public_copy_calendar, it) },
                    )),
                    if (!on) null else SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_feed_new), danger = true) { a ->
                        sure(a, s(R.string.cn_feed_new), s(R.string.cn_feed_new_sure), s(R.string.cn_feed_new)) { put("renew" to true) }
                    })),
                )
            }
        }
        return SettingsPage(PUBLIC + ref, s(R.string.cn_public), R.drawable.cn_ic_link, s(R.string.cn_public_desc), sections)
    }

    // ---- Restock (0.21.0): its phones. The rest (shop data, settings, moving) is on the web page.
    private fun restockName(p: JsonObject?) = p.str("label")?.ifBlank { null } ?: p.str("name") ?: "?"

    private fun restockPhones(l: JsonObject?) = l.list("phones").filter { (it.str("status") ?: "active") == "active" }

    /** "2026-12-09T01:02:03.000Z" as "5 minutes ago". */
    private fun agoIso(iso: String?): String = ago(iso?.let {
        try {
            SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.ROOT).apply { timeZone = java.util.TimeZone.getTimeZone("UTC") }.parse(it.take(19))?.time
        } catch (_: java.text.ParseException) {
            null
        }
    })

    private fun restock(): SettingsPage {
        val l = get(RESTOCK_PATH)
        val sections = if (l == null) waiting(RESTOCK_PATH) else listOf(
            SettingsSection(s(R.string.cn_restock_phones), restockPhones(l).map { p ->
                SettingsRow.Page(restockName(p), R.drawable.cn_ic_device, RESTOCK_PHONE + (p.str("device") ?: ""),
                    summary = { listOfNotNull(if (p.str("role") == "admin") s(R.string.cn_admin_yes) else null, agoIso(p.str("lastSeen"))).joinToString(" · ") })
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_house_none))) }),
            SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_restock_add), icon = R.drawable.cn_ic_qr) { _ ->
                var code: String? = null
                Form.show(this, s(R.string.cn_restock_add), null, listOf(Field("label", s(R.string.cn_name_hint), help = s(R.string.cn_restock_add_help), maxLength = 60)), s(R.string.cn_restock_code)) { v, back ->
                    Api.call(this, "POST", RESTOCK_PATH, Api.obj("label" to v["label"])) { out, p ->
                        code = out.str("code")
                        back(p)
                        code?.let { JoinQr.showText(this, s(R.string.cn_restock_scan, v["label"].orEmpty()), it, s(R.string.cn_restock_steps)) { forget(listOf(RESTOCK_PATH)); screen.draw() } }
                    }
                }
            })),
            note(s(R.string.cn_restock_note)),
        )
        return SettingsPage(RESTOCK, s(R.string.cn_restock), org.fossify.commons.R.drawable.plenty_ic_checklist, s(R.string.cn_restock_desc), sections)
    }

    private fun restockPhone(id: String): SettingsPage {
        val l = get(RESTOCK_PATH)
        val all = restockPhones(l)
        val p = all.firstOrNull { it.str("device") == id }
        val name = restockName(p)
        val path = "$RESTOCK_PATH/$id"
        val admin = p.str("role") == "admin"
        val only = admin && all.count { it.str("role") == "admin" } == 1
        val sections = if (l == null) waiting(RESTOCK_PATH) else if (p == null) listOf(note(s(R.string.cn_gone))) else listOfNotNull(
            SettingsSection(null, listOfNotNull(
                SettingsRow.Action(s(R.string.cn_rename), value = { name }) { _ ->
                    form(s(R.string.cn_rename), null, listOf(Field("label", s(R.string.cn_name_hint), initial = name, maxLength = 60)), s(R.string.cn_save), "PATCH", path, reload = listOf(RESTOCK_PATH), body = { v -> Api.obj("label" to v["label"]) })
                },
                if (only) SettingsRow.Note(s(R.string.cn_restock_only_admin)) else SettingsRow.Toggle(s(R.string.cn_restock_admin), s(R.string.cn_restock_admin_info), get = { admin }, set = { on ->
                    change("PATCH", path, Api.obj("role" to if (on) "admin" else "user"), reload = listOf(RESTOCK_PATH))
                }),
                SettingsRow.Note(listOfNotNull(p.str("version")?.let { "Restock $it" }, s(R.string.cn_app_last, agoIso(p.str("lastSeen")))).joinToString(" · ")),
            )),
            if (only) null else SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_restock_remove), danger = true) { a ->
                sure(a, s(R.string.cn_restock_remove), s(R.string.cn_restock_remove_sure, name), s(R.string.cn_restock_remove)) {
                    change("DELETE", path, Api.obj(), reload = listOf(RESTOCK_PATH)) { finishPage() }
                }
            })),
        )
        return SettingsPage(RESTOCK_PHONE + id, name, R.drawable.cn_ic_device, s(R.string.cn_restock), sections)
    }

    private fun house(coll: String): SettingsPage {
        val key = "/api/v1/web/list/$coll"
        val l = get(key)
        val sections = if (l == null) waiting(key) else listOf(
            SettingsSection(null, l.list("items").filter { it.bool("household") && (coll != "todo" || it.str("kind") == "list") && it.str("kind") != "link" }.map { it2 ->
                SettingsRow.Page(it2.str("label") ?: "?", houseIcon(coll), ITEM + coll + ":" + (it2.str("id") ?: ""), summary = { it2.str("share") })
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_house_none))) }),
            SettingsSection(null, listOf(SettingsRow.Note(s(R.string.cn_hidden_note)))),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_house_new), icon = houseIcon(coll)) { _ ->
                    val notes = coll == "notes"
                    form(
                        s(R.string.cn_house_new), s(R.string.cn_house_desc),
                        listOf(Field(if (notes) "title" else "name", s(if (notes) R.string.cn_house_title else R.string.cn_house_name), maxLength = 60)),
                        s(R.string.cn_make_it), "POST", "/api/v1/web/items/$coll", reload = listOf(key), codes = if (notes) mapOf("name" to "title") else emptyMap(),
                        body = { v ->
                            when (coll) {
                                "notes" -> Api.obj("title" to v["title"], "text" to "", "share" to "household")
                                "calendars" -> Api.obj("name" to v["name"], "color" to "#3A8F5C", "share" to "household:view")
                                "todo" -> Api.obj("name" to v["name"], "color" to "#2FBF71", "share" to "household")
                                else -> Api.obj("name" to v["name"], "share" to "household:view")
                            }
                        },
                    ) { out -> out.str("id")?.let { PlentySettingsScreen.open(this, AdminActivity::class.java, "$ITEM$coll:$it") } }
                },
            )),
        )
        return SettingsPage(HOUSE + coll, houseTitle(coll), houseIcon(coll), s(R.string.cn_house_desc), sections)
    }

    private fun item(ref: String): SettingsPage {
        val coll = ref.substringBefore(':')
        val id = ref.substringAfter(':')
        val key = "/api/v1/web/items/$coll/$id"
        val it0 = get(key)
        val d = it0.obj("data")
        val label = d.str("name") ?: d.str("title") ?: "?"
        val reload = listOf(key, "/api/v1/web/list/$coll")
        fun patch(vararg x: Pair<String, Any?>) = change("PATCH", key, Api.obj(*x), reload = reload)
        fun edit(title: String, field: Field, code: Map<String, String> = emptyMap(), body: (String) -> JsonObject) =
            form(title, null, listOf(field), s(R.string.cn_save), "PATCH", key, reload = reload, codes = code, body = { v -> body(v[field.key].orEmpty()) })
        val rows = ArrayList<SettingsRow>()
        if (it0 != null) {
            val notes = coll == "notes"
            rows.add(SettingsRow.Action(s(if (notes) R.string.cn_house_title else R.string.cn_house_name), value = { label }) { _ ->
                val k = if (notes) "title" else "name"
                edit(s(R.string.cn_rename), Field(k, s(if (notes) R.string.cn_house_title else R.string.cn_house_name), initial = label, maxLength = 60), if (notes) mapOf("name" to "title") else emptyMap()) { v -> Api.obj(k to v) }
            })
            if (coll == "calendars" || coll == "todo") rows.add(SettingsRow.Colour(
                s(R.string.cn_house_colour), s(R.string.cn_house_colour_info), palette = colours(),
                get = { ColourDialog.parse(d.str("color")) ?: colours().first() },
                set = { c -> patch("color" to ColourDialog.code(c)) },
            ))
            // 0.21.0 servers: a public link, to read, or to read and change. Older ones: a calendar's view-only link.
            val linkable = coll == "calendars" || coll == "todo" || (notes && !d.bool("locked"))
            if (data[OVERVIEW]?.get("apps") != null || get(OVERVIEW)?.get("apps") != null) {
                if (linkable) rows.add(SettingsRow.Page(s(R.string.cn_public), R.drawable.cn_ic_link, "$PUBLIC$coll:$id"))
            } else if (coll == "calendars") rows.add(SettingsRow.Page(s(R.string.cn_feed), R.drawable.cn_ic_link, FEED + id,
                summary = { s(if (data["/api/v1/web/list/calendars"].list("items").firstOrNull { c -> c.str("id") == id }.obj("feed") != null) R.string.cn_feed_on else R.string.cn_feed_none) }))
            if (notes) rows.add(SettingsRow.Action(s(R.string.cn_house_text), value = { d.str("text")?.take(40) }) { _ ->
                edit(s(R.string.cn_house_text), Field("text", s(R.string.cn_house_text), initial = d.str("text") ?: "", kind = Field.Kind.LONG, optional = true)) { v -> Api.obj("text" to v) }
            })
            if (coll == "contacts") {
                val phones = d.strings("phones").joinToString(", ")
                val emails = d.strings("emails").joinToString(", ")
                rows.add(SettingsRow.Action(s(R.string.cn_house_phones), value = { phones.ifEmpty { null } }) { _ ->
                    edit(s(R.string.cn_house_phones), Field("phones", s(R.string.cn_house_phones), initial = phones, help = s(R.string.cn_commas), optional = true)) { v -> Api.obj("phones" to listOfCommas(v)) }
                })
                rows.add(SettingsRow.Action(s(R.string.cn_house_emails), value = { emails.ifEmpty { null } }) { _ ->
                    edit(s(R.string.cn_house_emails), Field("emails", s(R.string.cn_house_emails), initial = emails, help = s(R.string.cn_commas), kind = Field.Kind.ADDRESS, optional = true)) { v -> Api.obj("emails" to listOfCommas(v)) }
                })
                rows.add(SettingsRow.Action(s(R.string.cn_house_contact_notes), value = { d.str("notes")?.take(40) }) { _ ->
                    edit(s(R.string.cn_house_contact_notes), Field("notes", s(R.string.cn_house_contact_notes), initial = d.str("notes") ?: "", kind = Field.Kind.LONG, optional = true, maxLength = 5000)) { v -> Api.obj("notes" to v) }
                })
            }
            rows.add(SettingsRow.Choice(title = s(R.string.cn_house_share), options = { shareChoices() }, get = { it0.str("share")?.takeIf { sh -> shareChoices().any { c -> c.first == sh } } ?: "household:view" }, set = { v -> patch("share" to v) }))
        }
        val sections = if (it0 == null) waiting(key) else listOf(
            SettingsSection(null, rows),
            note(s(R.string.cn_house_desc)),
            SettingsSection(null, listOf(SettingsRow.Action(s(R.string.cn_house_delete), danger = true) { a ->
                sure(a, s(R.string.cn_house_delete), s(R.string.cn_house_delete_sure, label), s(R.string.cn_house_delete)) {
                    change("DELETE", key, reload = reload) { finishPage() }
                }
            })),
        )
        return SettingsPage(ITEM + ref, label, houseIcon(coll), houseTitle(coll), sections)
    }

    private fun listOfCommas(v: String) = v.split(',').map { x -> x.trim() }.filter { x -> x.isNotEmpty() }

    private fun appName(app: String?) = when (app) {
        null -> null
        "talk" -> "Plenty Talk"
        "phone" -> "Plenty Phone"
        "messages" -> "Plenty Messages"
        "contacts" -> "Plenty Contacts"
        "calendar" -> "Plenty Calendar"
        "notes" -> "Plenty Notes"
        "todo" -> "Plenty To Do"
        "maps" -> "Plenty Maps"
        "clock" -> "Plenty Clock"
        "recorder" -> "Plenty Voice Recorder"
        "wallet" -> "Plenty Wallet"
        "recipes" -> "Plenty Recipes"
        "warranty" -> "Plenty Warranty"
        "gallery" -> "Plenty Gallery"
        "plants" -> "Plenty Plants"
        "music" -> "Plenty Music"
        "files" -> "Plenty Files"
        "weather" -> "Plenty Weather"
        "mail" -> "Plenty Mail"
        "connect" -> "Plenty Connect"
        "budget" -> "Plenty Budget"
        "pricetracker" -> "Plenty Price Tracker"
        "restock" -> "Restock"
        else -> app
    }

    // ---- calendar links
    private fun links(): SettingsPage {
        val l = get(LINKS_LIST)
        val st = get(LINKS_PATH)
        val sections = if (l == null) waiting(LINKS_LIST) else listOf(
            SettingsSection(null, l.list("items").filter { it.str("kind") == "link" }.map { c ->
                val state = st.obj("status").obj(c.str("id") ?: "")
                SettingsRow.Page(c.str("label") ?: "?", R.drawable.cn_ic_link, LINK + (c.str("id") ?: ""),
                    summary = { state.str("error") ?: linkCount(state) })
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_links_none))) }),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_link_add), icon = R.drawable.cn_ic_link) { _ ->
                    form(
                        s(R.string.cn_link_add), null, listOf(
                            Field("name", s(R.string.cn_name_hint), example = s(R.string.cn_link_name_example), maxLength = 60),
                            Field("url", s(R.string.cn_link_url), example = "https://example.com/calendar.ics", help = s(R.string.cn_link_url_help), kind = Field.Kind.ADDRESS),
                        ),
                        s(R.string.cn_link_add_yes), "POST", LINKS_PATH, reload = listOf(LINKS_LIST, LINKS_PATH),
                        body = { v -> Api.obj("name" to v["name"], "url" to v["url"]) },
                    )
                },
            )),
        )
        return SettingsPage(LINKS, s(R.string.cn_links), R.drawable.cn_ic_link, s(R.string.cn_links_desc), sections)
    }

    private fun linkCount(state: JsonObject?): String {
        val n = state.int("count") ?: 0
        return resources.getQuantityString(R.plurals.cn_link_count, n, n, ago(state.long("at")))
    }

    private fun link(id: String): SettingsPage {
        val l = get(LINKS_LIST)
        val st = get(LINKS_PATH)
        val c = l.list("items").firstOrNull { it.str("id") == id }
        val name = c.str("label") ?: "?"
        val state = st.obj("status").obj(id)
        val reload = listOf(LINKS_LIST, LINKS_PATH)
        val sections = if (l == null) waiting(LINKS_LIST) else if (c == null) listOf(note(s(R.string.cn_gone))) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Note(state.str("error")?.let { s(R.string.cn_failed, it) } ?: linkCount(state)),
                SettingsRow.Action(s(R.string.cn_link_check), icon = org.fossify.commons.R.drawable.plenty_ic_sync) { _ ->
                    change("POST", "$LINKS_PATH/$id/refresh", reload = reload)
                },
                SettingsRow.Choice(
                    title = s(R.string.cn_link_often),
                    options = { listOf("hourly" to s(R.string.cn_hourly), "daily" to s(R.string.cn_daily), "weekly" to s(R.string.cn_weekly)) },
                    get = { c.str("refresh") ?: "daily" },
                    set = { v -> change("PATCH", "$LINKS_PATH/$id", Api.obj("refresh" to v), reload = reload) },
                ),
                // who sees it: everyone by default, or just some people (always view only: its events come from the website)
                SettingsRow.Action(s(R.string.cn_link_who), s(R.string.cn_link_who_info), value = { c.str("share") ?: "" }) { a ->
                    val raw = c.str("shareRaw") ?: "household:view"
                    org.plentysoftware.share.ShareSheet.show(a, s(R.string.cn_link_who), raw, org.plentysoftware.share.ShareSheet.Place.FAMILY, allowDevice = false) { share, place ->
                        val want = if (place == org.plentysoftware.share.ShareSheet.Place.FAMILY) share else "private"
                        change("PATCH", "$LINKS_PATH/$id", Api.obj("share" to want), reload = reload)
                    }
                },
                SettingsRow.Action(s(R.string.cn_rename), value = { name }) { _ ->
                    form(s(R.string.cn_rename), null, listOf(Field("name", s(R.string.cn_name_hint), initial = name, maxLength = 60)), s(R.string.cn_save),
                        "PATCH", "$LINKS_PATH/$id", reload = reload, body = { v -> Api.obj("name" to v["name"]) })
                },
            )),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_link_remove), danger = true) { a ->
                    sure(a, s(R.string.cn_link_remove), s(R.string.cn_link_remove_sure, name), s(R.string.cn_link_remove)) {
                        change("DELETE", "$LINKS_PATH/$id", reload = reload) { finishPage() }
                    }
                },
            )),
        )
        return SettingsPage(LINK + id, name, R.drawable.cn_ic_link, s(R.string.cn_links_desc), sections)
    }

    // ---- backups
    private fun backups(): SettingsPage {
        val b = get(BACKUPS_PATH)
        val sections = if (b == null) waiting(BACKUPS_PATH) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_backup_now), icon = org.fossify.commons.R.drawable.plenty_ic_backup) { _ ->
                    change("POST", BACKUPS_PATH, reload = listOf(BACKUPS_PATH)) { Ui.done(this, s(R.string.cn_backup_made)) }
                },
                SettingsRow.Choice(
                    title = s(R.string.cn_keep),
                    info = s(R.string.cn_keep_info),
                    options = { listOf(1, 3, 6, 12, 0).map { m -> m to (if (m == 0) s(R.string.cn_forever) else resources.getQuantityString(R.plurals.cn_months_n, m, m)) } },
                    get = { b.int("keepMonths") ?: 3 },
                    set = { m -> change("PUT", BACKUPS_PATH, Api.obj("keepMonths" to m), reload = listOf(BACKUPS_PATH)) },
                ),
            )),
            SettingsSection(s(R.string.cn_server_backups), b.list("server").map { x ->
                val date = x.str("date") ?: "?"
                SettingsRow.Action(date, s(R.string.cn_restore_info), value = { Formatter.formatShortFileSize(this, x.long("size") ?: 0) }) { a ->
                    sure(a, s(R.string.cn_restore), s(R.string.cn_restore_sure, date), s(R.string.cn_restore)) {
                        change("POST", "$BACKUPS_PATH/restore", Api.obj("date" to date, "confirm" to date), reload = listOf(BACKUPS_PATH)) {
                            PlentyDialogs.show(this, s(R.string.cn_restore), s(R.string.cn_restoring), s(org.fossify.commons.R.string.ok), {})
                        }
                    }
                }
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_backups_none))) }),
            SettingsSection(s(R.string.cn_phone_backups), b.list("phones").map { x ->
                SettingsRow.Note((x.str("phone") ?: "?") + " · " + (appName(x.str("app")) ?: "") + " · " + date(x.long("made")) + " · " + Formatter.formatShortFileSize(this, x.long("size") ?: 0))
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_backups_none))) }),
        )
        return SettingsPage(BACKUPS, s(R.string.cn_backups), org.fossify.commons.R.drawable.plenty_ic_backup, s(R.string.cn_backups_desc), sections)
    }

    private fun date(ms: Long?) = if (ms == null) "" else android.text.format.DateFormat.getMediumDateFormat(this).format(Date(ms))

    // ---- maps
    private fun maps(): SettingsPage {
        val m = get(MAPS_PATH)
        val sections = if (m == null) waiting(MAPS_PATH) else listOf(
            SettingsSection(null, listOf(
                SettingsRow.Toggle(s(R.string.cn_maps_prefer), s(R.string.cn_maps_prefer_info), get = { m.bool("preferServer") }, set = { on ->
                    change("PUT", MAPS_PATH, Api.obj("preferServer" to on), reload = listOf(MAPS_PATH))
                }),
            )),
            SettingsSection(s(R.string.cn_maps_on_server), m.list("regions").map { r ->
                val name = r.str("name") ?: "?"
                SettingsRow.Action(name.removeSuffix(".mwm"), value = { Formatter.formatShortFileSize(this, r.long("size") ?: 0) }) { a ->
                    sure(a, name, s(R.string.cn_map_remove_sure, name), s(org.fossify.commons.R.string.delete)) {
                        change("DELETE", "$MAPS_PATH/" + android.net.Uri.encode(name), reload = listOf(MAPS_PATH))
                    }
                }
            }.ifEmpty { listOf(SettingsRow.Note(s(R.string.cn_maps_none))) }),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.cn_map_add), s(R.string.cn_map_add_info), icon = R.drawable.cn_ic_map) { a ->
                    try {
                        pickMap.launch(arrayOf("application/octet-stream", "*/*"))
                    } catch (_: Exception) {
                        Ui.problem(a, s(R.string.cn_map_add), s(R.string.cn_no_file_picker))
                    }
                },
            )),
        )
        return SettingsPage(MAPS, s(R.string.cn_maps), R.drawable.cn_ic_map, s(R.string.cn_maps_desc), sections)
    }

    // ---- the server's addresses: Local (at home) and Public (away from home), the same words as the join code
    private fun addresses(): SettingsPage {
        val o = get(OVERVIEW)
        val a = o.obj("addresses")
        val home = a.str("home")
        val away = a.str("away")
        val edit = { _: Activity ->
            form(
                s(R.string.cn_addresses), s(R.string.cn_addresses_desc), listOf(
                    Field("home", s(R.string.cn_home), example = s(R.string.cn_home_hint), initial = home ?: "", help = s(R.string.cn_home_help), kind = Field.Kind.ADDRESS, optional = true),
                    Field("away", s(R.string.cn_away), example = s(R.string.cn_away_hint), initial = away ?: "", help = s(R.string.cn_away_help), kind = Field.Kind.ADDRESS, optional = true),
                ),
                s(R.string.cn_save), "PUT", "/api/v1/web/addresses",
                body = { v -> Api.obj("home" to v["home"], "away" to v["away"]) },
            ) { Ui.done(this, s(R.string.cn_addresses_saved)) }
        }
        val sections = if (o == null) waiting(OVERVIEW) else listOf(SettingsSection(null, listOf(
            SettingsRow.Action(s(R.string.cn_home), value = { home ?: s(R.string.cn_not_set) }, onClick = edit),
            SettingsRow.Action(s(R.string.cn_away), value = { away ?: s(R.string.cn_not_set) }, onClick = edit),
        )), note(s(R.string.cn_addresses_note)))
        return SettingsPage(ADDRESSES, s(R.string.cn_addresses), org.fossify.commons.R.drawable.plenty_ic_globe, s(R.string.cn_addresses_desc), sections)
    }

    /** Sends a map region file (.mwm) to the server, streamed, checked by its sha256. */
    private fun uploadMap(uri: android.net.Uri) {
        val name = try {
            contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
        } catch (_: Exception) {
            null
        }.orEmpty().substringAfterLast('/')
        if (!Regex("^[A-Za-z0-9_.-]+\\.mwm$").matches(name)) {
            Ui.problem(this, s(R.string.cn_map_add), s(R.string.cn_map_not_map))
            return
        }
        Ui.done(this, s(R.string.cn_map_sending, name))
        ensureBackgroundThread {
            val problem = try {
                // read once for the checksum, then again to send
                val md = java.security.MessageDigest.getInstance("SHA-256")
                var size = 0L
                contentResolver.openInputStream(uri)!!.use { input ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        md.update(buf, 0, n)
                        size += n
                    }
                }
                val sha = android.util.Base64.encodeToString(md.digest(), android.util.Base64.URL_SAFE or android.util.Base64.NO_PADDING or android.util.Base64.NO_WRAP)
                Api.client(this).uploadStream("$MAPS_PATH/" + android.net.Uri.encode(name), size, sha) { contentResolver.openInputStream(uri)!! }
                null
            } catch (e: Exception) {
                Api.problem(this, e)
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                if (problem != null) Ui.problem(this, s(R.string.cn_map_add), problem.text)
                else Ui.done(this, s(R.string.cn_map_sent, name))
                forget(listOf(MAPS_PATH))
                screen.draw()
            }
        }
    }

    // ---- downloads
    private fun download(pageId: String): SettingsPage {
        val o = get(OVERVIEW)
        val sections = if (o == null) waiting(OVERVIEW) else {
            val counts = o.obj("counts")
            val people = o.list("people") + o.list("removed")
            listOf(
                SettingsSection(null, listOf(
                    SettingsRow.Choice(
                        title = s(R.string.cn_download_whose),
                        options = { listOf<Pair<String?, String>>(null to s(R.string.cn_download_everyone)) + people.map { it.str("id") to (it.str("name") ?: "?") } },
                        get = { downloadWho },
                        set = { downloadWho = it },
                    ),
                )),
                SettingsSection(null, (o.obj("collections")?.entries ?: emptySet()).map { (coll, label) ->
                    val name = (label as? kotlinx.serialization.json.JsonPrimitive)?.content ?: coll
                    SettingsRow.Action(name, value = { if (downloadWho == null) (counts.int(coll) ?: 0).toString() else null }) { downloadOne(coll, name) }
                }),
            )
        }
        return SettingsPage(pageId, s(R.string.cn_download), R.drawable.cn_ic_download, s(R.string.cn_download_desc), sections)
    }

    private fun downloadOne(coll: String, name: String) {
        Ui.done(this, s(R.string.cn_download_getting, name))
        ensureBackgroundThread {
            val bytes = try {
                Api.client(this).download("/api/v1/web/download/$coll" + (downloadWho?.let { "?person=" + android.net.Uri.encode(it) } ?: ""))
            } catch (e: Exception) {
                val p = Api.problem(this, e)
                runOnUiThread { if (!isDestroyed) Ui.problem(this, s(R.string.cn_download), p.text) }
                null
            } ?: return@ensureBackgroundThread
            val ext = when (coll) {
                "contacts" -> "vcf"
                "events" -> "ics"
                "calls", "todo" -> "csv"
                "notes" -> "zip"
                else -> "json"
            }
            runOnUiThread {
                pendingDownload = bytes
                saveFile.launch("plenty-$coll-" + SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date()) + ".$ext")
            }
        }
    }

    companion object {
        const val OVERVIEW = "/api/v1/web/overview"
        const val UPDATE_PATH = "/api/v1/web/update"
        const val HA_PATH = "/api/v1/web/ha"
        const val HA_ENTITIES = "/api/v1/web/ha/entities"
        const val MUSIC_PATH = "/api/v1/web/music"
        const val PLANTS_PATH = "/api/v1/web/plants"
        const val WARRANTY_PATH = "/api/v1/web/warranty-defaults"
        const val LINKS_PATH = "/api/v1/web/links"
        const val LINKS_LIST = "/api/v1/web/list/calendars"
        const val BACKUPS_PATH = "/api/v1/web/backups"
        const val MAPS_PATH = "/api/v1/web/maps"
        const val USERS = "/api/v1/web/users"
        const val PARCELS_PATH = "/api/v1/web/parcels"
        const val SESSIONS_PATH = "/api/v1/web/sessions"
        const val PARCELS = "parcels"
        const val SESSIONS = "sessions"
        const val FEED = "feed:"
        const val MB = 1024L * 1024
        const val GB = 1024L * MB
        /** The server keeps up to this many "before it ends" reminders. */
        const val MAX_REMINDERS = 6
        const val PEOPLE = "people"
        const val PERSON = "person:"
        const val BIN = "bin"
        const val DELETED = "deleted"
        const val APPS = "apps"
        const val RESTOCK = "restock"
        const val RESTOCK_PHONE = "restockphone:"
        const val RESTOCK_PATH = "/api/v1/web/restock/api/phones"
        const val PUBLIC = "public:"
        /** "Stops working": as it is now. */
        const val KEEP_UNTIL = -1
        const val BIN_PERSON = "binperson:"
        const val PHONES = "phones"
        const val PHONE = "phone:"
        const val HA = "ha"
        const val MUSIC = "music"
        const val PLANTS = "plants"
        const val WARRANTIES = "warranties"
        const val LINKS = "links"
        const val LINK = "link:"
        const val BACKUPS = "backups"
        const val MAPS = "maps"
        const val ADDRESSES = "addresses"
        const val DOWNLOAD = "download"
        const val HOUSE = "house:"
        const val ITEM = "item:"
        /** 0.22.0: the Server tab's Settings page. */
        const val SERVER_SETTINGS = "serversettings"

        /**
         * 0.22.0: the admin pages that belong to an app (its own page in Apps shows them), as on the web page, where
         * each app's page holds them. Title and page id.
         */
        fun pagesFor(key: String): List<Pair<Int, String>> = when (key) {
            "calendar" -> listOf(R.string.cn_house_calendars to HOUSE + "calendars", R.string.cn_links to LINKS)
            "notes" -> listOf(R.string.cn_house_notes to HOUSE + "notes")
            "todo" -> listOf(R.string.cn_house_lists to HOUSE + "todo")
            "talk" -> listOf(R.string.cn_house_contacts to HOUSE + "contacts")
            "music" -> listOf(R.string.cn_music to MUSIC)
            "plants" -> listOf(R.string.cn_plants to PLANTS)
            "warranty" -> listOf(R.string.cn_warranties to WARRANTIES)
            "maps" -> listOf(R.string.cn_maps to MAPS)
            "files", "gallery" -> listOf(R.string.cn_parcels to PARCELS)
            "restock" -> listOf(R.string.cn_restock to RESTOCK)
            else -> emptyList()
        }
    }
}
