import sample from '../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { Panel } from '@/api/calls/unitPlugins'
import { readUnitPlugins } from '@/api/unitPluginsAnswers'
import { draftOf, inputOf, intervalsOf, isChosen, isUnchanged, MARK } from './settingsDraft'

// The panels as the client reads them: the sample's own panel of `app` (an hour, marks, no limits, one setting) and the one attached to `product` above it.
const [own, above] = readUnitPlugins({ org: 'acme', unit: 'app', panels: sample.unit.panels }).panels as [Panel, Panel]
const held = (changes: Partial<Panel>): Panel => ({ ...own, ...changes })
const draft = (panel: Panel) => {
  const found = draftOf(panel, 'app')
  if (found === undefined) throw new Error('no draft')
  return found
}

describe('where the settings sheet is offered', () => {
  it('is on the unit’s own panel that gave the attachment back, and on none of a unit above', () => {
    expect(draftOf(own, 'app')).toBeDefined()
    expect(draftOf(above, 'app')).toBeUndefined()
    expect(draftOf(own, 'product')).toBeUndefined()
  })

  it.each(['onBroken', 'limits'] as const)('is not offered for a panel that left out %s: a save would drop what it holds', (member) => {
    expect(draftOf({ ...own, [member]: undefined }, 'app')).toBeUndefined()
  })

  it('is offered for a plugin with keys, which has no settings: that is no fault', () => {
    expect(draftOf({ ...own, settings: undefined }, 'app')).toBeDefined()
  })
})

describe('what the sheet sends', () => {
  it('is the interval and the mark chosen, and the rest of the attachment as the node gave it', () => {
    const panel = held({ everySeconds: 7_200, onBroken: ['mark', 'notify'], limits: [{ rule: 'slow', limit: '3' }], settings: { url: 'https://status.example.com' } })
    expect(inputOf({ ...draft(panel), everySeconds: 86_400, marks: false })).toEqual({
      settings: { url: 'https://status.example.com' },
      limits: [{ rule: 'slow', limit: '3' }],
      onBroken: ['notify'],
      everySeconds: 86_400,
    })
    expect(inputOf({ ...draft(panel), marks: true }).onBroken).toEqual([MARK, 'notify'])
  })

  it('keeps the interval and the mark as they were when nothing is chosen', () => {
    expect(inputOf(draft(own))).toEqual({ settings: own.settings, limits: [], onBroken: ['mark'], everySeconds: 3_600 })
    expect(inputOf(draft(held({ onBroken: [] })))).toMatchObject({ onBroken: [] })
  })

  it('sends the owner’s own limits as stored, never the limit in force of a rule: a default would become the owner’s', () => {
    const rule = { ...own.rules[0]!, limit: '2' }
    expect(inputOf(draft(held({ rules: [rule], limits: [] }))).limits).toEqual([])
    expect(inputOf(draft(held({ rules: [rule], limits: [{ rule: 'slow', limit: '5' }] }))).limits).toEqual([{ rule: 'slow', limit: '5' }])
  })

  it('has no settings for a plugin that has none to give, not an empty set', () => {
    expect(inputOf(draft({ ...own, settings: undefined }))).not.toHaveProperty('settings')
  })
})

describe('the intervals to choose from', () => {
  it('are an hour and a day, and the current one besides when it is neither, so that choosing does not lose it', () => {
    expect(intervalsOf(draft(own))).toEqual([3_600, 86_400])
    expect(intervalsOf(draft(held({ everySeconds: 600 })))).toEqual([600, 3_600, 86_400])
    expect(intervalsOf(draft(held({ everySeconds: 172_800 })))).toEqual([3_600, 86_400, 172_800])
  })
})

describe('whether the attachment is still what the sheet was opened on', () => {
  const opened = draft(held({ settings: { url: 'a', tags: ['x', 'y'] }, limits: [{ rule: 'slow', limit: '3' }] }))
  const read = (changes: Partial<Panel>) => draftOf(held({ settings: { url: 'a', tags: ['x', 'y'] }, limits: [{ rule: 'slow', limit: '3' }], ...changes }), 'app')

  it('is so for the same panel read again, however its keys come', () => {
    expect(isUnchanged(opened, read({}))).toBe(true)
    expect(isUnchanged(opened, read({ settings: { tags: ['x', 'y'], url: 'a' } }))).toBe(true)
  })

  it.each([
    ['the interval', { everySeconds: 86_400 }],
    ['the mark', { onBroken: [] }],
    ['a word of onBroken', { onBroken: ['mark', 'notify'] }],
    ['a limit', { limits: [{ rule: 'slow', limit: '4' }] }],
    ['a limit taken out', { limits: [] }],
    ['a setting', { settings: { url: 'b', tags: ['x', 'y'] } }],
    ['a setting that is lines', { settings: { url: 'a', tags: ['x'] } }],
    ['a setting taken out', { settings: undefined }],
  ] as const)('is not so when %s was changed elsewhere', (_what, changes) => {
    expect(isUnchanged(opened, read(changes as Partial<Panel>))).toBe(false)
  })

  it('is not so when a list of lines became an object of the same entries', () => {
    expect(isUnchanged(opened, read({ settings: { url: 'a', tags: { 0: 'x', 1: 'y' } as unknown as string[] } }))).toBe(false)
  })

  it('is not so when the panel is gone, or is no longer one that gives the attachment back', () => {
    expect(isUnchanged(opened, undefined)).toBe(false)
    expect(isUnchanged(opened, read({ onBroken: undefined }))).toBe(false)
  })
})

describe('whether there is anything to save', () => {
  it('is no while all is as the attachment holds it, and yes once the interval, the mark or a limit is another', () => {
    const opened = draft(held({ limits: [{ rule: 'slow', limit: '3' }] }))
    const limits = [{ rule: 'slow', limit: '3' }]
    expect(isChosen(opened, limits)).toBe(false)
    expect(isChosen({ ...opened, everySeconds: 86_400 }, limits)).toBe(true)
    expect(isChosen({ ...opened, marks: false }, limits)).toBe(true)
    expect(isChosen(opened, [{ rule: 'slow', limit: '4' }])).toBe(true)
    expect(isChosen(opened, [])).toBe(true)
  })

  it('sends the limits that were typed in place of those that are held', () => {
    expect(inputOf(draft(own), [{ rule: 'slow', limit: '4' }]).limits).toEqual([{ rule: 'slow', limit: '4' }])
  })
})
