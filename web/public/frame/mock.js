// The relay of the frame that draws a request's mock (docs/protocol.md, "Mocks"). The node serves this page with its own policy (no network, no
// forms, no frames, inline styles, and data: images and sounds only) and the app puts it in an iframe whose sandbox is `allow-scripts` and nothing else, so
// that it has an opaque origin: it can reach nothing of the app, and nothing of the author's reaches this script. It does one thing, once:
// takes the mock from the app as one string, cleans it in a document of its own that never draws (DOMParser), and puts it in a nested iframe that
// has an empty sandbox (no script, no same origin, no form, no popup, no top navigation). The author's HTML is never put into this page.
// The message is a JSON text of `{ html, fallback }`, accepted only from the app's window and only once; this page says nothing back but that it is ready.
;(function () {
  'use strict'

  // What the nested document may do: draw with its own styles and data: images, play a data: sound, and nothing else. Meta can carry no frame-ancestors or sandbox: the sandbox is the iframe's.
  var POLICY = ["default-src 'none'", "style-src 'unsafe-inline'", 'img-src data:', 'media-src data:', 'font-src data:', "form-action 'none'", "base-uri 'none'"].join('; ')
  // Elements that fetch, navigate, submit or embed, and the ones that do any of it for the page: a link or a refresh would move the nested frame by itself. SVG animation (`set`, `animate`)
  // runs without a script and can give a link its address after the page is drawn, so it goes too. A template's content is in no list of the page's elements, so nothing here would clean it.
  var REMOVED = 'script,link,base,iframe,frame,frameset,object,embed,applet,form,meta[http-equiv],video,track,portal,template,animate,animateMotion,animateTransform,set,discard'
  // Attributes that name an address, and `on...` handlers; `src` stays only as a data: image, or as the sound of a player (`isSound`).
  var ADDRESSES = ['href', 'xlink:href', 'action', 'formaction', 'ping', 'srcset', 'poster', 'background', 'data', 'manifest', 'cite', 'longdesc', 'usemap', 'codebase']
  // What a page may play (docs/protocol.md, "Sound"): a `data:` source of these types, of at most this many characters with the white space around it. The same in every client.
  var SOUND = /^[\t\n\f\r ]*data:audio\/(mp4|ogg)[;,]/i
  var MOST_SOUND = 40000
  var HTML = 'http://www.w3.org/1999/xhtml'
  var isDone = false

  function each(list, step) {
    Array.prototype.slice.call(list).forEach(step)
  }

  function isSound(value) {
    return SOUND.test(value) && Array.from(value).length <= MOST_SOUND
  }

  function isPlayer(element) {
    return element !== null && element.localName === 'audio' && element.namespaceURI === HTML && element.hasAttribute('controls')
  }

  /**
   * Leaves only the players a reader starts: an `audio` with its controls shown, and the `source` elements directly in one. Each reads nothing of its sound before the press (`preload`), and its own
   * menu offers no download and no other device to play on, whatever the page asked for.
   */
  function keepPlayersOnly(doc) {
    each(doc.querySelectorAll('audio'), function (element) {
      if (!isPlayer(element)) return element.remove()
      element.setAttribute('preload', 'none')
      element.setAttribute('controlslist', 'nodownload noremoteplayback')
      element.setAttribute('disableremoteplayback', '')
    })
    each(doc.querySelectorAll('source'), function (element) {
      if (!isPlayer(element.parentElement)) element.remove()
    })
  }

  /** Whether an element keeps its `src`: a player and its sources a sound, any other element an image. */
  function keepsSource(element, value) {
    return isPlayer(element) || element.localName === 'source' ? isSound(value) : /^data:image\//i.test(value.trim())
  }

  /** The author's HTML in a document that is not drawn, with the elements and attributes above taken out, and the policy and the DNS prefetch switch put first in its head. */
  function cleaned(html) {
    var doc = new DOMParser().parseFromString(html, 'text/html')
    each(doc.querySelectorAll(REMOVED), function (element) {
      element.remove()
    })
    keepPlayersOnly(doc)
    each(doc.querySelectorAll('*'), function (element) {
      each(element.attributes, function (attribute) {
        var name = attribute.name.toLowerCase()
        var isTaken = name.indexOf('on') === 0 || name === 'autoplay' || ADDRESSES.indexOf(name) >= 0
        if (isTaken || (name === 'src' && !keepsSource(element, attribute.value))) element.removeAttribute(attribute.name)
      })
    })
    var policy = doc.createElement('meta')
    policy.setAttribute('http-equiv', 'Content-Security-Policy')
    policy.setAttribute('content', POLICY)
    var prefetch = doc.createElement('meta')
    prefetch.setAttribute('http-equiv', 'x-dns-prefetch-control')
    prefetch.setAttribute('content', 'off')
    doc.head.insertBefore(prefetch, doc.head.firstChild)
    doc.head.insertBefore(policy, doc.head.firstChild)
    return '<!doctype html>' + doc.documentElement.outerHTML
  }

  // How many times a mock is cleaned at most (the same number in every client): the first cleaning and two more.
  var PASSES = 3

  /**
   * The cleaned mock, when cleaning it again changes nothing: parsing, serializing and parsing again (as the nested frame does) can build markup the first pass did not see, at the edges of the
   * SVG, MathML and noscript namespaces, so what is drawn is only what is the same after one more pass. At most `PASSES` cleanings are made; a page that is still being changed by the last one
   * does not settle, and nothing is returned for it: its words are drawn and not the page.
   */
  function settled(html) {
    var current = cleaned(html)
    for (var pass = 1; pass < PASSES; pass += 1) {
      var next = cleaned(current)
      if (next === current) return current
      current = next
    }
    return undefined
  }

  /** The words of the mock instead of it, as plain text. */
  function fallBack(words, frame) {
    if (frame !== null) frame.remove()
    var paragraph = document.createElement('p')
    paragraph.textContent = words
    document.body.appendChild(paragraph)
  }

  function draw(text) {
    var page
    try {
      page = JSON.parse(text)
    } catch (error) {
      return
    }
    if (page === null || typeof page !== 'object' || typeof page.html !== 'string' || typeof page.fallback !== 'string') return
    var drawing
    try {
      drawing = settled(page.html)
    } catch (error) {
      return fallBack(page.fallback, null)
    }
    if (drawing === undefined) return fallBack(page.fallback, null)
    var frame = document.createElement('iframe')
    frame.setAttribute('sandbox', '')
    frame.setAttribute('referrerpolicy', 'no-referrer')
    var loads = 0
    // The first load is the document that was given. A second one means the frame moved by itself (a link, a refresh): it is taken away and the words stand in its place.
    frame.addEventListener('load', function () {
      loads += 1
      if (loads > 1) fallBack(page.fallback, frame)
    })
    frame.srcdoc = drawing
    document.body.appendChild(frame)
  }

  addEventListener('message', function (event) {
    if (isDone || event.source !== parent || typeof event.data !== 'string') return
    isDone = true
    draw(event.data)
  })
  parent.postMessage('agency-mock-ready', '*')
})()
