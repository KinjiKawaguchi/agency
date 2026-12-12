import { describe, expect, it } from 'vitest'

const claim = { state: 'waiting', seat: 'Frontend', org: 'acme', pairingCode: '123456' }

const refusalOf = (read: (raw: unknown) => unknown, raw: unknown): string | undefined => {
  try {
    read(raw)
    return undefined
  } catch (error) {
    if (error instanceof Error && error.name === 'MalformedAnswer') return error.message
    throw error
  }
}

// The reader's shape is built once, when its module is loaded, and the claim page loads it while one of its tests runs. This file loads it in its test, not on its first line,
// so that the shape is built while a test that checks what it says is running: a mutant of the shape is then put to this test, and not only to a page that takes a good answer.
describe('the reader of where a claim stands, as it is loaded', () => {
  it('refuses a claim without each field the page shows, or with it as another type, and names the claim and the field', async () => {
    const { readClaimState } = await import('./claimAnswers')
    expect(refusalOf(readClaimState, claim)).toBeUndefined()
    for (const field of ['state', 'seat', 'org', 'pairingCode']) {
      expect(refusalOf(readClaimState, { ...claim, [field]: undefined }), `${field} left out`).toBe(`The node’s answer has a bad claim.${field}.`)
      expect(refusalOf(readClaimState, { ...claim, [field]: 3 }), `${field} as a number`).toBe(`The node’s answer has a bad claim.${field}.`)
    }
    expect(refusalOf(readClaimState, null)).toBe('The node’s answer has a bad claim.')
  })
})
