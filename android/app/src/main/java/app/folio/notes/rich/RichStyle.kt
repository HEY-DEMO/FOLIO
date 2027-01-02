package app.folio.notes.rich

/**
 * Platform-independent inline style used by the toolbar and Live View.
 * Mirrors the inline `<span style="...">` attributes from ADR 0010.
 */
data class RichStyle(
    val fontFamily: String? = null,
    val fontSize: Float? = null,
    val bold: Boolean = false,
    val italic: Boolean = false,
    val underline: Boolean = false,
    val color: String? = null,
    val backgroundColor: String? = null,
) {
    val isEmpty: Boolean
        get() = fontFamily == null &&
            fontSize == null &&
            !bold &&
            !italic &&
            !underline &&
            color == null &&
            backgroundColor == null

    fun merge(patch: StylePatch): RichStyle = RichStyle(
        fontFamily = if (patch.clearFontFamily) null else patch.fontFamily ?: fontFamily,
        fontSize = if (patch.clearFontSize) null else patch.fontSize ?: fontSize,
        bold = patch.bold ?: bold,
        italic = patch.italic ?: italic,
        underline = patch.underline ?: underline,
        color = if (patch.clearColor) null else patch.color ?: color,
        backgroundColor = if (patch.clearBackgroundColor) null else patch.backgroundColor ?: backgroundColor,
    )
}

/**
 * Partial style change. `null` leaves the field unchanged; `clear*` removes it.
 */
data class StylePatch(
    val fontFamily: String? = null,
    val clearFontFamily: Boolean = false,
    val fontSize: Float? = null,
    val clearFontSize: Boolean = false,
    val bold: Boolean? = null,
    val italic: Boolean? = null,
    val underline: Boolean? = null,
    val color: String? = null,
    val clearColor: Boolean = false,
    val backgroundColor: String? = null,
    val clearBackgroundColor: Boolean = false,
) {
    companion object {
        fun toggleBold(current: RichStyle): StylePatch = StylePatch(bold = !current.bold)
        fun toggleItalic(current: RichStyle): StylePatch = StylePatch(italic = !current.italic)
        fun toggleUnderline(current: RichStyle): StylePatch = StylePatch(underline = !current.underline)
        fun setFontFamily(family: String): StylePatch = StylePatch(fontFamily = family)
        fun setFontSize(size: Float): StylePatch = StylePatch(fontSize = size)
        fun setColor(hex: String?): StylePatch =
            if (hex == null) StylePatch(clearColor = true) else StylePatch(color = hex)

        fun setBackgroundColor(hex: String?): StylePatch =
            if (hex == null) StylePatch(clearBackgroundColor = true) else StylePatch(backgroundColor = hex)
    }
}

/**
 * Active Typing Style for typed text when the cursor has no selection (ADR 0010).
 */
class ActiveTypingStyle(
    initial: RichStyle = RichStyle(),
    hasExplicitOverride: Boolean = false,
    isArmed: Boolean = false,
) {
    var style: RichStyle = initial
        private set
    var isArmed: Boolean = isArmed
        private set

    var hasExplicitOverride: Boolean = hasExplicitOverride
        private set

    fun copy(): ActiveTypingStyle = ActiveTypingStyle(style, hasExplicitOverride, isArmed)

    fun restoreFrom(other: ActiveTypingStyle) {
        style = other.style
        hasExplicitOverride = other.hasExplicitOverride
        isArmed = other.isArmed
    }

    fun promoteOverrideIfStyled() {
        if (!style.isEmpty) {
            hasExplicitOverride = true
        }
    }

    fun syncFrom(next: RichStyle) {
        style = next
        hasExplicitOverride = false
        isArmed = false
    }

    fun syncOnCursorMove(spanStyleAtCursor: RichStyle) {
        if (isArmed) return
        if (!spanStyleAtCursor.isEmpty) {
            style = spanStyleAtCursor
            hasExplicitOverride = false
        } else if (!hasExplicitOverride) {
            style = RichStyle()
        }
    }

    fun applyPatch(patch: StylePatch) {
        style = style.merge(patch)
        hasExplicitOverride = true
        isArmed = true
    }

    fun clear(arm: Boolean = false) {
        style = RichStyle()
        hasExplicitOverride = true
        isArmed = arm
    }

    fun disarm() {
        isArmed = false
    }

    fun shouldInsertStyled(spanStyleAtCursor: RichStyle): Boolean =
        !style.isEmpty || !spanStyleAtCursor.isEmpty
}
