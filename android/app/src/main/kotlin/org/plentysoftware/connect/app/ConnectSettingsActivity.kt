package org.plentysoftware.connect.app

import android.content.Intent
import android.os.Bundle
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentyPermissions
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages

/**
 * Plenty Connect's settings: the same layout, names and order as every Plenty app (SharedPages.main). Plenty Connect
 * first (this phone's link to the server), then Run the server (the app's own part), then Permissions (the camera, for
 * QR codes), the look, Privacy and security, and Help, Send feedback and About. It keeps no data of its own (the
 * server's backups and recycle bin are under Run the server), so Your data, Backups and Recycle bin aren't shown, and
 * it shows no notifications.
 */
class ConnectSettingsActivity : ConnectBaseActivity() {
    private lateinit var screen: PlentySettingsScreen

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
    }

    private fun s(id: Int) = getString(id)

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = emptyList(),
            // this app keeps nothing to sync: "Sync now" checks the server instead
            syncNow = { checkServer() },
            redraw = { screen.draw() },
            note = s(R.string.cn_connect_note),
        )
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        SharedPages.usesHomeAssistant = false
        PlentyPermissions.why = mapOf(PlentyPermissions.CAMERA to s(R.string.cn_why_camera))
        return SharedPages.main(
            context = this,
            icon = org.fossify.commons.R.drawable.plenty_ic_sync,
            description = s(R.string.cn_settings_desc),
            appSections = listOf(
                SettingsSection(
                    null, listOf(
                        // no words under main-menu rows: what it is for is on its own page
                        SettingsRow.Action(s(R.string.cn_admin), icon = R.drawable.cn_ic_server, visible = { Api.client(this).isJoined }) {
                            startActivity(Intent(it, AdminActivity::class.java))
                        },
                    )
                ),
            ),
            // nothing of its own to export, back up or put in a recycle bin (the server's are under Run the server)
            bin = false,
            moveData = false,
            // the Plenty Connect app shows no notifications
            notifications = false,
            helpUrl = "$REPO#help",
            about = SharedPages.AboutInfo(
                sourceUrl = REPO,
                whatsNewUrl = "$REPO/releases",
                extra = listOf(SettingsRow.Note(s(R.string.cn_privacy_note))),
            ),
        )
    }

    /** "Sync now" on the Plenty Connect page: asks the server how it is, and says. */
    private fun checkServer() {
        ensureBackgroundThread {
            val problem = try {
                Api.client(this).hello()
                null
            } catch (e: Exception) {
                Api.problem(this, e)
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                if (problem == null) Ui.done(this, s(R.string.cn_server_ok)) else Ui.problem(this, s(R.string.cn_server_check), problem.text)
                screen.draw()
            }
        }
    }

    companion object {
        const val REPO = "https://github.com/plentysoftware/plenty-connect"
    }
}
