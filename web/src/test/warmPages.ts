// A page that loads on demand is imported the first time a test draws it, and that import (a transform and a run of the page's whole tree of files) takes a second on a quiet machine and
// several on a busy one, inside whatever wait the test is making. A test file that draws such a page imports it in a `beforeAll` instead, where the time belongs to the hook and no
// wait of a test counts it.

const TAB_VIEWS = import.meta.glob('../units/tabs/*/*Tab.tsx')

/** The unit page and what it draws on demand: the held tasks of a person, and the views of the tabs. */
export async function warmUnitPages(): Promise<void> {
  await Promise.all([import('../units/UnitsPage'), import('../units/person/HeldTasks'), ...Object.values(TAB_VIEWS).map((load) => load())])
}

/** The talk page and a conversation. */
export async function warmTalkPages(): Promise<void> {
  await Promise.all([import('../talk/TalkPage'), import('../talk/ConversationPage')])
}
