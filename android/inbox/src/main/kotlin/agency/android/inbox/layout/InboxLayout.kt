package agency.android.inbox.layout

/** The available inbox width determines the panes, including in a split window. */
enum class InboxLayout(val listWidth: Int?) {
    PHONE(null), WIDE(340), THREE_COLUMNS(360);

    val isSplit: Boolean get() = this != PHONE
    val hasDecisionColumn: Boolean get() = this == THREE_COLUMNS

    companion object {
        const val decisionWidth = 390

        fun forWidth(widthDp: Float): InboxLayout = when {
            widthDp >= 1400 -> THREE_COLUMNS
            widthDp >= 720 -> WIDE
            else -> PHONE
        }
    }
}
