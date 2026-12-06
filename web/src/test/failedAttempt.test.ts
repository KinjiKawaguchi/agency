// @vitest-environment jsdom
import { failedAttempt, LONGEST_MESSAGE, LONGEST_PAGE, pageOf } from './failedAttempt'

describe('the words that say why an attempt of a test failed', () => {
  it('names the attempt, the test and where in its file the error came through, and gives the message', () => {
    const task = { name: 'reads it', result: { retryCount: 1, errors: [{ message: 'first' }, { message: 'expected 2 to be 3', stack: 'Error: x\n    at src/device/Page.tsx:9:3\n    at src/device/Page.test.tsx:284:21\n    at node_modules/vitest/x.js:1:1' }] } }
    expect(failedAttempt(task)).toBe('Failed attempt 2 of "reads it" at src/device/Page.test.tsx:284:21:\nexpected 2 to be 3')
  })

  it('says the first attempt when there is no retry yet, and works without a place or a message', () => {
    expect(failedAttempt({ name: 'reads it', result: { errors: [{ message: 'no' }] } })).toBe('Failed attempt 1 of "reads it":\nno')
    expect(failedAttempt({ name: 'reads it' })).toBe('Failed attempt 1 of "reads it":\nno message')
  })

  it('cuts a message that dumps the page after its first lines', () => {
    const long = `Unable to find it\n${'<div />'.repeat(1000)}`
    expect(failedAttempt({ name: 'finds it', result: { errors: [{ message: long }] } })).toBe(`Failed attempt 1 of "finds it":\n${long.slice(0, LONGEST_MESSAGE)} …`)
    expect(failedAttempt({ name: 'a', result: { errors: [{ message: 'x'.repeat(LONGEST_MESSAGE) }] } })).toBe(`Failed attempt 1 of "a":\n${'x'.repeat(LONGEST_MESSAGE)}`)
  })

  it('adds what the page said then, when it said anything', () => {
    expect(failedAttempt({ name: 'a', result: { errors: [{ message: 'no' }] } }, 'Read again')).toBe('Failed attempt 1 of "a":\nno\nThe page then: Read again')
  })
})

describe('the words of the page a test left', () => {
  const pageWith = (html: string): HTMLElement => {
    const root = document.createElement('div')
    root.innerHTML = html
    return root
  }

  it('lists the headings, links, buttons, labels and notices in order, and marks a button that is off', () => {
    const root = pageWith('<h1>Devices</h1><a href="/x">Back</a><label>Name <input /></label><button>Send</button><button disabled>Read   again</button><p role="alert">Could not be read.</p><p>not listed</p>')
    expect(pageOf(root)).toBe('Devices | Back | Name | Send | Read again (off) | Could not be read.')
  })

  it('leaves out an element with no words, and says nothing of an empty page', () => {
    expect(pageOf(pageWith('<button></button><button disabled></button><a href="/x"> </a>'))).toBe('')
    expect(pageOf(pageWith(''))).toBe('')
  })

  it('cuts a page that says a great deal', () => {
    const joined = Array.from({ length: 400 }, (_, n) => `Item ${n}`).join(' | ')
    expect(pageOf(pageWith(Array.from({ length: 400 }, (_, n) => `<a href="/x">Item ${n}</a>`).join('')))).toBe(`${joined.slice(0, LONGEST_PAGE)} …`)
  })
})
