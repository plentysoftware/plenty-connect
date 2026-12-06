package org.plentysoftware.connect.app

import android.app.Activity
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.widget.TextView
import android.widget.Toast
import org.fossify.commons.extensions.getProperPrimaryColor
import org.fossify.commons.extensions.getProperTextColor
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi

/**
 * The few pieces of the Plenty look this app's own screens need, made the way the shared code makes them (the
 * dialog buttons in PlentyDialogs, the welcome's buttons): filled accent buttons and outlined second buttons with a
 * ripple, text that reads clearly on its card (worked out, not faded), and how results are told.
 */
object Ui {
    /** Bigger buttons (Make it yours) make every button taller. Never under 48 dp. */
    fun buttonHeight(context: Context) = PlentyUi.dp(context, if (PlentyTheme.bigTouch(context)) 60 else 52)

    /**
     * A button in the Plenty look: [main] is filled with the accent (white or black words, whichever reads), the
     * other is outlined in the accent. Both have a ripple and a pressed state; the screen reader reads the words.
     */
    fun button(context: Context, label: String, main: Boolean, onClick: () -> Unit): TextView {
        val card = PlentyUi.cardColor(context)
        val fill = PlentyTheme.buttonColor(context)
        val accent = PlentyTheme.readableAccent(context.getProperPrimaryColor(), card, PlentyTheme.highContrast(context))
        val words = if (main) PlentyTheme.onColor(fill) else accent
        val ripple = ColorStateList.valueOf((words and 0x00FFFFFF) or 0x33000000)
        val shape = if (main) PlentyUi.rounded(context, fill, 24) else PlentyUi.rounded(context, 0, 24, stroke = accent)
        return TextView(context).apply {
            text = label
            gravity = Gravity.CENTER
            setTypeface(typeface, Typeface.BOLD)
            textSize = 16f
            minHeight = buttonHeight(context)
            setPadding(PlentyUi.dp(context, 18), PlentyUi.dp(context, 10), PlentyUi.dp(context, 18), PlentyUi.dp(context, 10))
            setTextColor(words)
            background = RippleDrawable(ripple, shape, PlentyUi.rounded(context, android.graphics.Color.WHITE, 24))
            isClickable = true
            isFocusable = true
            // read as a button, by its words (no second copy of them)
            accessibilityDelegate = object : android.view.View.AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(host: android.view.View, info: android.view.accessibility.AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(host, info)
                    info.className = android.widget.Button::class.java.name
                }
            }
            setOnClickListener { onClick() }
        }
    }

    /**
     * The colour for second lines (statuses, hints) on [behind]: the text colour mixed toward the card only as far as
     * it still reads at 4.5:1 (WCAG AA), instead of a see-through text colour that can fade too far.
     */
    fun secondary(context: Context, behind: Int = PlentyUi.cardColor(context)): Int {
        val text = context.getProperTextColor()
        if (PlentyTheme.highContrast(context)) return text
        var amount = 0.4f
        var colour = PlentyTheme.mix(text, behind, amount)
        while (PlentyTheme.contrastRatio(colour, behind) < 4.5 && amount > 0f) {
            amount -= 0.05f
            colour = PlentyTheme.mix(text, behind, amount.coerceAtLeast(0f))
        }
        return colour
    }

    /** A short "it's done" (like every Plenty app's: Android's own small message at the bottom). */
    fun done(activity: Activity, text: String) {
        if (activity.isFinishing || activity.isDestroyed) return
        Toast.makeText(activity, text, Toast.LENGTH_SHORT).show()
    }

    /** Something went wrong: a Plenty dialog with the reason in plain words, so it can be read at leisure. */
    fun problem(activity: Activity, title: String, text: String, then: () -> Unit = {}) {
        PlentyDialogs.show(activity, title, text, activity.getString(org.fossify.commons.R.string.ok), then)
            ?.setOnCancelListener { then() }
            ?: then()
    }
}
