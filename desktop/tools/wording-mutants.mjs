// Break each deciding line of the wording guard in turn, and require the named test to fail.
// Every source is restored, whatever happens.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const guard = new URL('./inbox-words.mjs', import.meta.url)
const tests = new URL('./inbox-words.test.mjs', import.meta.url)
const output = new URL('../artifacts/', import.meta.url)
const cases = [
  ['stale', 'actual[file] !== expected[file]', 'false', 'a stale Rust file is named'],
  ['dropped-value', 'assert(source.includes(slot(name)), `the wording drops ${name}`)', 'void name',
    'a template that drops its value is refused'],
  ['value-branch', 'assert.equal(filled(source, parameters, values), fn(...values), `the wording branches on ${values.join(\', \')}`)',
    'void values', 'a template that branches on its value is refused'],
  ['empty-text-sample', "'&str': ['Acme', '']", "'&str': ['Acme']", 'a template that branches on a text value is refused'],
  ['grouped-sample', 'usize: [0, 1, 2, 101, 1234]', 'usize: [0, 1, 2, 101]', 'a count that groups its digits is refused'],
  ['singular', '`if count == 1 {', '`if false {', 'a count keeps its singular apart from the plural'],
  ['missing', 'assert(value !== undefined, `the web has no wording ${key}`)', 'void key', 'a missing web wording is refused'],
  ['control', '/[\\u0000-\\u001f\\u007f]/u', '/(?!)/u', 'control characters and lone surrogates are refused'],
  ['surrogate', "assert(value.isWellFormed(), 'a wording holds a lone surrogate')", 'void value',
    'control characters and lone surrogates are refused'],
  ['changed-once', 'assert.equal(text.split(from).length, 2,', 'assert.equal(2, 2,',
    'a changed sentence is the web\'s with one word replaced, and the web\'s word is found once'],
  ['changed-word', 'return text.replace(from, to)', 'return text',
    'a changed sentence is the web\'s with one word replaced, and the web\'s word is found once'],
  ['changed-template', 'swapped(key, swaps[index], fn(...values))', 'fn(...values)',
    'the talk words say what the web says, with the browser named as the app'],
  ['braces', "source.replaceAll('{', '{{').replaceAll('}', '}}')", 'source',
    'braces in a wording stay literal text in the format string'],
  ['shown-branch', "assert.equal(fn(count, slot('shown')), many(slot('shown')), `the wording branches on ${count}`)", 'void count',
    'a count written in digits that branches on its count is refused'],
  ['shown-singular', 'if count == 1 { ${rustFormat(one, parameters)} }', 'if count == 7 { ${rustFormat(one, parameters)} }',
    'a count written in digits keeps its singular apart from the plural'],
  ['fixed-first', 'rustFormat((...values) => fn(first, ...values), parameters)', 'rustFormat((...values) => fn(\'message\', ...values), parameters)',
    'a web wording that says one of several things by its first value is one method for each'],
  ['labelled-label', "assert(!many(count).includes(slot('label')), `the wording names the label for ${count}`)", 'void count',
    'a count and a label that names the label for more than one is refused'],
  ['labelled-singular', '`if count != 1 {', '`if count != 7 {',
    'a count and a label keep the label for one and the count for every other'],
]

mkdirSync(output, { recursive: true })
const original = readFileSync(guard, 'utf8')
try {
  for (const [name, deciding, replacement, test] of cases) {
    assert.equal(original.split(deciding).length, 2, `${name}: the deciding line changed`)
    writeFileSync(guard, original.replace(deciding, () => replacement))
    const run = spawnSync(process.execPath, ['--test', '--test-reporter=tap', fileURLToPath(tests)], { encoding: 'utf8' })
    const log = `${run.stdout}${run.stderr}`
    writeFileSync(new URL(`wording-mutant-${name}.txt`, output), log)
    assert(run.status !== 0 && new RegExp(`^not ok \\d+ - ${test}$`, 'm').test(log),
      `${name} survived: ${test}\n${log}`)
    console.log(`KILLED ${name}: ${test}`)
  }
} finally {
  writeFileSync(guard, original)
}
assert.equal(readFileSync(guard, 'utf8'), original)
