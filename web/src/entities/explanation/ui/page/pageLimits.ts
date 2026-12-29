// What a request's page is held to on the web (docs/protocol.md, "Request pages"). The node checks the first two when it reads a view; the rest is the frame's own, the same on every client.

/** The most characters of a page, counting everything in it (markup, inline scripts and styles, `data:` fonts and images); a longer one keeps only its fallback. */
export const PAGE_HTML_LIMIT = 200_000
/** The most characters of the words that stand in for the page. */
export const PAGE_FALLBACK_LIMIT = 2_000

/** How many libraries of the list a page may name, how large each file may be, and how large all of them may be together. */
export const MAX_LIBRARIES = 8
export const MAX_LIBRARY_BYTES = 4 * 1024 * 1024
export const MAX_LIBRARIES_BYTES = 8 * 1024 * 1024

/** How long the relay is waited for before the words stand in place of the page (a node that does not serve it, a frame that is refused). */
export const READY_WAIT_MS = 5_000
/** How long a page has to be drawn, from the moment it is sent, before the words stand in place of it. */
export const DRAW_WAIT_MS = 10_000
/** How long a drawn page may go without answering before it is ended and the words stand in place of it. */
export const SILENCE_MS = 5_000
/** How often the app looks for that silence. */
export const WATCH_EVERY_MS = 1_000
/** The page is loaded again by the owner at most this often. */
export const RELOAD_EVERY_MS = 60_000

/** How long this thread may stand still while the relay keeps its own busy before the two are taken for one thread, and how long the relay is waited for to finish. */
export const THREAD_STALL_MS = 100
export const PROBE_WAIT_MS = 2_000
