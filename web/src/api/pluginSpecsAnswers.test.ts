import fc from 'fast-check'
import { MalformedAnswer } from './malformedAnswer'
import { readPluginSpecs } from './pluginSpecsAnswers'

const rule = { id: 'slow', label: 'Answers within', kind: 'atMost', measure: 'seconds', unit: 'seconds', default: '2' }
const setting = { name: 'url', label: 'Address', kind: 'url' }
const entry = (changes: Record<string, unknown> = {}) => ({ id: 'uptime', label: 'Uptime', reads: 'Whether an address answers', provider: 'node', isOn: true, keys: [], settings: [setting], rules: [rule], attachedTo: [], ...changes })

describe('the plugin list as the attach sheets read it', () => {
  it('keeps a plugin with its rules and its settings, and a default only where the node gave one', () => {
    const [plugin] = readPluginSpecs({ plugins: [entry({ rules: [rule, { ...rule, id: 'other', default: undefined }] })] })
    expect(plugin?.rules.map((one) => [one.id, one.default])).toEqual([['slow', '2'], ['other', undefined]])
    expect(plugin?.settings).toEqual([setting])
  })

  it.each([
    ['a rule of a kind it does not know', { rules: [{ ...rule, kind: 'around' }] }],
    ['a rule of a unit it does not know', { rules: [{ ...rule, unit: 'bytes' }] }],
    ['a rule whose default is not a decimal in the one form', { rules: [{ ...rule, default: '2.50' }] }],
    ['a rule with no label', { rules: [{ ...rule, label: '' }] }],
    ['rules that are not a list', { rules: 'many' }],
    ['a setting of a kind it does not know', { settings: [{ ...setting, kind: 'colour' }] }],
    ['settings that are not a list', { settings: undefined }],
    ['an entry that the settings list cannot read', { isOn: 'yes' }],
  ])('fails the whole list when one plugin has %s, so the others are never offered as the node’s list', (_name, changes) => {
    const plain = entry({ id: 'plain', settings: [], rules: [] })
    expect(() => readPluginSpecs({ plugins: [entry(changes), plain] })).toThrow(MalformedAnswer)
    expect(() => readPluginSpecs({ plugins: [plain, entry(changes)] })).toThrow(MalformedAnswer)
  })

  it('fails a list that names one plugin id twice, as a list that is not a list', () => {
    expect(() => readPluginSpecs({ plugins: [entry(), entry({ label: 'Again' })] })).toThrow(MalformedAnswer)
    expect(readPluginSpecs({ plugins: [entry(), entry({ id: 'other' })] }).map((plugin) => plugin.id)).toEqual(['uptime', 'other'])
  })

  it('is the node’s whole list or a failed read, for any mix of readable, unreadable and repeated entries', () => {
    const readable = ['uptime', 'deps', 'release-date'].map((id) => ({ ...entry({ id }), isReadable: true }))
    const unreadable = [{ isOn: 'yes' }, { rules: 'many' }, { settings: undefined }].map((changes) => ({ ...entry(changes), isReadable: false }))
    fc.assert(
      fc.property(fc.array(fc.constantFrom(...readable, ...unreadable), { maxLength: 8 }), (entries) => {
        const raw = { plugins: entries.map(({ isReadable: _isReadable, ...plugin }) => plugin) }
        const isWhole = entries.every((one) => one.isReadable) && new Set(entries.map((one) => one.id)).size === entries.length
        if (isWhole) expect(readPluginSpecs(raw).map((plugin) => plugin.id)).toEqual(entries.map((one) => one.id))
        else expect(() => readPluginSpecs(raw)).toThrow(MalformedAnswer)
      }),
    )
  })

  it('makes the words of a plugin printable', () => {
    const [plugin] = readPluginSpecs({ plugins: [entry({ label: `Up${String.fromCodePoint(0x202e)}time`, rules: [{ ...rule, label: `Slow${String.fromCodePoint(0x202e)}` }] })] })
    expect(plugin?.label).not.toContain(String.fromCodePoint(0x202e))
    expect(plugin?.rules[0]?.label).not.toContain(String.fromCodePoint(0x202e))
  })

  it('fails for an answer that is not a list of plugins', () => {
    expect(() => readPluginSpecs({ plugins: 'none' })).toThrow(MalformedAnswer)
    expect(() => readPluginSpecs([])).toThrow(MalformedAnswer)
  })
})
