import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { knownRefusalCode } from './refusalCode'

// The list of the protocol (`testdata/refusal-codes.json`, which the node's tests and the generated `RefusalCode` follow), read from where it is.
const listed = (JSON.parse(readFileSync(join(import.meta.dirname, '..', '..', '..', 'testdata', 'refusal-codes.json'), 'utf8')) as { codes: { code: string; status: number }[] }).codes
const NAMES_NO_REASON = ['invalid', 'conflict']

describe('the codes of a refusal that this client has words for', () => {
  it('are all the codes of the protocol but the two that name no reason of their own', () => {
    expect(listed.filter(({ code }) => knownRefusalCode(code) === undefined).map(({ code }) => code)).toEqual(NAMES_NO_REASON)
    expect(listed.filter(({ code }) => knownRefusalCode(code) !== undefined).length).toBe(listed.length - NAMES_NO_REASON.length)
  })

  it('have a sentence in both languages, each its own', () => {
    for (const { code } of listed.filter(({ code: one }) => !NAMES_NO_REASON.includes(one))) {
      const known = knownRefusalCode(code)
      expect(known, code).toBeDefined()
      if (known === undefined) continue
      expect(en.app.writeRefusal[known].trim(), code).not.toBe('')
      expect(ja.app.writeRefusal[known].trim(), code).not.toBe('')
    }
    for (const catalog of [en, ja]) {
      const sentences = Object.values(catalog.app.writeRefusal)
      expect(new Set(sentences).size).toBe(sentences.length)
    }
  })

  it('are not the names of the properties of an object, nor a code the client does not know, nor none given', () => {
    for (const given of [undefined, '', 'constructor', '__proto__', 'hasOwnProperty', 'aCodeOfANewerNode', 'Invalid', ' budgetNotSet']) expect(knownRefusalCode(given), String(given)).toBeUndefined()
    expect(knownRefusalCode('budgetNotSet')).toBe('budgetNotSet')
  })
})
