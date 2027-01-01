import fc from 'fast-check'
import { canonicalJson, type Json } from '@/shared/signed-text'
import { VECTOR_TERMS } from '../test/heldTerms'
import { heldChangeText } from '../features/approve-root-change/model/heldApproval'
import { readHeldTerms } from './heldTerms'

// The property: the change the sheet draws is the change the browser digests, field for field. The reader takes a change only when it reads every field the node sent,
// keeps each as it came (an empty list of lines left out, as the protocol writes the change), and refuses everything else: a field it does not know, a null, a value of
// another type, a kind it does not know, a change of another org than the terms', and terms with a field it does not know. So nothing the node digests is unseen here.
// Bounds: every optional field of a change present or not with any text, list or whole number of its range; extra fields with any name and any JSON value.

const KINDS = ['addMember', 'addDevice', 'removeDevice', 'renameDevice', 'claimSeat', 'setAim', 'clearAim', 'setTarget', 'clearTarget', 'setUnitBudget', 'clearUnitBudget', 'unitChange', 'setTalkCustody'] as const
const custody = fc.constantFrom('hardware', 'browser', 'file')
const OPTIONAL_TEXTS = ['label', 'device', 'key', 'team', 'epic', 'kpi', 'replaces', 'unit', 'value', 'by'] as const
const KNOWN = new Set<string>(['id', 'org', 'kind', 'member', 'what', 'receivedAt', 'keyCustody', 'weeklyBudgetUsd', 'after', 'changes', 'custody', ...OPTIONAL_TEXTS])

const changes = fc.record(
  {
    id: fc.string(), org: fc.constant(VECTOR_TERMS.org), kind: fc.constantFrom(...KINDS), member: fc.string(), what: fc.string(), receivedAt: fc.string(),
    ...Object.fromEntries(OPTIONAL_TEXTS.map((key) => [key, fc.string()])),
    keyCustody: custody, weeklyBudgetUsd: fc.integer({ min: 0, max: 4_294_967_295 }), after: fc.maxSafeNat(), changes: fc.array(fc.string(), { maxLength: 3 }), custody: fc.array(custody, { maxLength: 3 }),
  },
  { requiredKeys: ['id', 'org', 'kind', 'member', 'what', 'receivedAt'] },
)
const termsOf = (change: unknown): unknown => ({ ...VECTOR_TERMS, change })
const extraKey = fc.string({ minLength: 1 }).filter((key) => !KNOWN.has(key) && key !== '__proto__')
const anyJson = fc.jsonValue()
const notText = fc.oneof(fc.integer(), fc.boolean(), fc.constant(null), fc.array(fc.string()), fc.object())

describe('the terms of an approval, read for the sheet and the digest at once', () => {
  it('keep every field of a change as it came, so the text digested is the change sent without its words and when it came', () => {
    fc.assert(
      fc.property(changes, (change) => {
        const read = readHeldTerms(termsOf(change))
        const { what: _what, receivedAt: _receivedAt, ...fields } = change as Record<string, unknown>
        const sent = Array.isArray(fields.changes) && fields.changes.length === 0 ? Object.fromEntries(Object.entries(fields).filter(([key]) => key !== 'changes')) : fields
        expect(heldChangeText(read.change)).toBe(canonicalJson(sent as Json))
        expect(read.change.what).toBe(change.what)
      }),
    )
  })

  it('refuse a change with a field the page does not read, whatever its value', () => {
    fc.assert(fc.property(changes, extraKey, anyJson, (change, key, value) => {
      expect(() => readHeldTerms(termsOf({ ...change, [key]: value }))).toThrow()
    }))
  })

  it('refuse a field the page reads when it is null or of another type', () => {
    const textFields = fc.constantFrom('id', 'member', 'what', 'receivedAt', ...OPTIONAL_TEXTS)
    fc.assert(fc.property(changes, textFields, notText, (change, key, value) => {
      expect(() => readHeldTerms(termsOf({ ...change, [key]: value }))).toThrow()
    }))
    fc.assert(fc.property(changes, fc.oneof(fc.integer({ max: -1 }), fc.double({ noInteger: true }), fc.constant(4_294_967_296), fc.string()), (change, value) => {
      expect(() => readHeldTerms(termsOf({ ...change, weeklyBudgetUsd: value }))).toThrow()
    }))
  })

  it('refuse a kind the page does not know, a change of another org, and terms with a field the page does not read', () => {
    fc.assert(fc.property(changes, fc.string().filter((kind) => !(KINDS as readonly string[]).includes(kind)), (change, kind) => {
      expect(() => readHeldTerms(termsOf({ ...change, kind }))).toThrow()
    }))
    fc.assert(fc.property(changes, fc.string().filter((org) => org !== VECTOR_TERMS.org), (change, org) => {
      expect(() => readHeldTerms(termsOf({ ...change, org }))).toThrow()
    }))
    fc.assert(fc.property(changes, fc.string({ minLength: 1 }).filter((key) => !['org', 'root', 'account', 'after', 'afterDigest', 'custody', 'change', '__proto__'].includes(key)), anyJson, (change, key, value) => {
      expect(() => readHeldTerms({ ...(termsOf(change) as object), [key]: value })).toThrow()
    }))
  })

  it('refuse a new KPI, by its kind and by its field, since the sheet shows neither', () => {
    const newKpi = { id: 'signups', label: 'Sign-ups', kind: 'product', unit: 'count', goodWhen: 'higher' }
    expect(() => readHeldTerms(termsOf({ ...VECTOR_TERMS.change, kind: 'addKpi' }))).toThrow()
    expect(() => readHeldTerms(termsOf({ ...VECTOR_TERMS.change, newKpi }))).toThrow()
  })

  it('refuse the fields of a version\'s lines, since the digest leaves them out', () => {
    const changes = ['add member bob (Bob)']
    const changeDetails = [{ kind: 'added', about: 'member', id: 'bob', name: 'Bob' }]
    expect(() => readHeldTerms(termsOf({ ...VECTOR_TERMS.change, changes }))).not.toThrow()
    expect(() => readHeldTerms(termsOf({ ...VECTOR_TERMS.change, changes, changeDetails }))).toThrow()
  })

  it('refuse terms whose custody is not one of the three, or whose version is not a whole number', () => {
    expect(() => readHeldTerms({ ...VECTOR_TERMS, custody: 'phone' })).toThrow()
    expect(() => readHeldTerms({ ...VECTOR_TERMS, after: 2.5 })).toThrow()
    expect(() => readHeldTerms({ ...VECTOR_TERMS, change: { ...VECTOR_TERMS.change, custody: ['browser', 'phone'] } })).toThrow()
  })
})
