// The adapter of the page host (agency.android.inbox.item.explanation.page): it runs first in the relay's document and nowhere else, and passes the relay's own words to the host.
// The relay says its words to its parent, which in a document that is a web view's top one is itself; a word counts when it comes from this window, as a string, and is one of the four
// the host takes. The page runs in a nested frame, which sends its messages from its own window and never from this one. Each word goes to the host with the run's secret.
;(function () {
  'use strict'
  var secret = '%SECRET%'
  var words = ['agency-page-ready', 'agency-page-drawn', 'agency-page-beat', 'agency-page-moved']
  addEventListener('message', function (event) {
    if (event.source !== window || typeof event.data !== 'string' || words.indexOf(event.data) < 0) return
    window.agencyPageHost.postMessage(secret + ' ' + event.data)
  })
})()
