import sample from '../../../testdata/plugins.sample.json' with { type: 'json' }
import { MalformedAnswer } from './malformedAnswer'
import { readAttachment, readOrgPlugins, readUnitPlugins } from './unitPluginsAnswers'

const [current, unreadable] = sample.unit.panels

describe('the panels of a unit as the page reads them', () => {
  it('reads the node’s sample as it is: a current panel with its parts and rules, and one that cannot be read with its reason and no figure', () => {
    expect(readUnitPlugins(sample.unit)).toEqual(sample.unit)
    expect(readUnitPlugins(sample.unit).panels[1]).not.toHaveProperty('readAt')
    expect(readUnitPlugins(sample.unit).panels[1]?.rules[0]).not.toHaveProperty('measure')
  })

  it('keeps a word it does not know as it came: a newer node may say one, and the rules of the screen say what is drawn for it', () => {
    const read = readUnitPlugins({ ...sample.unit, panels: [{ ...current, state: 'paused', reason: 'tooBusy', rules: [{ ...current?.rules[0], kind: 'between', unit: 'furlongs', state: 'snoozing' }] }] })
    expect(read.panels[0]).toMatchObject({ state: 'paused', reason: 'tooBusy' })
    expect(read.panels[0]?.rules[0]).toMatchObject({ kind: 'between', unit: 'furlongs', state: 'snoozing' })
  })

  it('reads what the own panel gives back of the attachment, and none of it on a panel attached above', () => {
    const panels = readUnitPlugins(sample.unit).panels
    expect(panels[0]).toMatchObject({ onBroken: ['mark'], limits: [], settings: { url: 'https://status.example.com' } })
    expect(panels[1]).not.toHaveProperty('onBroken')
    expect(panels[1]).not.toHaveProperty('limits')
    expect(panels[1]).not.toHaveProperty('settings')
    expect(() => readUnitPlugins({ ...sample.unit, panels: [{ ...current, onBroken: 'mark' }] })).toThrow(MalformedAnswer)
  })

  it('reads the items beyond a rule’s limit as the node names them, and refuses names that are not text or a count that is not a number', () => {
    const beyond = { count: 12, items: ['repo-a', 'repo-b'] }
    const withBeyond = (value: unknown) => ({ ...sample.unit, panels: [{ ...current, rules: [{ ...current?.rules[0], beyond: value }] }] })
    expect(readUnitPlugins(withBeyond(beyond)).panels[0]?.rules[0]?.beyond).toEqual(beyond)
    const hidden = String.fromCodePoint(0x202e)
    expect(readUnitPlugins(withBeyond({ count: 1, items: [`repo${hidden}a`] })).panels[0]?.rules[0]?.beyond?.items[0]).not.toContain(hidden)
    expect(() => readUnitPlugins(withBeyond({ count: '12', items: [] }))).toThrow(MalformedAnswer)
    expect(() => readUnitPlugins(withBeyond({ count: 1, items: [3] }))).toThrow(MalformedAnswer)
  })

  it('keeps a figure as the node’s text and never as a number', () => {
    expect(readUnitPlugins(sample.unit).panels[0]?.rules[0]).toMatchObject({ measure: '2.4', limit: '2' })
    expect(() => readUnitPlugins({ ...sample.unit, panels: [{ ...current, rules: [{ ...current?.rules[0], measure: 2.4 }] }] })).toThrow(MalformedAnswer)
  })

  it('makes the words a plugin wrote printable: a character that reorders a line is a mark', () => {
    const dirty = `Up${String.fromCodePoint(0x202e)}time`
    const read = readUnitPlugins({ ...sample.unit, panels: [{ ...current, label: dirty, reads: dirty, rules: [{ ...current?.rules[0], label: dirty }] }] })
    expect(read.panels[0]).toMatchObject({ label: 'Up?time', reads: 'Up?time' })
    expect(read.panels[0]?.rules[0]?.label).toBe('Up?time')
  })

  it.each([
    ['no panels', { org: 'acme', unit: 'app' }],
    ['panels that are not a list', { ...sample.unit, panels: {} }],
    ['a panel with no state', { ...sample.unit, panels: [{ ...current, state: undefined }] }],
    ['a panel with no interval', { ...sample.unit, panels: [{ ...current, everySeconds: undefined }] }],
    ['an interval that is not a number', { ...sample.unit, panels: [{ ...current, everySeconds: '3600' }] }],
    ['a panel with no unit', { ...sample.unit, panels: [{ ...unreadable, unit: undefined }] }],
    ['rules that are not a list', { ...sample.unit, panels: [{ ...current, rules: null }] }],
    ['a rule with no state', { ...sample.unit, panels: [{ ...current, rules: [{ ...current?.rules[0], state: undefined }] }] }],
    ['a rule with no label', { ...sample.unit, panels: [{ ...current, rules: [{ ...current?.rules[0], label: undefined }] }] }],
    ['not an object', 'panels'],
  ])('refuses an answer with %s: a unit is not shown in part', (_what, bad) => {
    expect(() => readUnitPlugins(bad)).toThrow(MalformedAnswer)
  })
})

describe('the org’s attachments as the page reads them', () => {
  it('reads the node’s sample, with `marked` as the node said it and left out where it left it out', () => {
    expect(readOrgPlugins(sample.org)).toEqual(sample.org)
    const { marked: _marked, ...unmarked } = { ...sample.org.attachments[0], marked: true }
    expect(readOrgPlugins({ org: 'acme', attachments: [unmarked] }).attachments[0]).not.toHaveProperty('marked')
  })

  it.each([
    ['attachments that are not a list', { org: 'acme', attachments: 'none' }],
    ['no org', { attachments: [] }],
    ['a count of broken rules that is not a number', { org: 'acme', attachments: [{ ...sample.org.attachments[0], broken: 'one' }] }],
    ['a mark that is not true or false', { org: 'acme', attachments: [{ ...sample.org.attachments[0], marked: 'yes' }] }],
    ['an attachment with no unit', { org: 'acme', attachments: [{ ...sample.org.attachments[0], unit: undefined }] }],
  ])('refuses an answer with %s', (_what, bad) => {
    expect(() => readOrgPlugins(bad)).toThrow(MalformedAnswer)
  })
})

describe('an attachment as a write answers it', () => {
  const attachment = { org: 'acme', unit: 'app', plugin: 'uptime', settings: { url: 'https://status.example.com' }, limits: [{ rule: 'slow', limit: '2' }], onBroken: ['mark'], everySeconds: 3600 }

  it('is read as the node keeps it', () => {
    expect(readAttachment(attachment)).toEqual(attachment)
  })

  it.each([
    ['no settings', { ...attachment, settings: undefined }],
    ['a limit with no rule', { ...attachment, limits: [{ limit: '2' }] }],
    ['an onBroken that is not a list', { ...attachment, onBroken: 'mark' }],
    ['no interval', { ...attachment, everySeconds: undefined }],
  ])('refuses one with %s', (_what, bad) => {
    expect(() => readAttachment(bad)).toThrow(MalformedAnswer)
  })
})
