// @vitest-environment jsdom
import fc from 'fast-check'
import { frozenPrototypes, runRelay } from '../../../test/pageRelayRealm'

// The relay inserts the guard's step into the head of each loop of a page's code (public/frame/page.js, `stepped`), so that a loop that keeps the page from answering is stopped. Pages are run here
// through the real relay, and what it gives the frame is read back. What is held, over generated code: the step is only inserted (every character of the page's stays, in its order); stepping again
// changes nothing (the take-out settles); the stepped code does what the page's did, and steps at least once in each turn of a loop that has a test; code that would close or open a script or a comment
// early, that the reader cannot read to its end, or that nests past the depth limit, is refused and the page is drawn as its words. That the step stops a loop in a browser within its budget, and that the
// page then keeps answering, is held by the browser test (web/e2e/page.spec.ts).
const STEP = '__agencyStep()'
const STEP_BEFORE = '__agencyStep()&&('
const FALLBACK = 'In words.'
const RUNS = { numRuns: Number(process.env.AGENCY_FUZZ_CASES ?? 200) }

/** The relay, run against a stand-in for the app's window, given one page with its scripts on: the code of each script of the page as the frame is given it, or `undefined` when the words were drawn. */
function throughRelay(html: string): string[] | undefined {
  document.body.innerHTML = ''
  const listeners: Array<(event: MessageEvent) => void> = []
  const parent = { postMessage: () => undefined }
  runRelay(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, DOMParser)
  const message = JSON.stringify({ kind: 'page', html, fallback: FALLBACK, scripts: true, libraries: [] })
  listeners.forEach((listener) => listener({ data: message, source: parent } as unknown as MessageEvent))
  const frame = document.querySelector('iframe')
  if (frame === null) {
    expect(document.body.textContent).toContain(FALLBACK)
    return undefined
  }
  const drawn = new DOMParser().parseFromString(frame.getAttribute('srcdoc') ?? '', 'text/html')
  return Array.from(drawn.querySelectorAll('script:not([data-agency-guard])'), (script) => script.textContent ?? '')
}

const pageOf = (code: string): string => `<!doctype html><body><p>page</p><script>${code}</script>`

/** The page's code stepped by the relay, which must draw it. */
function steppedOf(code: string): string {
  const scripts = throughRelay(pageOf(code))
  expect(scripts, 'the page was drawn').toBeDefined()
  expect(scripts).toHaveLength(1)
  return (scripts as string[])[0] as string
}

/** Whether `stepped` is `original` with only the steps inserted: with each step taken out, what is left is the original with a `)` for each step that opened one, and nothing else. */
function isOnlyInserted(original: string, stepped: string): boolean {
  const opened = stepped.split(STEP_BEFORE).length - 1
  const left = stepped.split(STEP_BEFORE).join('').split(STEP).join('')
  if (left.length !== original.length + opened) return false
  let at = 0
  let extra = ''
  for (const character of left) {
    if (at < original.length && character === original[at]) at += 1
    else extra += character
  }
  return at === original.length && extra === ')'.repeat(opened)
}

// Generated programs: loops of every kind, nested, with bounded tests, whose words also appear in strings, templates, expressions and comments where they are no loop. Each program returns the trace
// of what it did, and counts in `turns` each turn of a loop that has a test.
let names = 0
const nameOf = (): string => `v${(names += 1)}`
const noise = fc.constantFrom(
  "var s = 'while (x) for (;;) {'",
  'var t = `for (a; b; c) ${1 + (2)} while (y)`',
  'var r = /while\\(x\\)[)(]for/g',
  '/* for (;;) while (true) { */',
  '// while (1) {',
  'var o = { while: 1, for: 2 }; trace.push(o.while + o.for)',
  'var q = 10 / 2 / 1; trace.push(q)',
  'var u = `a${`b${"}"}`}c`; trace.push(u)',
  'var n = 3; n--; trace.push(n)',
)
type Program = (depth: number) => fc.Arbitrary<string>
const loop: Program = (depth) => {
  const body = depth <= 0 ? noise : fc.array(fc.oneof(noise, fc.constant('').chain(() => loop(depth - 1))), { maxLength: 2 }).map((parts) => parts.join('\n'))
  return fc.tuple(fc.integer({ min: 0, max: 4 }), body, fc.constantFrom('while', 'do', 'for', 'for-empty', 'for-in', 'for-of', 'for-template')).map(([times, inner, kind]) => {
    const name = nameOf()
    const counted = `turns += 1; trace.push('${name}' + ${name})\n${inner}\n`
    if (kind === 'while') return `var ${name} = 0; while (${name} < ${times}) { ${counted}; ${name}++ }`
    if (kind === 'do') return `var ${name} = 0; do { ${counted}; ${name}++ } while (${name} < ${times})`
    if (kind === 'for') return `for (var ${name} = 0; ${name} < ${times}; ${name}++) { ${counted} }`
    if (kind === 'for-template') return `for (var ${name} = \`\${0};\`.length - 2; ${name} < ${times}; ${name}++) ${'{'} ${counted} }`
    if (kind === 'for-empty') return `for (var ${name} = 0; ; ${name}++) { if (${name} >= ${times}) break; ${counted} }`
    if (kind === 'for-in') return `for (var ${name} in [${'0,'.repeat(times)}]) { trace.push('${name}' + ${name})\n${inner}\n}`
    return `for (var ${name} of [${'0,'.repeat(times)}]) { trace.push('${name}' + ${name})\n${inner}\n}`
  })
}
const program = fc.array(fc.oneof(noise, loop(2)), { minLength: 1, maxLength: 4 }).map((parts) => parts.join('\n'))

function runProgram(code: string): { trace: unknown[]; turns: number; steps: number } {
  let steps = 0
  const step = (): boolean => {
    steps += 1
    return true
  }
  const result = new Function('__agencyStep', `var trace = []; var turns = 0;\n${code}\nreturn { trace: trace, turns: turns }`)(step) as { trace: unknown[]; turns: number }
  return { ...result, steps }
}

describe('the relay steps the loops of a page’s code', () => {
  it('inserts the step and changes no character of the page’s', () => {
    fc.assert(
      fc.property(program, (code) => {
        expect(isOnlyInserted(code, steppedOf(code))).toBe(true)
      }),
      RUNS,
    )
  })

  it('steps a page once: what it gives is the same when it is stepped again, so the take-out settles', () => {
    fc.assert(
      fc.property(program, (code) => {
        const once = steppedOf(code)
        expect(steppedOf(once)).toBe(once)
      }),
      RUNS,
    )
  })

  it('gives code that does what the page’s did, and steps at least once in each turn of a loop that has a test', () => {
    fc.assert(
      fc.property(program, (code) => {
        const original = runProgram(code)
        const stepped = runProgram(steppedOf(code))
        expect(stepped.trace).toEqual(original.trace)
        expect(stepped.steps).toBeGreaterThanOrEqual(original.turns)
        expect(original.steps).toBe(0)
      }),
      RUNS,
    )
  })

  it('steps each kind of loop that has a test, in its head, and none that runs over items', () => {
    expect(steppedOf('while (a) b()')).toBe('while (__agencyStep()&&(a)) b()')
    expect(steppedOf('do b(); while (a, c)')).toBe('do b(); while (__agencyStep()&&(a, c))')
    expect(steppedOf('for (i = 0; i < n; i++) {}')).toBe('for (i = 0;__agencyStep()&&( i < n); i++) {}')
    expect(steppedOf('for (;;) {}')).toBe('for (;__agencyStep();) {}')
    expect(steppedOf('for (let k = (a, b); k; ) {}')).toBe('for (let k = (a, b);__agencyStep()&&( k); ) {}')
    expect(steppedOf('for (const k in o) {} for (const k of o) {} for await (const k of o) {}')).toBe('for (const k in o) {} for (const k of o) {} for await (const k of o) {}')
    expect(steppedOf('o.while(a); o.for(b); o?.while(c); x = { while: 1 }')).toBe('o.while(a); o.for(b); o?.while(c); x = { while: 1 }')
    expect(steppedOf('while(x)while(y);')).toBe('while(__agencyStep()&&(x))while(__agencyStep()&&(y));')
  })

  it('keeps a `use strict` directive first, in the script and in a function: nothing is inserted outside the head of a loop', () => {
    expect(steppedOf("'use strict'\nwhile (a) {}")).toBe("'use strict'\nwhile (__agencyStep()&&(a)) {}")
    expect(steppedOf('function f() { "use strict"; for (;;) break }')).toBe('function f() { "use strict"; for (;__agencyStep();) break }')
    fc.assert(
      fc.property(program, (code) => {
        expect(steppedOf(`'use strict';\n${code}`).startsWith("'use strict';\n")).toBe(true)
      }),
      { numRuns: Math.min(RUNS.numRuns, 50) },
    )
  })

  it('steps a handler in an attribute, and nothing that is not one', () => {
    const drawn = throughRelay('<!doctype html><body><button onclick="while (go) go()" title="while (x)">press</button>')
    expect(drawn).toEqual([])
    const frame = document.querySelector('iframe')
    const doc = new DOMParser().parseFromString(frame?.getAttribute('srcdoc') ?? '', 'text/html')
    expect(doc.querySelector('button')?.getAttribute('onclick')).toBe('while (__agencyStep()&&(go)) go()')
    expect(doc.querySelector('button')?.getAttribute('title')).toBe('while (x)')
  })

  it('steps a library the app brought, as it steps the page’s own code', () => {
    document.body.innerHTML = ''
    const listeners: Array<(event: MessageEvent) => void> = []
    const parent = { postMessage: () => undefined }
    runRelay(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, DOMParser)
    const url = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
    const message = JSON.stringify({ kind: 'page', html: `<script src="${url}"></script>`, fallback: FALLBACK, scripts: true, libraries: [{ url, kind: 'script', text: 'for(;;)break' }] })
    listeners.forEach((listener) => listener({ data: message, source: parent } as unknown as MessageEvent))
    expect(document.querySelector('iframe')?.getAttribute('srcdoc')).toContain('for(;__agencyStep();)break')
  })

  it('reads a regular expression, a division and a template whole, so that no word in them is a loop', () => {
    expect(steppedOf('x = a / b / c; y = /for (;;)/.test(s); z = `${`while (a)`}`')).toBe('x = a / b / c; y = /for (;;)/.test(s); z = `${`while (a)`}`')
    expect(steppedOf('if (a) return\n/[/]while(x)/g')).toBe('if (a) return\n/[/]while(x)/g')
    expect(steppedOf('i++ / 2; while (i --> 0) {}')).toBe('i++ / 2; while (__agencyStep()&&(i --> 0)) {}')
    // After `)` and a property named like a keyword, `/` divides; after a block's `}`, it begins an expression.
    expect(steppedOf('y = (a) / 2; while (x) {} z = 1 / 1')).toBe('y = (a) / 2; while (__agencyStep()&&(x)) {} z = 1 / 1')
    expect(steppedOf('y = a.return / 2; while (x) {} z = 1 / 1')).toBe('y = a.return / 2; while (__agencyStep()&&(x)) {} z = 1 / 1')
    expect(steppedOf('if (a) {}\n/while (x)/.test(s)')).toBe('if (a) {}\n/while (x)/.test(s)')
  })

  it('parts a `for` only by the semicolons of its own head, and leaves a head that is not of three parts', () => {
    expect(steppedOf('for (var f = function () { a(); b() }; f; ) {}')).toBe('for (var f = function () { a(); b() };__agencyStep()&&( f); ) {}')
    expect(steppedOf('for (a; b) {}')).toBe('for (a; b) {}')
  })

  it('puts the steps of a loop inside the head of another in the order of the code', () => {
    expect(steppedOf('while ((() => { while (y) {} return x })()) {}')).toBe('while (__agencyStep()&&((() => { while (__agencyStep()&&(y)) {} return x })())) {}')
  })
})

describe('the relay refuses code it would not step safely, and draws the words', () => {
  it('refuses code that would open a comment of the markup or close one, or that holds a comment of a classic script that looks like one', () => {
    for (const code of ['var a = "<!--"', 'x = 1\n  --> no', '-->', 'a <!-- b', 'var s = "<!--<script>"']) expect(throughRelay(pageOf(code)), code).toBeUndefined()
    expect(throughRelay('<!doctype html><button onclick="a &lt;!-- b">x</button>'), 'a handler').toBeUndefined()
  })

  it('refuses code that would close its script early: a script cannot hold it, but a handler can', () => {
    expect(throughRelay('<!doctype html><button onclick="x = \'&lt;/script>\'">x</button>')).toBeUndefined()
    expect(throughRelay('<!doctype html><button onclick="x = \'&lt;/SCRIPT>\'">x</button>')).toBeUndefined()
  })

  it('refuses a library that would close its script early, though the app checks that too', () => {
    document.body.innerHTML = ''
    const listeners: Array<(event: MessageEvent) => void> = []
    const parent = { postMessage: () => undefined }
    runRelay(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, DOMParser)
    const url = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
    const message = JSON.stringify({ kind: 'page', html: `<script src="${url}"></script>`, fallback: FALLBACK, scripts: true, libraries: [{ url, kind: 'script', text: 'x = "</script>"' }] })
    listeners.forEach((listener) => listener({ data: message, source: parent } as unknown as MessageEvent))
    expect(document.querySelector('iframe')?.getAttribute('srcdoc') ?? '').not.toContain('</script>"')
  })

  it('keeps `-->` inside a line, which is a decrement and a comparison', () => {
    expect(steppedOf('while (n --> 0) {}')).toBe('while (__agencyStep()&&(n --> 0)) {}')
  })

  it('refuses code it cannot read to its end', () => {
    for (const code of ['var s = "open', "var s = 'a\nb'", 'x = `open', 'x = `${open`', '/* open', 'x = /open', 'x = /a\n/', 'f(a]', 'f(', 'f)', '{', '}', 'x = `${a)}`']) {
      expect(throughRelay(pageOf(code)), code).toBeUndefined()
    }
  })

  it('refuses code whose brackets nest past the limit, and steps code at the limit', () => {
    const nested = (depth: number): string => `x = ${'('.repeat(depth)}1${')'.repeat(depth)}; while (x) x--`
    expect(steppedOf(nested(256))).toContain('while (__agencyStep()&&(x))')
    expect(throughRelay(pageOf(nested(257)))).toBeUndefined()
    expect(throughRelay(pageOf(`x = ${'`${'.repeat(257)}1${'}`'.repeat(257)}`))).toBeUndefined()
  })

  it('gives the frame only code the page had with the steps inserted, or draws the words, whatever the code', () => {
    fc.assert(
      fc.property(fc.string({ unit: fc.constantFrom(...'wforhile (){}[];/`$\'"\\\n*-<!>ab01 .'.split('')), maxLength: 60 }), (text) => {
        const original = new DOMParser().parseFromString(pageOf(text), 'text/html').querySelector('script')?.textContent ?? ''
        const scripts = throughRelay(pageOf(text))
        if (scripts === undefined) return
        expect(scripts.length).toBeLessThanOrEqual(1)
        if (scripts.length === 1) expect(isOnlyInserted(original, scripts[0] as string), JSON.stringify(text)).toBe(true)
      }),
      RUNS,
    )
  })

  it('refuses a `-->` after a block comment, which a classic script reads as a comment that would hide a loop from the step', () => {
    for (const code of ['/*\n*/ --> while (true) {}', '/* a */-->x']) expect(throughRelay(pageOf(code)), code).toBeUndefined()
  })

  it('freezes the prototypes of its realm when it starts, before it reads any page', () => {
    const realm = runRelay({ postMessage: () => undefined }, () => undefined, document, DOMParser)
    expect(frozenPrototypes(realm)).toEqual([true, true, true])
  })

  it('gives the frame only the page’s code with the steps inserted, or the words, whatever names of every object’s prototype the code holds', () => {
    const token = fc.constantFrom('__proto__', 'constructor', 'prototype', 'hasOwnProperty', 'toString', 'valueOf', 'while', 'for', '(', ')', '{', '}', ';', '/', '.', '=', 'a', '1', '`', '${', "'", '\n')
    fc.assert(
      fc.property(fc.array(token, { maxLength: 30 }), (tokens) => {
        const text = tokens.join(' ')
        const original = new DOMParser().parseFromString(pageOf(text), 'text/html').querySelector('script')?.textContent ?? ''
        const scripts = throughRelay(pageOf(text))
        if (scripts !== undefined) expect(isOnlyInserted(original, scripts[0] as string), JSON.stringify(text)).toBe(true)
      }),
      RUNS,
    )
  })

  it('reads its words in tables of its own: a word of the page that names a property of every object finds nothing there', () => {
    expect(steppedOf('x = a.constructor / 2; y = __proto__ / 3; while (z) {}')).toBe('x = a.constructor / 2; y = __proto__ / 3; while (__agencyStep()&&(z)) {}')
    expect(steppedOf('toString\n/a/g; while (z) {}')).toBe('toString\n/a/g; while (__agencyStep()&&(z)) {}')
  })
})

describe('an escaped end of a script stays escaped', () => {
  it('keeps the page’s escaped end of a script, in a string, a template, an expression and a comment, and builds no markup from it', () => {
    const closer = '<\\/script><link rel=preconnect href=data:,x><a id=out href=data:,x>x</a>'
    const codes = [
      `var s = "${closer}"; while (a) {}`,
      `var t = \`${closer}\`; while (a) {}`,
      'var r = /<\\/script><link rel=preconnect>/; while (a) {}',
      `// ${closer}\nwhile (a) {}`,
      `/* ${closer} */ while (a) {}`,
    ]
    for (const code of codes) {
      const original = new DOMParser().parseFromString(pageOf(code), 'text/html').querySelector('script')?.textContent ?? ''
      const scripts = throughRelay(pageOf(code))
      expect(scripts, code).toBeDefined()
      expect(scripts, code).toHaveLength(1)
      expect((scripts as string[])[0], code).toBe(original.replace('while (a)', 'while (__agencyStep()&&(a))'))
      const drawn = new DOMParser().parseFromString(document.querySelector('iframe')?.getAttribute('srcdoc') ?? '', 'text/html')
      expect(drawn.querySelectorAll('link, a').length, code).toBe(0)
    }
  })
})
