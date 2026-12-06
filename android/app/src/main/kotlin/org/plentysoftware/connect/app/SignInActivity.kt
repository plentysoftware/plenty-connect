package org.plentysoftware.connect.app

import android.net.Uri
import android.os.Bundle
import org.plentysoftware.ui.PlentyDialogs

/**
 * Signing in to the server's web page with this phone, like WhatsApp Web. Opened by a plentyconnect://signin
 * link: from the scanner in this app, or the phone's camera. Asks first, saying exactly what it means, then tells
 * the server yes. The server only takes that from an admin's phone, and only the page that showed the code gets in.
 */
class SignInActivity : ConnectBaseActivity() {
    override val asksTwoStep = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.decorView.setBackgroundColor(0)
        val link = intent.data ?: return finish()
        if (savedInstanceState == null) ask(link)
    }

    private fun ask(link: Uri) {
        val client = Api.client(this)
        val code = link.getQueryParameter("q")
        val server = link.getQueryParameter("s")
        when {
            !client.isJoined -> return problem(getString(R.string.cn_signin_not_joined))
            code.isNullOrEmpty() || !Regex("^[A-Za-z0-9_-]{12}\\.[A-Za-z0-9_-]{24}$").matches(code) -> return problem(getString(R.string.cn_signin_not_code))
            server != null && client.serverId != null && server != client.serverId -> return problem(getString(R.string.cn_signin_other_server, client.serverName ?: ""))
        }
        // what's asking (0.9.3 servers): the browser, and whether it's at home, before saying yes
        Api.call(this, "POST", "/api/v1/qr/peek", Api.obj("code" to code)) { out, p ->
            // 0.9.2 and older servers don't have peek ("Nothing here"): ask without saying where it's from
            if (out == null && p != null && p.status != 404 && !p.text.contains("Nothing here", ignoreCase = true)) return@call problem(p.text)
            confirm(client.personName ?: "", code!!, out)
        }
    }

    private fun confirm(name: String, code: String, asking: kotlinx.serialization.json.JsonObject?) {
        val who = asking.str("browser")
        val where = when {
            asking == null -> null
            asking.bool("home") -> getString(R.string.cn_signin_from_home, who ?: "")
            else -> getString(R.string.cn_signin_from_away, who ?: "", asking.str("address") ?: "?")
        }
        PlentyDialogs.show(
            this,
            title = getString(R.string.cn_signin_title),
            message = listOfNotNull(where, getString(R.string.cn_signin_body, name)).joinToString("\n\n"),
            yes = getString(R.string.cn_signin_yes),
            onYes = {
                Api.call(this, "POST", "/api/v1/qr/approve", Api.obj("code" to code)) { out, p ->
                    if (out != null) done(getString(R.string.cn_signin_done)) else problem(p?.text ?: getString(R.string.cn_err_unknown))
                }
            },
            no = getString(R.string.cn_signin_no),
            onNo = { finish() },
        )?.setOnCancelListener { finish() }
    }

    /** It worked: a short message, and this see-through screen closes. */
    private fun done(text: String) {
        Ui.done(this, text)
        finish()
    }

    /** It didn't: the reason in a Plenty dialog, and the screen closes once it's read. */
    private fun problem(text: String) {
        Ui.problem(this, getString(R.string.cn_signin_title), text) { finish() }
    }
}
