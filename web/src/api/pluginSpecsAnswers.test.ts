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
  ])('leaves out a plugin with %s, and keeps the others', (_name, changes) => {
    expect(readPluginSpecs({ plugins: [entry(changes), entry({ id: 'plain', settings: [], rules: [] })] }).map((plugin) => plugin.id)).toEqual(['plain'])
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
