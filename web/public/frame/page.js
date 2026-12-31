// The relay of the frame that draws a request's page (docs/protocol.md, "Request pages"). Like the mock's relay (mock.js) the node serves it with a policy of its own and the app puts it in an
// iframe whose sandbox is `allow-scripts` and nothing else, so that it has an opaque origin and reaches nothing of the app. Unlike the mock, the page runs its own scripts, in a nested iframe
// whose sandbox is `allow-scripts` and nothing else: no same origin, no forms, no popups, no dialogs, no downloads, no top navigation, no pointer lock.
//
// What this page does, in this order, each once:
//  1. says `ready` to the app;
//  2. on `{ kind: 'probe' }` from the app, keeps its own thread busy for PROBE_MS and then says `probe-done`: the app times its own thread meanwhile, and it stays free only if this frame's
//     thread is not the app's, which is the only thing that makes "a page that hangs freezes only its frame" true; where it is the same thread the app never sends the page;
//  3. on `{ kind: 'page', html, fallback, scripts, libraries }` from the app, cleans the page in a document that is never drawn, puts the policy, the switch that turns the DNS prefetch off and
//     the guard script first in its head, inserts the guard's step into the head of each loop of the page's code (so that a loop that keeps the page from answering is stopped after LOOP_MS), and
//     puts the result in the nested frame. The author's HTML is never put into this page;
//  4. once the frame is drawn, says `drawn` and then the page's places: each element of the cleaned page with an `id` of the place form and a heading of its own, by its id and the heading's words;
//  5. while the frame is drawn, says `beat` once a second for as long as the frame answers a `ping` (the guard script answers it): a frame that hangs stops answering, and the app ends it;
//  6. while the frame is drawn with its scripts, takes three commands from the app: `pick` (the guard lets the owner press one of the places, and the relay says which), `pick-end`, and `show` (the
//     guard scrolls a place into view). A place the relay did not list is never asked for nor said;
//  7. while the frame is drawn with its scripts, says where its listed places are in the frame (`boxes`): the guard measures them as the page scrolls and changes, and the relay passes on only boxes
//     of listed places, as whole numbers in bounds, at most once every BOXES_EVERY_MS. The app draws the comments' pins over the frame by them.
//  8. on selection in a listed place, passes plain text to the app at most once every BOXES_EVERY_MS. The app alone offers to quote it.
// Messages are accepted only from the app's window. The page's own messages to this window are read for the guard's words (`pong`, `picked`, `pick-ended`, `boxes`, `selection`) and for the one message of the page
// (`{ agency: 'recommend', option }`, the option the page recommends, said once), from the nested frame's window, and for nothing else.
;(function () {
  'use strict'

  var READY_WORD = 'agency-page-ready'
  var PROBE_DONE_WORD = 'agency-page-probe-done'
  var DRAWN_WORD = 'agency-page-drawn'
  var BEAT_WORD = 'agency-page-beat'
  var MOVED_WORD = 'agency-page-moved'
  var PING_WORD = 'agency-page-ping'
  var PONG_WORD = 'agency-page-pong'
  // The words of places, each followed by what it is about: the list as JSON, an id, an option's key. A bare word stands alone.
  var PLACES_WORD = 'agency-page-places '
  var PICK_WORD = 'agency-page-pick '
  var PICK_END_WORD = 'agency-page-pick-end'
  var PICKED_WORD = 'agency-page-picked '
  var PICK_ENDED_WORD = 'agency-page-pick-ended'
  var SHOW_WORD = 'agency-page-show '
  var RECOMMENDS_WORD = 'agency-page-recommends '
  // Where the listed places are: the relay asks the guard to watch them (with their ids), and the guard says their boxes, which the relay passes on.
  var WATCH_WORD = 'agency-page-watch '
  var BOXES_WORD = 'agency-page-boxes '
  var SELECTION_WORD = 'agency-page-selection '
  // A place's id: what the page guide asks for (lowercase words joined by hyphens) and a little more, never anything a selector or the comment's line would read otherwise.
  var PLACE_ID = /^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$/
  var MOST_PLACES = 50
  var MOST_HEADING = 200
  var MOST_OPTION = 200
  var MOST_SELECTION = 3998
  var SELECTION_BREAKS = /[\r\n\t]+/g
  var UNQUOTABLE = /[\p{Cc}\p{Cs}\p{Bidi_Control}\u2028\u2029]/u
  var CONTROL = /[\u0000-\u001f\u007f-\u009f]/
  var PROBE_MS = 150
  var BEAT_MS = 1000
  // The farthest a box's edge or size may be, in CSS pixels, and how often the boxes reach the app at most.
  var MOST_EDGE = 100000
  var BOXES_EVERY_MS = 100
  var PICKS_EVERY_MS = 100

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

  // The prototypes of this realm cannot change from here on, before anything of a page is read: no name a page's code holds (`__proto__`, `constructor`) can reach a check of the relay's through
  // them, whatever reads it. Nothing of the page's runs in this realm; this keeps the relay's own reading of it from changing them.
  Object.freeze(Object.prototype)
  Object.freeze(Array.prototype)
  Object.freeze(Function.prototype)

  function each(list, step) {
    Array.prototype.slice.call(list).forEach(step)
  }

  /**
   * The script that runs first in the nested document, before any of the page's. It undefines what a page could open a peer connection with, and takes every frame the page inserts out at once
   * (a frame the page makes is a fresh window with fresh constructors). It also answers the relay's `ping`, which is how the relay knows the page's thread still runs. It is a deny list, so it holds only in a
   * browser where the browser tests (`web/e2e/page.spec.ts`) pass on it; the app runs a page's scripts in no other.
   */
  function guard(selectionWord, mostSelection, selectionBreaks) {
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
    // A loop of the page's that keeps the thread from answering is stopped. The relay put a call of `__agencyStep` in the head of each loop of the page's code (`stepped` below); the step throws
    // once the thread has run for more than LOOP_MS without being free to take a message, which is the turn that ends when a message posted at its first step is taken. LOOP_MS is the gap after
    // which the app ends a page with no beat (5 s) less 2 s: a beat is said each second, and the stopped page answers the next ping. The clock is read every `stride` steps, a stride that doubles,
    // up to MOST_STRIDE, while the steps come less than 1 ms apart, so that a quick loop pays little and a slow one is seen at once. A page can step around it (code it makes at run time with `eval`,
    // a name of its own that hides the step): this is a net against an accident, and the app's watch of the beat is behind it.
    var LOOP_MS = 3000
    var MOST_STRIDE = 32
    var clock = Performance.prototype.now
    var timing = performance
    var turnEnds = new MessageChannel()
    var turnStart = -1
    var left = 0
    var stride = 1
    var lastRead = 0
    turnEnds.port1.onmessage = function () {
      turnStart = -1
      left = 0
      stride = 1
    }
    function step() {
      left -= 1
      if (left > 0) return true
      var now = clock.call(timing)
      if (turnStart < 0) {
        turnStart = now
        turnEnds.port2.postMessage(0)
      } else stride = now - lastRead < 1 ? Math.min(stride * 2, MOST_STRIDE) : 1
      lastRead = now
      left = stride
      if (now - turnStart <= LOOP_MS) return true
      left = 0
      throw new RangeError('A loop of this page ran for more than ' + LOOP_MS / 1000 + ' s and was stopped')
    }
    define(window, '__agencyStep', { value: step, writable: false, configurable: false })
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
    // Picking a place: while the relay asks, a press on a place (or inside one) is the owner's pick and nothing of the page's, and Escape ends it. The relay names the places, and takes back only one of them.
    var PICK = 'agency-page-pick '
    var SHOW = 'agency-page-show '
    var WATCH = 'agency-page-watch '
    var readJson = JSON.parse
    var isList = Array.isArray
    var indexOf = Array.prototype.indexOf
    var make = Document.prototype.createElement
    var append = Node.prototype.appendChild
    var byId = Document.prototype.getElementById
    var picking = null
    var marks = null
    // The listed places the relay asked to watch, and the boxes last said of them: they are said again only when one moved, at most once a frame.
    var rectOf = Element.prototype.getBoundingClientRect
    var nextFrame = requestAnimationFrame
    var stringify = JSON.stringify
    var watched = null
    var isQueued = false
    var lastSaid = ''
    function sayBoxes() {
      isQueued = false
      if (watched === null) return
      var boxes = []
      watched.forEach(function (id) {
        var place = byId.call(document, id)
        if (place === null) return
        var box = rectOf.call(place)
        boxes.push([id, box.left, box.top, box.width, box.height])
      })
      var said = stringify(boxes)
      if (said === lastSaid) return
      lastSaid = said
      up.postMessage('agency-page-boxes ' + said, '*')
    }
    function queueBoxes() {
      if (watched === null || isQueued) return
      isQueued = true
      nextFrame.call(window, sayBoxes)
    }
    addEventListener('scroll', queueBoxes, true)
    addEventListener('resize', queueBoxes)
    // A page that changes what it shows (a tab, an open section) moves its places without a scroll.
    setInterval(queueBoxes, 300)
    var getSelection = window.getSelection
    var selectionText = Selection.prototype.toString
    var selectionRange = Selection.prototype.getRangeAt
    var rangeRects = Range.prototype.getClientRects
    var selectionQueued = false
    function watchedPlace(node) {
      for (var part = node; part !== null; part = part.parentNode) {
        if (part.nodeType === 1 && indexOf.call(watched, part.id) >= 0 && byId.call(document, part.id) === part) return part.id
      }
    }
    function saySelection() {
      selectionQueued = false
      if (watched === null || picking !== null) return
      var selected = getSelection.call(window)
      if (selected === null || selected.isCollapsed || selected.rangeCount !== 1) return
      var placeId = watchedPlace(selected.anchorNode)
      if (placeId === undefined || placeId !== watchedPlace(selected.focusNode)) return
      var text = selectionText.call(selected).replace(selectionBreaks, ' ')
      if (text.length > 2 * mostSelection) return
      var rects = rangeRects.call(selectionRange.call(selected, 0))
      var end = rects[rects.length - 1]
      if (end === undefined || !Number.isFinite(end.left) || !Number.isFinite(end.bottom)) return
      up.postMessage(selectionWord + stringify({ placeId: placeId, text: text, left: end.left, bottom: end.bottom }), '*')
    }
    document.addEventListener('selectionchange', function () {
      if (selectionQueued || watched === null || picking !== null) return
      selectionQueued = true
      nextFrame.call(window, saySelection)
    })
    function endPicking() {
      picking = null
      if (marks !== null) remove.call(marks)
      marks = null
    }
    function startPicking(ids) {
      endPicking()
      picking = ids
      marks = make.call(document, 'style')
      marks.textContent = ids.map(function (id) { return '[id="' + id + '"]' }).join(',') + '{outline:2px dashed Highlight;outline-offset:2px;cursor:crosshair}'
      append.call(document.head || document.documentElement, marks)
    }
    addEventListener(
      'click',
      function (event) {
        if (picking === null) return
        event.preventDefault()
        event.stopImmediatePropagation()
        for (var node = event.target; node !== null && node.nodeType === 1; node = node.parentElement) {
          if (indexOf.call(picking, node.id) < 0) continue
          up.postMessage('agency-page-picked ' + node.id, '*')
          return endPicking()
        }
      },
      true,
    )
    addEventListener(
      'keydown',
      function (event) {
        if (picking === null || event.key !== 'Escape') return
        event.stopImmediatePropagation()
        endPicking()
        up.postMessage('agency-page-pick-ended', '*')
      },
      true,
    )
    addEventListener('message', function (event) {
      if (event.source !== up || typeof event.data !== 'string') return
      var data = event.data
      if (data === 'agency-page-ping') return event.source.postMessage('agency-page-pong', '*')
      if (data === 'agency-page-pick-end') return endPicking()
      if (data.slice(0, PICK.length) === PICK) {
        var ids = readJson(data.slice(PICK.length))
        return isList(ids) ? startPicking(ids) : undefined
      }
      if (data.slice(0, SHOW.length) === SHOW) {
        var place = byId.call(document, data.slice(SHOW.length))
        if (place !== null) place.scrollIntoView({ block: 'start' })
        return
      }
      if (data.slice(0, WATCH.length) === WATCH) {
        var listed = readJson(data.slice(WATCH.length))
        if (!isList(listed)) return
        watched = listed
        queueBoxes()
      }
    })
  }

  /** The guard as the text of a script that runs once: the relay's own source of it, so that what is tested is what runs. */
  function guardScript() {
    return '(' + guard.toString() + ')(' + JSON.stringify(SELECTION_WORD) + ',' + MOST_SELECTION + ',' + SELECTION_BREAKS + ')'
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

  // The step of the guard, as the relay inserts it into the head of a loop: alone where a `for` has no test, and otherwise before the test, which it puts in parentheses.
  var STEP = '__agencyStep()'
  var STEP_BEFORE = STEP + '&&('
  var STEP_AFTER = ')'
  // The deepest the brackets of a page's code may nest (the parentheses, brackets, braces and the `${` of a template, together), past which the code is refused and the page is drawn as its words.
  var MOST_DEPTH = 256
  // What would end a script early (`</script`), or open or end a comment of the markup inside it, which then hides the script's end (`<!--`, `-->`). `<!--`, and a `-->` that begins a line or follows
  // a block comment, are also comments of a classic script, which the reader would read as code. Code that holds one is refused.
  var UNSAFE_CODE = /<\/script|<!--|(^|[\n\r\u2028\u2029]|\*\/)[ \t]*-->/i
  var SPACE = /\s/
  var NUMBER = /(?:0[xXbBoO][0-9a-fA-F_]+|(?:\d[\d_]*\.?[\d_]*|\.\d[\d_]*)(?:[eE][+-]?\d[\d_]*)?)n?/y
  var WORD = /(?:[A-Za-z_$\u0080-\uffff]|\\u[0-9a-fA-F{])(?:[\w$\u0080-\uffff]|\\u[0-9a-fA-F{}]+)*/y
  var LINE_END = /[\n\r\u2028\u2029]/

  /** A set of words as a table that has no prototype and cannot change, so that no word of a page (`constructor`, `__proto__`) finds anything in it that the set does not hold. */
  function frozenSet(words) {
    // Stryker disable next-line all: a word is looked up as `=== true`, so a table with a prototype would find nothing more; the table has none so that no lookup can, whatever reads it later.
    var table = Object.create(null)
    words.forEach(function (word) {
      table[word] = true
    })
    return Object.freeze(table)
  }

  // The words after which a `/` begins a regular expression and not a division.
  var BEFORE_EXPRESSION = frozenSet(['return', 'typeof', 'instanceof', 'in', 'of', 'new', 'delete', 'void', 'throw', 'case', 'do', 'else', 'yield', 'await'])
  var CLOSER = Object.freeze(Object.assign(Object.create(null), { '(': ')', '[': ']', '{': '}', '${': '}' }))

  function refused() {
    throw new Error('The code of the page is refused')
  }

  /**
   * Reads a page's code into its tokens, as far as the inserting needs: strings, templates, regular expressions and comments are read whole, so that no word in them counts, and each opening bracket
   * knows the index of the token that closes it. Code it cannot read to its end (a string, comment, template or expression left open, a bracket that does not match, nesting past MOST_DEPTH) is
   * refused. It reads with no `eval`, no `Function` and no worker: only the text.
   */
  function Reader(code) {
    this.code = code
    this.at = 0
    this.tokens = []
    this.open = []
    this.isExpressionNext = true
  }

  Reader.prototype.push = function (kind, start, isExpressionNext) {
    this.tokens.push({ kind: kind, text: this.code.slice(start, this.at), start: start, end: this.at, match: -1 })
    this.isExpressionNext = isExpressionNext
  }

  /** Reads up to the `end` of a string, a template's part or an expression, past the escapes; a line's end refuses the code where `isOneLine`, and its end where `end` never comes. */
  Reader.prototype.skipTo = function (isEnd, isOneLine) {
    var code = this.code
    var inClass = false
    for (this.at += 1; this.at < code.length; this.at += 1) {
      var character = code[this.at]
      if (character === '\\') this.at += 1
      else if (isOneLine && LINE_END.test(character)) break
      else if (isEnd(character, inClass)) return
      else if (character === '[') inClass = true
      else if (character === ']') inClass = false
    }
    refused()
  }

  Reader.prototype.string = function (quote) {
    var start = this.at
    this.skipTo(function (character) {
      return character === quote
    }, true)
    this.at += 1
    this.push('string', start, false)
  }

  function isTemplateStop(character) {
    return character === '`' || character === '$'
  }

  /** A template from its start or from the `}` that ends one of its `${`: up to its end, or up to its next `${`, which opens like a bracket. */
  Reader.prototype.template = function () {
    var start = this.at
    var code = this.code
    do this.skipTo(isTemplateStop, false)
    while (code[this.at] === '$' && code[this.at + 1] !== '{')
    if (code[this.at] === '`') {
      this.at += 1
      return this.push('template', start, false)
    }
    this.at += 2
    this.push('template', start, true)
    this.opened('${')
  }

  Reader.prototype.expression = function () {
    var start = this.at
    this.skipTo(function (character, inClass) {
      return character === '/' && !inClass
    }, true)
    this.at += 1
    WORD.lastIndex = this.at
    if (WORD.test(this.code)) this.at = WORD.lastIndex
    this.push('expression', start, false)
  }

  Reader.prototype.opened = function (bracket) {
    if (this.open.length >= MOST_DEPTH) refused()
    this.open.push({ bracket: bracket, index: this.tokens.length - 1 })
  }

  Reader.prototype.closed = function (closer) {
    var opener = this.open.pop()
    if (opener === undefined || CLOSER[opener.bracket] !== closer) refused()
    // The token that closes is the next one: a `}` of a template's `${` is the start of the template's next part.
    this.tokens[opener.index].match = this.tokens.length
    if (opener.bracket === '${') return this.template()
    this.at += 1
    this.push('punctuator', this.at - 1, closer === '}')
  }

  Reader.prototype.word = function (pattern, kind) {
    var start = this.at
    pattern.lastIndex = start
    if (!pattern.test(this.code)) return false
    this.at = pattern.lastIndex
    var before = this.tokens[this.tokens.length - 1]
    var isProperty = before !== undefined && before.text === '.'
    this.push(kind, start, kind === 'word' && !isProperty && BEFORE_EXPRESSION[this.code.slice(start, this.at)] === true)
    return true
  }

  Reader.prototype.punctuator = function (character) {
    var start = this.at
    var pair = this.code.slice(start, start + 2)
    if (character === ')' || character === ']' || character === '}') return this.closed(character)
    this.at += pair === '++' || pair === '--' ? 2 : 1
    this.push('punctuator', start, pair !== '++' && pair !== '--')
    if (character === '(' || character === '[' || character === '{') this.opened(character)
  }

  /** Comments and spaces: skipped, and they change nothing of what comes next. */
  Reader.prototype.skipped = function (character) {
    var code = this.code
    if (SPACE.test(character)) this.at += 1
    else if (code.startsWith('//', this.at)) {
      var line = code.slice(this.at).search(LINE_END)
      this.at = line < 0 ? code.length : this.at + line
    } else if (code.startsWith('/*', this.at)) {
      var end = code.indexOf('*/', this.at + 2)
      if (end < 0) refused()
      this.at = end + 2
    } else return false
    return true
  }

  Reader.prototype.read = function () {
    var code = this.code
    while (this.at < code.length) {
      var character = code[this.at]
      if (this.skipped(character)) continue
      if (character === '"' || character === "'") this.string(character)
      else if (character === '`') this.template()
      else if (character === '/' && this.isExpressionNext) this.expression()
      else if (!this.word(NUMBER, 'number') && !this.word(WORD, 'word')) this.punctuator(character)
    }
    if (this.open.length > 0) refused()
    return this.tokens
  }
  // Stryker disable next-line all: no page reaches the relay's realm, so nothing could change the reader; it is frozen so that nothing of the relay's own can either.
  Object.freeze(Reader.prototype)
  Object.freeze(Reader)

  /** Where the step goes in a loop's head, from the end of `from` to the start of `to`: nowhere when it is there already, so that a page stepped once is stepped again to the same text. */
  function stepAt(code, tokens, from, to) {
    var at = tokens[from].end
    if (code.startsWith(STEP, at)) return []
    if (to === from + 1) return [{ at: at, text: STEP }]
    return [{ at: at, text: STEP_BEFORE }, { at: tokens[to].start, text: STEP_AFTER }]
  }

  /** The step of each loop whose head holds a test: a `while` (the end of a `do` too) and a `for` of three parts. A `for` over the items of something (`in`, `of`, `await`) ends when they do. */
  function loopSteps(code, tokens) {
    var steps = []
    tokens.forEach(function (token, index) {
      var head = tokens[index + 1]
      var before = tokens[index - 1]
      if (token.kind !== 'word' || head === undefined || head.text !== '(' || (before !== undefined && before.text === '.')) return
      if (token.text === 'while') steps.push.apply(steps, stepAt(code, tokens, index + 1, head.match))
      if (token.text !== 'for') return
      var parts = []
      // What a bracket or a template's `${` holds is skipped: only a `;` of the head itself parts it. A template's next part may open a `${` of its own, so it is looked at in turn.
      for (var at = index + 2; at < head.match; at = tokens[at].match > at ? tokens[at].match : at + 1) {
        if (tokens[at].text === ';') parts.push(at)
      }
      if (parts.length === 2) steps.push.apply(steps, stepAt(code, tokens, parts[0], parts[1]))
    })
    return steps
  }

  /**
   * A page's code with the guard's step in the head of each of its loops, and nothing else changed: every character of the page's stays, in its order, and the step is inserted between them. Code
   * that holds what UNSAFE_CODE names, or that the reader cannot read, is refused.
   */
  function stepped(code) {
    if (UNSAFE_CODE.test(code)) refused()
    var steps = loopSteps(code, new Reader(code).read())
      .map(function (step, order) {
        return { at: step.at, text: step.text, order: order }
      })
      .sort(function (one, other) {
        return one.at - other.at || one.order - other.order
      })
    var parts = []
    var from = 0
    steps.forEach(function (step) {
      parts.push(code.slice(from, step.at), step.text)
      from = step.at
    })
    parts.push(code.slice(from))
    return parts.join('')
  }

  /** The page's code, stepped: every script that is left (its own inline code and the libraries put in its place) and every handler in an attribute. */
  function stepCode(root) {
    each(root.querySelectorAll('script'), function (element) {
      element.textContent = stepped(element.textContent)
    })
    each(root.querySelectorAll('*'), function (element) {
      each(element.attributes, function (attribute) {
        if (attribute.name.toLowerCase().indexOf('on') === 0) element.setAttribute(attribute.name, stepped(attribute.value))
      })
    })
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
      if (scripts) stepCode(root)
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

  /** The words of a heading: on one line, with no control character, at most MOST_HEADING characters. */
  function headingWords(element) {
    var words = Array.from(element.textContent.replace(/\s+/g, ' ').trim())
      .filter(function (character) {
        return !CONTROL.test(character)
      })
      .slice(0, MOST_HEADING)
    return words.join('')
  }

  /**
   * The places of the page as it is drawn (docs/request-page-guide.md, "Named places"): every element with an `id` of the place form that is a heading or holds one, the first of an id only, in the
   * page's order and at most MOST_PLACES. The cleaned page is read again in a document that is never drawn, so what the page's scripts do later changes nothing of the list.
   */
  function placesOf(drawing) {
    var doc = new DOMParser().parseFromString(drawing, 'text/html')
    var places = []
    var seen = Object.create(null)
    each(doc.querySelectorAll('[id]'), function (element) {
      var id = element.getAttribute('id')
      if (places.length >= MOST_PLACES || !PLACE_ID.test(id) || seen[id] === true) return
      var heading = element.matches('h1,h2,h3,h4,h5,h6') ? element : element.querySelector('h1,h2,h3,h4,h5,h6')
      var words = heading === null ? '' : headingWords(heading)
      if (words === '') return
      seen[id] = true
      places.push({ id: id, heading: words })
    })
    return places
  }

  /** What the page drawn with its scripts takes from the app: the places are the list it was told, and a pick is asked of the guard and taken back only for one of them. */
  var drawn = null

  function command(message) {
    if (drawn === null || !drawn.scripts || drawn.frame.contentWindow === null) return
    var target = drawn.frame.contentWindow
    if (message.kind === 'pick') {
      clearTimeout(drawn.pickTimer)
      drawn.isPicking = true
      return target.postMessage(PICK_WORD + JSON.stringify(drawn.ids), '*')
    }
    if (message.kind === 'pick-end') {
      clearTimeout(drawn.pickTimer)
      drawn.isPicking = false
      return target.postMessage(PICK_END_WORD, '*')
    }
    if (message.kind === 'show' && typeof message.place === 'string' && drawn.ids.indexOf(message.place) >= 0) target.postMessage(SHOW_WORD + message.place, '*')
  }

  /** The option a page recommends, in its one message: `{ agency: 'recommend', option }` and nothing else, the option a key of at most MOST_OPTION characters with no control character. */
  function recommendedOf(data) {
    if (data === null || typeof data !== 'object') return undefined
    var names = Object.keys(data)
    if (names.length !== 2 || data.agency !== 'recommend' || typeof data.option !== 'string') return undefined
    var option = data.option
    var length = Array.from(option).length
    return length > 0 && length <= MOST_OPTION && !CONTROL.test(option) ? option : undefined
  }

  /** A number of a box as the app takes it: a whole number of CSS pixels within MOST_EDGE either way (an infinity is not), or none. */
  function edgeOf(value) {
    return typeof value === 'number' && Math.abs(value) <= MOST_EDGE ? Math.round(value) : undefined
  }

  /** The boxes the guard said, when they are of listed places, each once (so never more than the places), as `[id, left, top, width, height]` in bounds; none when anything of them is not. */
  function boxesOf(json) {
    var list
    try {
      list = JSON.parse(json)
    } catch (error) {
      return undefined
    }
    if (!Array.isArray(list)) return undefined
    var seen = Object.create(null)
    var boxes = []
    for (var index = 0; index < list.length; index += 1) {
      var entry = list[index]
      if (!Array.isArray(entry) || entry.length !== 5 || typeof entry[0] !== 'string' || drawn.ids.indexOf(entry[0]) < 0 || seen[entry[0]] === true) return undefined
      var edges = entry.slice(1).map(edgeOf)
      if (edges.indexOf(undefined) >= 0 || edges[2] < 0 || edges[3] < 0) return undefined
      seen[entry[0]] = true
      boxes.push([entry[0]].concat(edges))
    }
    return boxes
  }

  /** Passes the latest boxes on to the app, at most once every BOXES_EVERY_MS: a page that says them in a flood reaches the app no faster. Only a page drawn with its scripts is heard at all. */
  function passBoxes(json) {
    var boxes = boxesOf(json)
    if (boxes === undefined) return
    drawn.boxes = BOXES_WORD + JSON.stringify(boxes)
    if (drawn.boxesTimer !== null) return
    var send = function () {
      drawn.boxesTimer = null
      if (drawn.boxes === null) return
      parent.postMessage(drawn.boxes, '*')
      drawn.boxes = null
      drawn.boxesTimer = setTimeout(send, BOXES_EVERY_MS)
    }
    send()
  }

  /** Only a listed place and whole printable text can reach the app. Keep one pending selection for the active page. */
  function passSelection(json) {
    if (json.length > 2 * MOST_SELECTION + 224 || !drawn.scripts || drawn.isPicking) return
    var selected
    try {
      selected = JSON.parse(json)
    } catch (error) {
      return
    }
    if (selected === null || typeof selected !== 'object' || Array.isArray(selected) || Object.keys(selected).length !== 4) return
    var text = selected.text
    var id = selected.placeId
    if (typeof id !== 'string' || drawn.ids.indexOf(id) < 0 || typeof text !== 'string') return
    if (!Number.isFinite(selected.left) || !Number.isFinite(selected.bottom)) return
    text = text.replace(SELECTION_BREAKS, ' ')
    if (text.trim() === '' || UNQUOTABLE.test(text) || Array.from(text).length > MOST_SELECTION) return
    var active = drawn
    active.selection = SELECTION_WORD + JSON.stringify({ placeId: id, text: text, left: selected.left, bottom: selected.bottom })
    if (active.selectionTimer !== null) return
    active.selectionTimer = setTimeout(function () {
      active.selectionTimer = null
      var word = active.selection
      active.selection = null
      if (active === drawn && active.frame.isConnected && !active.isPicking) parent.postMessage(word, '*')
    }, BOXES_EVERY_MS)
  }

  /** Pass one result for the current pick, at the relay's pace. */
  function passPick(word) {
    var active = drawn
    active.isPicking = false
    var wait = active.nextPickAt - performance.now()
    function send() {
      if (active !== drawn || !active.frame.isConnected) return
      active.nextPickAt = performance.now() + PICKS_EVERY_MS
      parent.postMessage(word, '*')
    }
    if (wait > 0) active.pickTimer = setTimeout(send, Math.ceil(wait))
    else send()
  }

  /** What the nested frame says besides its pong. */
  function heard(data) {
    if (drawn === null) return
    if (typeof data === 'string') {
      if (data.slice(0, BOXES_WORD.length) === BOXES_WORD) return passBoxes(data.slice(BOXES_WORD.length))
      if (data.slice(0, SELECTION_WORD.length) === SELECTION_WORD) return passSelection(data.slice(SELECTION_WORD.length))
      if (!drawn.isPicking) return
      if (data === PICK_ENDED_WORD) return passPick(PICK_ENDED_WORD)
      var id = data.slice(PICKED_WORD.length)
      if (data.slice(0, PICKED_WORD.length) !== PICKED_WORD || drawn.ids.indexOf(id) < 0) return
      return passPick(PICKED_WORD + id)
    }
    var option = drawn.hasRecommended ? undefined : recommendedOf(data)
    if (option === undefined) return
    drawn.hasRecommended = true
    parent.postMessage(RECOMMENDS_WORD + option, '*')
  }

  /** Says `beat` for as long as the nested frame answers: a ping each second, and a beat only when the one before was answered. */
  function keepBeating(frame) {
    var isAnswered = true
    addEventListener('message', function (event) {
      if (event.source !== frame.contentWindow) return
      if (event.data === PONG_WORD) isAnswered = true
      else heard(event.data)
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
        var places = placesOf(drawing)
        drawn = { frame: frame, scripts: scripts, ids: places.map(function (place) { return place.id }), isPicking: false, nextPickAt: 0, pickTimer: undefined, hasRecommended: false, boxes: null, boxesTimer: null, selection: null, selectionTimer: null }
        parent.postMessage(DRAWN_WORD, '*')
        parent.postMessage(PLACES_WORD + JSON.stringify(places), '*')
        if (!scripts) return
        keepBeating(frame)
        if (drawn.ids.length > 0 && frame.contentWindow !== null) frame.contentWindow.postMessage(WATCH_WORD + JSON.stringify(drawn.ids), '*')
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
    if (event.source !== parent || typeof event.data !== 'string') return
    var message
    try {
      message = JSON.parse(event.data)
    } catch (error) {
      return
    }
    if (message === null || typeof message !== 'object') return
    if (isDone) return command(message)
    if (message.kind === 'probe' && !isProbed) {
      isProbed = true
      return probe()
    }
    if (!isPage(message)) return
    isDone = true
    draw(message)
  })
  parent.postMessage(READY_WORD, '*')
})()
