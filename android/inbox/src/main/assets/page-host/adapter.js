// The adapter of the page host (agency.android.inbox.item.explanation.page): it runs first in the relay's document and nowhere else, and passes the relay's own words to the host.
// The relay says its words to its parent, which in a document that is a web view's top one is itself; a word counts when it comes from this window, as a string, and is one of the four
// the host takes, or one of the two words about the page (its places, as JSON, and the option it recommends) followed by what it is about, within the longest text the host reads.
// The page runs in a nested frame, which sends its messages from its own window and never from this one. Each word goes to the host with the run's secret.
;(function () {
  'use strict'
  var secret = '%SECRET%'
  var words = ['agency-page-ready', 'agency-page-drawn', 'agency-page-beat', 'agency-page-moved']
  var about = ['agency-page-places ', 'agency-page-recommends ']
  var most = 80000
  function isAbout(data) {
    return data.length <= most && about.some(function (word) { return data.indexOf(word) === 0 })
  }
  addEventListener('message', function (event) {
    if (event.source !== window || typeof event.data !== 'string') return
    if (words.indexOf(event.data) < 0 && !isAbout(event.data)) return
    window.agencyPageHost.postMessage(secret + ' ' + event.data)
  })
})()
