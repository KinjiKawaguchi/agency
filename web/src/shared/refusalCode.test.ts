import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { refusalSentence } from './refusalCode'

// The list of the protocol (`testdata/refusal-codes.json`, which the node's tests and the generated `RefusalCode` follow), read from where it is.
const listed = (JSON.parse(readFileSync(join(import.meta.dirname, '..', '..', '..', 'testdata', 'refusal-codes.json'), 'utf8')) as { codes: { code: string; status: number }[] }).codes
// The two that name no reason of their own, and those of a 403 or a 404, which the chat reads itself.
const WITH_NO_SENTENCE = ['invalid', 'messageNotAllowed', 'agentGone', 'teamGone', 'conflict']

describe('the codes of a refusal that this client has words for', () => {
  it('are all the codes of the protocol but the two that name no reason of their own and the three of a 403 or a 404', () => {
    expect(listed.filter(({ code }) => refusalSentence(en.app.writeRefusal, code) === undefined).map(({ code }) => code)).toEqual(WITH_NO_SENTENCE)
    expect(Object.keys(en.app.writeRefusal).length).toBe(listed.length - WITH_NO_SENTENCE.length)
    expect(Object.keys(ja.app.writeRefusal).sort()).toEqual(Object.keys(en.app.writeRefusal).sort())
  })

  it('have a sentence in both languages, each its own', () => {
    for (const { code } of listed.filter(({ code: one }) => !WITH_NO_SENTENCE.includes(one))) {
      expect(refusalSentence(en.app.writeRefusal, code)?.trim(), code).toBeTruthy()
      expect(refusalSentence(ja.app.writeRefusal, code)?.trim(), code).toBeTruthy()
    }
    for (const catalog of [en, ja]) {
      const sentences = Object.values(catalog.app.writeRefusal)
      expect(new Set(sentences).size).toBe(sentences.length)
    }
  })

  it('are not the names of the properties of an object, nor a code the client does not know, nor none given', () => {
    for (const given of [undefined, '', 'constructor', '__proto__', 'hasOwnProperty', 'aCodeOfANewerNode', 'Invalid', ' budgetNotSet']) expect(refusalSentence(en.app.writeRefusal, given), String(given)).toBeUndefined()
    expect(refusalSentence(en.app.writeRefusal, 'budgetNotSet')).toBe(en.app.writeRefusal.budgetNotSet)
  })
})
