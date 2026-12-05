package agency.android.app.reading

/**
 * A store that holds a read in a state of its own and is not yet moved to `Reading`: until a day, with the issue that
 * moves it. The pull request that moves a store deletes its line here; an exception past its day fails the guard.
 */
internal data class ReadingException(val file: String, val until: String, val issue: Int)

/** The latest day an exception may end on: a new store cannot buy time with a far day. */
internal const val LATEST_EXCEPTION_DAY = "2027-01-31"

/** By path from `android/`. One list in the tests, so that no screen's file changes until its own move. */
internal val READING_EXCEPTIONS = listOf(
    ReadingException("inbox/src/main/kotlin/agency/android/inbox/InboxRead.kt", "2026-12-31", 2098),
    ReadingException("app/src/main/kotlin/agency/android/app/desk/HostState.kt", "2026-12-31", 2099),
    ReadingException("app/src/main/kotlin/agency/android/app/desk/DisconnectGuard.kt", "2026-12-31", 2100),
    ReadingException("app/src/main/kotlin/agency/android/app/desk/HostTalk.kt", "2026-12-31", 2101),
    ReadingException("inbox/src/main/kotlin/agency/android/talk/TalkListSession.kt", "2026-12-31", 2102),
    ReadingException(
        "inbox/src/main/kotlin/agency/android/talk/conversation/ConversationSession.kt", "2026-12-31", 2103,
    ),
)
