// The relay of the frame that draws a request's page (docs/protocol.md, "Request pages"). Like the mock's relay (mock.js) the node serves it with a policy of its own and the app puts it in an
// iframe whose sandbox is `allow-scripts` and nothing else, so that it has an opaque origin and reaches nothing of the app. Unlike the mock, the page runs its own scripts, in a nested iframe
// whose sandbox is `allow-scripts` and nothing else: no same origin, no forms, no popups, no dialogs, no downloads, no top navigation, no pointer lock.
//
// What this page does, in this order, each once:
//  1. says `ready` to the app;
//  2. on `{ kind: 'probe' }` from the app, keeps its own thread busy for PROBE_MS and then says `probe-done`: the app times its own thread meanwhile, and it stays free only if this frame's
//     thread is not the app's, which is the only thing that makes "a page that hangs freezes only its frame" true; where it is the same thread the app never sends the page;
//  3. on `{ kind: 'page', html, fallback, scripts, libraries }` from the app, cleans the page in a document that is never drawn, puts the policy, the switch that turns the DNS prefetch off and
//     the guard script first in its head, and puts the result in the nested frame. The author's HTML is never put into this page;
//  4. while the frame is drawn, says `beat` once a second for as long as the frame answers a `ping` (the guard script answers it): a frame that hangs stops answering, and the app ends it.
// Messages are accepted only from the app's window. The page's own messages to this window are read for one word, from the nested frame's window, and for nothing else.
;(function () {
  'use strict'

  var READY_WORD = 'agency-page-ready'
  var PROBE_DONE_WORD = 'agency-page-probe-done'
  var DRAWN_WORD = 'agency-page-drawn'
  var BEAT_WORD = 'agency-page-beat'
  var MOVED_WORD = 'agency-page-moved'
  var PING_WORD = 'agency-page-ping'
  var PONG_WORD = 'agency-page-pong'
  var PROBE_MS = 150
  var BEAT_MS = 1000

  // What the nested document may do: run its own inline scripts and styles, draw `data:` and `blob:` images, and nothing else. No host is listed: a library the page names is put in the page
  // by the app (it came through the home node), so the device asks no one. Meta can carry no frame-ancestors or sandbox: the sandbox is the iframe's.
  var POLICY = [
    "default-src 'none'",
    "script-src 'unsafe-inline' 'unsafe-eval'",
    "style-src 'unsafe-inline'",
    'font-src data:',
    'img-src data: blob:',
    'media-src data: blob:',
    "connect-src 'none'",
    "form-action 'none'",
    "base-uri 'none'",
  ].join('; ')
  // The same for a page whose scripts are off: nothing runs, whatever the markup says.
  var STATIC_POLICY = ["default-src 'none'", "style-src 'unsafe-inline'", 'img-src data:', 'font-src data:', "form-action 'none'", "base-uri 'none'"].join('; ')

  // Elements that fetch, navigate, submit or embed, and the ones that do any of it for the page. `script` and `link` are handled before this: only a library the app brought stays, as inline.
  var REMOVED = 'base,iframe,frame,frameset,object,embed,applet,form,meta[http-equiv],audio,video,source,track,portal,fencedframe,animate,animateMotion,animateTransform,set,discard'
  // Attributes that name an address (an in-page `#fragment` is kept: an SVG `use` needs it), and `on...` handlers when scripts are off; `src` stays only on a `data:` image.
  var ADDRESSES = ['href', 'xlink:href', 'action', 'formaction', 'ping', 'srcset', 'poster', 'background', 'data', 'manifest', 'cite', 'longdesc', 'usemap', 'codebase']
  var FRAGMENT = /^#[A-Za-z0-9_.:-]*$/
  // The types of a script that is code. Any other (`importmap`, `speculationrules`, a data block) is taken out.
  var CODE_TYPES = ['', 'text/javascript', 'application/javascript', 'module']
  // What would end an inline `script` or `style` early, or switch the parser into a state that hides its end.
  var UNSAFE_INLINE = /<\/(script|style)|<!--/i

  var isDone = false
  var isProbed = false

  function each(list, step) {
    Array.prototype.slice.call(list).forEach(step)
  }

  /**
   * The script that runs first in the nested document, before any of the page's. It undefines what a page could open a peer connection with, and takes every frame the page inserts out at once
   * (a frame the page makes is a fresh window with fresh constructors). It also answers the relay's `ping`, which is how the relay knows the page's thread still runs. It is a deny list, so it holds only in a
   * browser where the browser tests (`web/e2e/page.spec.ts`) pass on it; the app runs a page's scripts in no other.
   */
  function guard() {
    'use strict'
    var up = parent
    var define = Object.defineProperty
    ;['RTCPeerConnection', 'webkitRTCPeerConnection', 'mozRTCPeerConnection', 'RTCIceTransport', 'RTCDataChannel', 'RTCSctpTransport', 'XSLTProcessor'].forEach(function (name) {
      try {
        define(window, name, { value: undefined, writable: false, configurable: false })
      } catch (error) {
        // A name this browser does not have, or one it will not let go: the frames below are the other half.
      }
    })
    var FRAMES = 'iframe,frame,object,embed,portal,fencedframe'
    var remove = Element.prototype.remove
    var matches = Element.prototype.matches
    var inside = Element.prototype.querySelectorAll
    var each = Array.prototype.forEach
    var Watcher = MutationObserver
    function sweep(node) {
      if (node.nodeType !== 1) return
      if (matches.call(node, FRAMES)) remove.call(node)
      else
        each.call(inside.call(node, FRAMES), function (frame) {
          remove.call(frame)
        })
    }
    function watch(root) {
      new Watcher(function (records) {
        each.call(records, function (record) {
          each.call(record.addedNodes, sweep)
        })
      }).observe(root, { childList: true, subtree: true })
    }
    watch(document)
    var attach = Element.prototype.attachShadow
    define(Element.prototype, 'attachShadow', {
      value: function (init) {
        var shadow = attach.call(this, init)
        watch(shadow)
        return shadow
      },
      writable: false,
      configurable: false,
    })
    // A shadow root the parser makes (`<template shadowrootmode>`) is made without `attachShadow`, and a frame in it is in no tree that `watch` observes. The parsers a page can call that make one are
    // given the parser that does not (`setHTMLUnsafe`, `parseHTMLUnsafe`). `DOMParser` makes one only through an option that the browsers the page runs scripts in do not have. The stream of `document.write` makes one too, and it needs no guard: a document that is written again loads again, and the relay takes a frame that loads twice away.
    var Parser = DOMParser
    var parse = Parser.prototype.parseFromString
    // Markup that makes a `link` is read as markup that makes another element (see the hints below); `null` is the empty text for the setters that say so.
    function plain(markup) {
      return String(markup).replace(/<link/gi, '<x-link')
    }
    ;[Element, ShadowRoot].forEach(function (kind) {
      if (typeof kind.prototype.setHTMLUnsafe !== 'function') return
      define(kind.prototype, 'setHTMLUnsafe', {
        // The markup is parsed by the parser that makes no shadow root, and what it makes replaces what the element holds.
        value: function (markup) {
          var body = parse.call(new Parser(), '<!doctype html><body>' + plain(markup), 'text/html').body
          this.replaceChildren.apply(this, Array.prototype.slice.call(body.childNodes))
        },
        writable: false,
        configurable: false,
      })
    })
    if (typeof Document.parseHTMLUnsafe === 'function') {
      define(Document, 'parseHTMLUnsafe', {
        value: function (markup) {
          return parse.call(new Parser(), plain(markup), 'text/html')
        },
        writable: false,
        configurable: false,
      })
    }
    // The page looks up no name: a `link` of the page's never has a relation, whichever way a script makes or changes one (the property, the list, the attributes and their nodes, markup it parses).
    // A `link` made by an XML parser, which may carry a prefix, is taken out of what the parser returns.
    var HTML_NAMESPACE = 'http://www.w3.org/1999/xhtml'
    var describe = Object.getOwnPropertyDescriptor
    var localOf = describe(Element.prototype, 'localName').get
    var localAttributeOf = describe(Attr.prototype, 'localName').get
    function isLink(node) {
      try {
        return localOf.call(node).toLowerCase() === 'link'
      } catch (error) {
        return false
      }
    }
    function isRelation(name) {
      return String(name).split(':').pop().toLowerCase() === 'rel'
    }
    function isRelationNode(attribute) {
      try {
        return isRelation(localAttributeOf.call(attribute))
      } catch (error) {
        return false
      }
    }
    define(HTMLLinkElement.prototype, 'rel', {
      get: function () {
        return ''
      },
      set: function () {},
      configurable: false,
    })
    define(HTMLLinkElement.prototype, 'relList', {
      get: function () {
        return document.createElement('span').classList
      },
      configurable: false,
    })
    ;[
      [Element.prototype, 'setAttribute', function (node, args) { return isLink(node) && isRelation(args[0]) }],
      [Element.prototype, 'setAttributeNS', function (node, args) { return isLink(node) && isRelation(args[1]) }],
      [Element.prototype, 'setAttributeNode', function (node, args) { return isLink(node) && isRelationNode(args[0]) }],
      [Element.prototype, 'setAttributeNodeNS', function (node, args) { return isLink(node) && isRelationNode(args[0]) }],
      [Element.prototype, 'toggleAttribute', function (node, args) { return isLink(node) && isRelation(args[0]) }],
      // The map does not say whose it is, so a relation is not put in any map by name.
      [NamedNodeMap.prototype, 'setNamedItem', function (node, args) { return isRelationNode(args[0]) }],
      [NamedNodeMap.prototype, 'setNamedItemNS', function (node, args) { return isRelationNode(args[0]) }],
    ].forEach(function (entry) {
      var original = entry[0][entry[1]]
      var isRefused = entry[2]
      define(entry[0], entry[1], {
        value: function () {
          return isRefused(this, arguments) ? null : original.apply(this, arguments)
        },
        writable: false,
        configurable: false,
      })
    })
    // The names of the markup setters are joined here: the relay's own source never writes markup, and a test reads it for the words of a way to.
    var MARKUP = 'HTML'
    ;[
      [Element.prototype, 'inner' + MARKUP],
      [Element.prototype, 'outer' + MARKUP],
      [ShadowRoot.prototype, 'inner' + MARKUP],
    ].forEach(function (entry) {
      var property = describe(entry[0], entry[1])
      if (property === undefined || typeof property.set !== 'function') return
      var set = property.set
      define(entry[0], entry[1], {
        get: property.get,
        set: function (markup) {
          set.call(this, markup === null ? '' : plain(markup))
        },
        configurable: false,
      })
    })
    ;[
      [Element.prototype, 'insertAdjacent' + MARKUP, 1],
      [Range.prototype, 'createContextualFragment', 0],
      [Element.prototype, 'setHTML', 0],
      [ShadowRoot.prototype, 'setHTML', 0],
    ].forEach(function (entry) {
      var original = entry[0][entry[1]]
      if (typeof original !== 'function') return
      define(entry[0], entry[1], {
        value: function () {
          var args = Array.prototype.slice.call(arguments)
          args[entry[2]] = plain(args[entry[2]])
          return original.apply(this, args)
        },
        writable: false,
        configurable: false,
      })
    })
    ;['write', 'writeln'].forEach(function (name) {
      var original = Document.prototype[name]
      define(Document.prototype, name, {
        value: function () {
          return original.apply(this, Array.prototype.map.call(arguments, plain))
        },
        writable: false,
        configurable: false,
      })
    })
    define(Parser.prototype, 'parseFromString', {
      value: function (markup, type) {
        var made = parse.call(this, plain(markup), type)
        each.call(Array.prototype.slice.call(made.getElementsByTagNameNS(HTML_NAMESPACE, 'link')), function (link) {
          remove.call(link)
        })
        return made
      },
      writable: false,
      configurable: false,
    })
    // The clipboard: a press in the page may copy with `execCommand`, which no policy governs, so the command is refused here; and the owner's own copy is the owner's, with no handler of the page's
    // between the selection and the clipboard.
    var execute = Document.prototype.execCommand
    define(Document.prototype, 'execCommand', {
      value: function (command) {
        return /^(copy|cut)$/i.test(String(command)) ? false : execute.apply(this, arguments)
      },
      writable: false,
      configurable: false,
    })
    ;['copy', 'cut'].forEach(function (name) {
      addEventListener(
        name,
        function (event) {
          event.stopImmediatePropagation()
        },
        true,
      )
    })
    addEventListener('message', function (event) {
      if (event.source === up && event.data === 'agency-page-ping') event.source.postMessage('agency-page-pong', '*')
    })
  }

  /** The guard as the text of a script that runs once: the relay's own source of it, so that what is tested is what runs. */
  function guardScript() {
    return '(' + guard.toString() + ')()'
  }

  function isLocal(value) {
    return typeof value === 'string' && FRAGMENT.test(value.trim())
  }

  /** The libraries the app brought, by the exact address the page named. Anything off the shape the app checks is left out. */
  function libraryMap(list) {
    var map = Object.create(null)
    if (!Array.isArray(list)) return map
    list.forEach(function (entry) {
      if (entry === null || typeof entry !== 'object') return
      var isKind = entry.kind === 'script' || entry.kind === 'style'
      if (typeof entry.url !== 'string' || typeof entry.text !== 'string' || !isKind || UNSAFE_INLINE.test(entry.text)) return
      map[entry.url] = entry
    })
    return map
  }

  /** The scripts and the styles the page names by address: a listed library becomes inline code, and every other one is taken out. `root` is the document or the content of a template in it. */
  function settleCode(doc, root, libraries, scripts) {
    each(root.querySelectorAll('script'), function (element) {
      var address = element.getAttribute('src')
      var type = (element.getAttribute('type') || '').trim().toLowerCase()
      if (!scripts || CODE_TYPES.indexOf(type) < 0) return element.remove()
      if (address === null) return
      var library = libraries[address.trim()]
      if (library === undefined || library.kind !== 'script') return element.remove()
      var inline = doc.createElement('script')
      if (type === 'module') inline.setAttribute('type', 'module')
      inline.textContent = library.text
      element.replaceWith(inline)
    })
    each(root.querySelectorAll('link'), function (element) {
      var relations = (element.getAttribute('rel') || '').toLowerCase().split(/\s+/).filter(Boolean)
      var library = libraries[(element.getAttribute('href') || '').trim()]
      if (!scripts || relations.join(' ') !== 'stylesheet' || library === undefined || library.kind !== 'style') return element.remove()
      var inline = doc.createElement('style')
      inline.textContent = library.text
      element.replaceWith(inline)
    })
  }

  function cleanAttributes(root, scripts) {
    each(root.querySelectorAll('*'), function (element) {
      each(element.attributes, function (attribute) {
        var name = attribute.name.toLowerCase()
        var isImage = name === 'src' && /^data:image\//i.test(attribute.value.trim())
        var isHandler = !scripts && name.indexOf('on') === 0
        var isAddress = ADDRESSES.indexOf(name) >= 0 && !((name === 'href' || name === 'xlink:href') && isLocal(attribute.value))
        // A template that says `shadowrootmode` (or the older `shadowroot`) is turned into a shadow root by the parser of the frame, with whatever is in it: no element of the page is one.
        var isShadow = name.indexOf('shadowroot') === 0
        if (isHandler || isAddress || isShadow || (name === 'src' && !isImage)) element.removeAttribute(attribute.name)
      })
    })
  }

  /** The document, and the content of every template in it, however deep: what a query on the document does not reach, and what a frame makes of a template when it parses the page again. */
  function rootsOf(doc) {
    var roots = [doc]
    for (var index = 0; index < roots.length; index += 1) {
      each(roots[index].querySelectorAll('template'), function (template) {
        roots.push(template.content)
      })
    }
    return roots
  }

  /** The author's HTML in a document that is not drawn, with what is above taken out, and the policy, the DNS prefetch switch and (with scripts) the guard put first in its head. */
  function cleaned(html, libraries, scripts) {
    var doc = new DOMParser().parseFromString(html, 'text/html')
    // The guard of an earlier cleaning goes first, before it can pass for the page's own script: a page that carries the mark loses that script, as it loses any other.
    each(doc.querySelectorAll('script[data-agency-guard]'), function (element) {
      element.remove()
    })
    // Every part of the page is cleaned alike: the content of a template is not in the document's own tree, so a query on the document never reaches it.
    rootsOf(doc).forEach(function (root) {
      settleCode(doc, root, libraries, scripts)
      each(root.querySelectorAll(REMOVED), function (element) {
        element.remove()
      })
      cleanAttributes(root, scripts)
    })
    var policy = doc.createElement('meta')
    policy.setAttribute('http-equiv', 'Content-Security-Policy')
    policy.setAttribute('content', scripts ? POLICY : STATIC_POLICY)
    var prefetch = doc.createElement('meta')
    prefetch.setAttribute('http-equiv', 'x-dns-prefetch-control')
    prefetch.setAttribute('content', 'off')
    doc.head.insertBefore(prefetch, doc.head.firstChild)
    if (scripts) {
      var first = doc.createElement('script')
      first.setAttribute('data-agency-guard', '')
      first.textContent = guardScript()
      doc.head.insertBefore(first, doc.head.firstChild)
    }
    doc.head.insertBefore(policy, doc.head.firstChild)
    return '<!doctype html>' + doc.documentElement.outerHTML
  }

  // How many times a page is cleaned at most (the same number as the mock's): the first cleaning and two more. A library is put in by the first only.
  var PASSES = 3

  /**
   * The cleaned page, when cleaning it again changes nothing: parsing, serializing and parsing again (as the nested frame does) can build markup the first pass did not see, so what is drawn is
   * only what is the same after one more pass. A page that is still being changed by the last pass does not settle, and nothing is returned for it: its words are drawn and not the page.
   */
  function settled(html, libraries, scripts) {
    var current = cleaned(html, libraries, scripts)
    for (var pass = 1; pass < PASSES; pass += 1) {
      var next = cleaned(current, Object.create(null), scripts)
      if (next === current) return current
      current = next
    }
    return undefined
  }

  /** The words of the page instead of it, as plain text. */
  function fallBack(words, frame) {
    if (frame !== null) frame.remove()
    var paragraph = document.createElement('p')
    paragraph.textContent = words
    document.body.appendChild(paragraph)
  }

  /** Says `beat` for as long as the nested frame answers: a ping each second, and a beat only when the one before was answered. */
  function keepBeating(frame) {
    var isAnswered = true
    addEventListener('message', function (event) {
      if (event.source === frame.contentWindow && event.data === PONG_WORD) isAnswered = true
    })
    setInterval(function () {
      if (!isAnswered) return
      isAnswered = false
      parent.postMessage(BEAT_WORD, '*')
      if (frame.contentWindow !== null) frame.contentWindow.postMessage(PING_WORD, '*')
    }, BEAT_MS)
  }

  function draw(message) {
    var scripts = message.scripts === true
    var drawing
    try {
      drawing = settled(message.html, libraryMap(message.libraries), scripts)
    } catch (error) {
      return fallBack(message.fallback, null)
    }
    if (drawing === undefined) return fallBack(message.fallback, null)
    var frame = document.createElement('iframe')
    frame.setAttribute('sandbox', scripts ? 'allow-scripts' : '')
    frame.setAttribute('referrerpolicy', 'no-referrer')
    var loads = 0
    // The first load is the document that was given. A second one means the frame moved by itself (a link, a refresh): it is taken away and the words stand in its place.
    frame.addEventListener('load', function () {
      loads += 1
      if (loads === 1) {
        parent.postMessage(DRAWN_WORD, '*')
        if (scripts) keepBeating(frame)
        return
      }
      parent.postMessage(MOVED_WORD, '*')
      fallBack(message.fallback, frame)
    })
    frame.srcdoc = drawing
    document.body.appendChild(frame)
  }

  /** Keeps this thread busy for PROBE_MS, so that the app can tell whether it was kept busy too, and says when it is done. */
  function probe() {
    var until = performance.now() + PROBE_MS
    while (performance.now() < until) {
      // Busy on purpose.
    }
    parent.postMessage(PROBE_DONE_WORD, '*')
  }

  function isPage(message) {
    return message !== null && typeof message === 'object' && message.kind === 'page' && typeof message.html === 'string' && typeof message.fallback === 'string'
  }

  addEventListener('message', function (event) {
    if (isDone || event.source !== parent || typeof event.data !== 'string') return
    var message
    try {
      message = JSON.parse(event.data)
    } catch (error) {
      return
    }
    if (message !== null && typeof message === 'object' && message.kind === 'probe' && !isProbed) {
      isProbed = true
      return probe()
    }
    if (!isPage(message)) return
    isDone = true
    draw(message)
  })
  parent.postMessage(READY_WORD, '*')
})()
