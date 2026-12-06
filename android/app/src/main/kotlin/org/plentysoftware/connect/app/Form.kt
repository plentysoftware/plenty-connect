package org.plentysoftware.connect.app

import android.app.Activity
import android.text.InputFilter
import android.text.InputType
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import org.fossify.commons.extensions.getProperTextColor
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.showPlenty

/** One box in a [Form]: its label, an example shown while it's empty, and a line of help under it. */
class Field(
    val key: String,
    val label: String,
    val example: String? = null,
    val help: String? = null,
    val initial: String = "",
    val kind: Kind = Kind.TEXT,
    /** Optional boxes can be left empty (a token that's kept when empty, a key only some need). */
    val optional: Boolean = false,
    val maxLength: Int = 0,
    /** Shorter than this (when typed) is refused before anything is sent, with [tooShort]. */
    val minLength: Int = 0,
    val tooShort: String? = null,
) {
    enum class Kind { TEXT, ADDRESS, SECRET, NEW_PASSPHRASE, LONG }
}

/**
 * A dialog with a few boxes, like one of the web page's forms: all the boxes at once (an address and its token
 * together), examples shown as placeholders (not filled in), help under each box, and what went wrong shown in the
 * dialog, by the box it's about, instead of closing it. [submit] gets the typed values and calls back with null
 * (done: the dialog closes) or the problem.
 */
object Form {
    fun show(
        activity: Activity,
        title: String,
        intro: String?,
        fields: List<Field>,
        yes: String,
        /** The server's error codes that mean a box other than the one with the same key ("name" for a note's title). */
        codes: Map<String, String> = emptyMap(),
        submit: (Map<String, String>, (Api.Problem?) -> Unit) -> Unit,
    ): AlertDialog? {
        if (activity.isFinishing || activity.isDestroyed) return null
        val dp = { v: Int -> PlentyUi.dp(activity, v) }
        val text = activity.getProperTextColor()
        val card = PlentyUi.cardColor(activity)
        val faint = Ui.secondary(activity, card)
        val danger = PlentyTheme.readableAccent(0xFFC62828.toInt(), card, true)
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24), dp(4), dp(24), dp(8))
        }
        if (!intro.isNullOrBlank()) box.addView(PlentyUi.text(activity, intro, 0.92f, faint).apply { setPadding(0, 0, 0, dp(8)) })
        val boxes = LinkedHashMap<String, EditText>()
        fields.forEachIndexed { i, f ->
            val label = PlentyUi.text(activity, f.label, 0.95f, text, bold = true).apply {
                setPadding(0, dp(if (i == 0) 4 else 14), 0, dp(2))
                labelFor = View.generateViewId().also { id -> tag = id }
            }
            val edit = EditText(activity).apply {
                id = label.tag as Int
                setText(f.initial)
                setSelection(f.initial.length)
                setTextColor(text)
                hint = f.example
                setHintTextColor(faint)
                minHeight = dp(52)
                importantForAutofill = if (f.kind == Field.Kind.NEW_PASSPHRASE) View.IMPORTANT_FOR_AUTOFILL_AUTO else View.IMPORTANT_FOR_AUTOFILL_NO
                if (f.maxLength > 0) filters = arrayOf(InputFilter.LengthFilter(f.maxLength))
                inputType = when (f.kind) {
                    Field.Kind.TEXT -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    Field.Kind.ADDRESS -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                    Field.Kind.SECRET -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                    Field.Kind.NEW_PASSPHRASE -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
                    Field.Kind.LONG -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                }
                if (f.kind == Field.Kind.LONG) {
                    minLines = 3
                    maxLines = 10
                } else {
                    isSingleLine = true
                }
                if (f.kind == Field.Kind.NEW_PASSPHRASE) setAutofillHints(View.AUTOFILL_HINT_PASSWORD)
                imeOptions = if (i == fields.lastIndex) EditorInfo.IME_ACTION_DONE else EditorInfo.IME_ACTION_NEXT
            }
            box.addView(label)
            box.addView(edit)
            if (!f.help.isNullOrBlank()) {
                val help = PlentyUi.text(activity, f.help, 0.85f, faint).apply { setPadding(0, dp(4), 0, 0) }
                box.addView(help)
                // the help is read with the box, as its hint
                edit.setAccessibilityDelegate(object : View.AccessibilityDelegate() {
                    override fun onInitializeAccessibilityNodeInfo(host: View, info: android.view.accessibility.AccessibilityNodeInfo) {
                        super.onInitializeAccessibilityNodeInfo(host, info)
                        info.hintText = listOfNotNull(f.example, f.help).joinToString(". ")
                    }
                })
            }
            boxes[f.key] = edit
        }
        val error = TextView(activity).apply {
            setTextColor(danger)
            textSize = 14f
            setPadding(0, dp(12), 0, 0)
            visibility = View.GONE
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        box.addView(error)
        val scroll = ScrollView(activity).apply { addView(box) }

        val dialog = AlertDialog.Builder(activity).setTitle(title).setView(scroll)
            .setPositiveButton(yes, null)
            .setNegativeButton(org.fossify.commons.R.string.cancel, null)
            .showPlenty(activity)

        fun say(words: String?, field: String?) {
            boxes.values.forEach { it.error = null }
            error.text = words.orEmpty()
            error.visibility = if (words.isNullOrEmpty()) View.GONE else View.VISIBLE
            val bad = field?.let { boxes[codes[it] ?: it] }
            if (bad != null && words != null) {
                bad.error = words
                bad.requestFocus()
            }
        }

        val go = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        go?.setOnClickListener {
            val values = boxes.mapValues { (_, e) -> e.text.toString().trim() }
            for (f in fields) {
                val v = values[f.key].orEmpty()
                if (!f.optional && v.isEmpty()) return@setOnClickListener say(activity.getString(R.string.cn_form_empty, f.label), f.key)
                if (f.minLength > 0 && v.isNotEmpty() && v.length < f.minLength) return@setOnClickListener say(f.tooShort ?: activity.getString(R.string.cn_form_short, f.label, f.minLength), f.key)
            }
            go.isEnabled = false
            say(activity.getString(R.string.cn_form_checking), null)
            submit(values) { problem ->
                go.isEnabled = true
                if (problem == null) {
                    if (dialog.isShowing) dialog.dismiss()
                } else {
                    say(problem.text, problem.code)
                }
            }
        }
        boxes.values.lastOrNull()?.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_DONE) {
                go?.performClick()
                true
            } else {
                false
            }
        }
        boxes.values.firstOrNull()?.requestFocus()
        return dialog
    }
}
