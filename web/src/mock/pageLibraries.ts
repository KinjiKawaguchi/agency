// The libraries of the list that the mock node holds, as the owner's home node would after fetching them once: by the exact address a page names, never fetched from the public host. The route answers
// what the real one does (docs/protocol.md, "Request pages"): the bytes as `application/octet-stream`, never as a script of the app's own origin.

/** A script that puts one thing on the page's global object, and a style that colors one class. */
const COUNTER = "window.AcmeCounter = { total: function () { return 42 } }; document.title = 'counter loaded'"
const STYLE = '.acme-note { color: rgb(1, 2, 3); }'
/** A file that cannot be put in a page whole: it holds the end of its own element. */
const ENDS_ITS_ELEMENT = "window.AcmeBroken = '</script><img src=x>'"

export const MOCK_LIBRARIES: Readonly<Record<string, string>> = {
  'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js': COUNTER,
  'https://unpkg.com/acme-counter@1.2.3/dist/counter.min.js': COUNTER,
  'https://cdnjs.cloudflare.com/ajax/libs/acme-style/2.0.0/style.min.css': STYLE,
  'https://cdn.jsdelivr.net/npm/acme-broken@1.0.0/dist/broken.js': ENDS_ITS_ELEMENT,
}

/** The headers the real route puts on a library, so that it is never loadable as a script by a page of the app. */
export const LIBRARY_HEADERS: Readonly<Record<string, string>> = {
  'content-type': 'application/octet-stream',
  'x-content-type-options': 'nosniff',
  'content-security-policy': 'sandbox',
  'content-disposition': 'attachment',
  'cross-origin-resource-policy': 'same-origin',
  'cache-control': 'no-store',
}
