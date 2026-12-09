package org.plentysoftware.connect.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import kotlinx.serialization.json.JsonObject
import org.fossify.commons.extensions.getProperTextColor
import org.plentysoftware.share.SendOnce
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.showPlenty

/**
 * Add a device: the same as the web page's. Whose device it is (Someone new first, then everyone on the server),
 * the join QR code, what to do with it, the server's two addresses (Local (at home) and Public (away from home)),
 * who it joins as and for how long, Copy link and New code. Changing whose it is makes a new code straight away.
 */
class JoinQr(
    private val activity: Activity,
    private val people: List<JsonObject>,
    private var person: String?,
    /** The server has no address yet: open Server address. */
    private val openAddresses: () -> Unit,
    /** The dialog closed (someone may have joined: reload). */
    private val closed: () -> Unit,
) {
    private val dp = { v: Int -> PlentyUi.dp(activity, v) }
    private val text = activity.getProperTextColor()
    private val faint = Ui.secondary(activity)
    private val out = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
    }
    private lateinit var whoValue: TextView
    private lateinit var whoRow: View
    private var dialog: AlertDialog? = null
    /** Each code made counts: an answer for an older one (changed person, New code) is ignored. */
    private var asked = 0

    private fun s(id: Int) = activity.getString(id)
    private fun s(id: Int, vararg a: Any) = activity.getString(id, *a)

    private fun nameOf(id: String?) = if (id == null) s(R.string.cn_someone_new) else people.firstOrNull { it.str("id") == id }.str("name") ?: "?"

    fun show() {
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24), dp(4), dp(24), dp(8))
        }
        // whose device: a row like a settings row, tap to pick
        val who = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(56)
            isClickable = true
            isFocusable = true
            background = PlentyUi.rounded(activity, PlentyTheme.mix(PlentyUi.cardColor(activity), text, 0.06f), 16)
            setPadding(dp(14), dp(8), dp(10), dp(8))
            setOnClickListener { pickPerson() }
        }
        val whoWords = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        whoWords.addView(PlentyUi.text(activity, s(R.string.cn_add_phone_who), 0.85f, faint))
        whoValue = PlentyUi.text(activity, nameOf(person), 1f, text, bold = true)
        whoWords.addView(whoValue)
        who.addView(whoWords, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        who.addView(ImageView(activity).apply {
            setImageResource(R.drawable.cn_ic_chevron_down)
            imageTintList = android.content.res.ColorStateList.valueOf(text)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }, LinearLayout.LayoutParams(dp(24), dp(24)))
        whoRow = who
        box.addView(who)
        box.addView(PlentyUi.text(activity, s(R.string.cn_add_phone_who_hint), 0.85f, faint).apply { setPadding(dp(4), dp(6), 0, dp(10)) })
        box.addView(out)
        describeWho(who)

        dialog = AlertDialog.Builder(activity).setTitle(s(R.string.cn_add_phone)).setView(ScrollView(activity).apply { addView(box) })
            .setPositiveButton(R.string.cn_done) { _, _ -> }
            .setOnDismissListener { closed() }
            .showPlenty(activity)
        make()
    }

    private fun describeWho(row: View) {
        row.contentDescription = "${s(R.string.cn_add_phone_who)}, ${nameOf(person)}"
    }

    private fun pickPerson() {
        val ids = listOf<String?>(null) + people.map { it.str("id") }
        val names = ids.map { nameOf(it) }.toTypedArray()
        AlertDialog.Builder(activity).setTitle(s(R.string.cn_add_phone_who))
            .setSingleChoiceItems(names, ids.indexOf(person).coerceAtLeast(0)) { d, i ->
                d.dismiss()
                if (ids[i] != person) {
                    person = ids[i]
                    whoValue.text = nameOf(person)
                    describeWho(whoRow)
                    make()
                }
            }
            .setNegativeButton(org.fossify.commons.R.string.cancel, null)
            .showPlenty(activity)
    }

    /** Asks the server for a new code for [person] and shows it. */
    private fun make() {
        val mine = ++asked
        out.removeAllViews()
        out.addView(PlentyUi.text(activity, s(R.string.cn_qr_making), 0.95f, faint).apply { setPadding(0, dp(24), 0, dp(24)) })
        Api.call(activity, "POST", "/api/v1/web/invite", Api.obj("person" to person)) { answer, problem ->
            if (mine != asked || dialog?.isShowing != true) return@call
            out.removeAllViews()
            if (answer == null) {
                out.addView(PlentyUi.text(activity, problem?.text ?: s(R.string.cn_err_unknown), 0.95f, PlentyTheme.readableAccent(0xFFC62828.toInt(), PlentyUi.cardColor(activity), true)).apply {
                    accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
                })
                if (problem?.code == "address") out.addView(Ui.button(activity, s(R.string.cn_go_addresses), true) {
                    dialog?.dismiss()
                    openAddresses()
                }, wide())
                return@call
            }
            showCode(answer)
        }
    }

    private fun wide() = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }

    private fun showCode(r: JsonObject) {
        val link = r.str("link") ?: return
        val size = dp(240)
        val qr = SendOnce.qr(link, size)
        if (qr != null) out.addView(ImageView(activity).apply {
            setImageBitmap(qr)
            contentDescription = s(R.string.cn_qr_description)
            adjustViewBounds = true
            // a white edge round it, so it scans in dark mode too
            setBackgroundColor(android.graphics.Color.WHITE)
            setPadding(dp(8), dp(8), dp(8), dp(8))
        }, LinearLayout.LayoutParams(size, size).apply { gravity = Gravity.CENTER_HORIZONTAL })
        out.addView(PlentyUi.text(activity, s(R.string.cn_qr_body), 0.92f, text).apply { setPadding(0, dp(12), 0, dp(4)) }, full())

        // the server's addresses, each on its own line, saying plainly when one isn't set (the web page's words)
        val a = r.obj("addresses")
        out.addView(addressLine(s(R.string.cn_home), a.str("home") ?: s(R.string.cn_not_set)), full())
        out.addView(addressLine(s(R.string.cn_away), a.str("away") ?: s(R.string.cn_away_not_set)), full())

        val joinsAs = r.obj("person").str("name")
        out.addView(PlentyUi.text(activity, if (joinsAs != null) s(R.string.cn_qr_joins_as, joinsAs) else s(R.string.cn_qr_once), 0.88f, faint).apply {
            setPadding(0, dp(8), 0, 0)
        }, full())

        val buttons = LinearLayout(activity).apply { orientation = LinearLayout.HORIZONTAL }
        lateinit var copy: TextView
        copy = Ui.button(activity, s(R.string.cn_copy_link), false) {
            val copied = copyLink(activity, link)
            copy.text = s(if (copied) R.string.cn_copied else R.string.cn_copy_failed)
            copy.announceForAccessibility(copy.text)
        }
        buttons.addView(copy, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(6) })
        buttons.addView(Ui.button(activity, s(R.string.cn_new_code), false) { make() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(6) })
        out.addView(buttons, wide())

        out.addView(TextView(activity).apply {
            this.text = link
            textSize = 12f
            setTextColor(faint)
            setTextIsSelectable(true)
            setPadding(0, dp(10), 0, 0)
        }, full())
    }

    private fun full() = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)

    private fun addressLine(label: String, value: String): View = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(0, dp(6), 0, 0)
        addView(PlentyUi.text(activity, label, 0.85f, faint))
        addView(PlentyUi.text(activity, value, 0.95f, text, bold = true))
        // one thing for a screen reader: "Local (at home), 192.168.1.20:8787"
        isFocusable = true
        contentDescription = "$label, $value"
    }

    companion object {
        /** A dialog with [code] as a QR code, what to do with it, and the code as text. */
        fun showText(activity: Activity, title: String, code: String, steps: String, closed: () -> Unit) {
            val dp = { v: Int -> PlentyUi.dp(activity, v) }
            val size = dp(260)
            val box = LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(24), dp(4), dp(24), dp(8))
            }
            SendOnce.qr(code, size)?.let { qr ->
                box.addView(ImageView(activity).apply {
                    setImageBitmap(qr)
                    contentDescription = title
                    adjustViewBounds = true
                    setBackgroundColor(android.graphics.Color.WHITE)
                    setPadding(dp(8), dp(8), dp(8), dp(8))
                }, LinearLayout.LayoutParams(size, size).apply { gravity = Gravity.CENTER_HORIZONTAL })
            }
            box.addView(PlentyUi.text(activity, steps, 0.92f, activity.getProperTextColor()).apply { setPadding(0, dp(12), 0, dp(4)) })
            box.addView(TextView(activity).apply {
                text = code
                textSize = 12f
                setTextColor(Ui.secondary(activity))
                setTextIsSelectable(true)
                setPadding(0, dp(10), 0, 0)
            })
            AlertDialog.Builder(activity).setTitle(title).setView(ScrollView(activity).apply { addView(box) })
                .setPositiveButton(R.string.cn_done) { _, _ -> }
                .setOnDismissListener { closed() }
                .showPlenty(activity)
        }

        fun copyLink(context: Context, link: String): Boolean = try {
            val clip = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            clip.setPrimaryClip(ClipData.newPlainText("Plenty Connect", link))
            true
        } catch (_: Exception) {
            false
        }
    }
}
