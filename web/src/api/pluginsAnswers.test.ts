import fc from 'fast-check'
import sample from '../../../testdata/plugins.sample.json' with { type: 'json' }
import { MalformedAnswer } from './malformedAnswer'
import { readPlugins, readSwitched } from './pluginsAnswers'

const [uptime, deps, releaseDate] = sample.list.plugins

describe('the plugin list as the settings read it', () => {
  it('reads the node’s sample in its order, with what the settings draw and nothing else', () => {
    expect(readPlugins(sample.list)).toEqual([
      { id: 'uptime', label: 'Uptime', reads: 'Whether an address answers, and how fast', isOn: true, keys: [], attachedTo: [{ org: 'acme', unit: 'app' }] },
      { id: 'deps', label: 'Dependency alerts', reads: 'The open dependency alerts of the listed repositories, with a read-only token', isOn: false, keys: [{ name: 'Repository token', isSet: true }], attachedTo: [] },
      { id: 'release-date', label: 'Release date', reads: 'Days left to the release', isOn: false, attachedTo: [] },
    ])
  })

  it('keeps keys left out as left out: the node could not tell, which is not "none"', () => {
    expect(readPlugins({ plugins: [releaseDate] })[0]).not.toHaveProperty('keys')
    expect(readPlugins({ plugins: [uptime] })[0]?.keys).toEqual([])
  })

  it.each([
    ['no id', { ...uptime, id: undefined }],
    ['an empty name', { ...uptime, label: '' }],
    ['no reads', { ...uptime, reads: undefined }],
    ['an on that is not true or false', { ...uptime, isOn: 'yes' }],
    ['units that are not a list', { ...uptime, attachedTo: null }],
    ['a unit with no org', { ...uptime, attachedTo: [{ unit: 'app' }] }],
    ['keys that are not a list', { ...deps, keys: 'none' }],
    ['a key with no name', { ...deps, keys: [{ isSet: true }] }],
    ['a key whose set is not true or false', { ...deps, keys: [{ name: 'Repository token', isSet: 'yes' }] }],
    ['not an object', 'uptime'],
  ])('refuses the whole list when one plugin has %s, so the others are never shown as the node\'s list', (_what, bad) => {
    expect(() => readPlugins({ plugins: [bad, deps] })).toThrow(MalformedAnswer)
    expect(() => readPlugins({ plugins: [deps, bad] })).toThrow(MalformedAnswer)
  })

  it('is the node’s whole list or a failed read, never a shorter or a doubled list, for any mix of readable, unreadable and repeated entries', () => {
    const readable = [uptime, deps, releaseDate]
    const unreadable = [{ ...uptime, id: undefined }, { ...uptime, isOn: 'yes' }, { ...deps, keys: 'none' }, 'uptime', null, 7, []]
    const entry = fc.oneof(fc.constantFrom(...readable).map((plugin) => ({ plugin, isReadable: true })), fc.constantFrom(...unreadable).map((plugin) => ({ plugin, isReadable: false })))
    fc.assert(
      fc.property(fc.array(entry, { maxLength: 12 }), (entries) => {
        const raw = { plugins: entries.map((one) => one.plugin) }
        const ids = entries.map((one) => (one.plugin as { id?: string } | null)?.id)
        if (entries.some((one) => !one.isReadable) || new Set(ids).size !== ids.length) {
          expect(() => readPlugins(raw)).toThrow(MalformedAnswer)
        } else {
          expect(readPlugins(raw).map((plugin) => plugin.id)).toEqual(entries.map((one) => (one.plugin as { id: string }).id))
        }
      }),
    )
  })

  it('refuses a list that names one plugin id twice, so a plugin is never drawn and counted twice', () => {
    expect(() => readPlugins({ plugins: [uptime, deps, uptime] })).toThrow(MalformedAnswer)
    expect(() => readPlugins({ plugins: [uptime, { ...uptime, label: 'Again' }] })).toThrow(MalformedAnswer)
    expect(readPlugins({ plugins: [uptime, deps] })).toHaveLength(2)
  })

  it('reads an empty list as a list with no plugin', () => {
    expect(readPlugins({ plugins: [] })).toEqual([])
  })

  it('ignores a member it does not know, so a value the answer should not hold is never kept', () => {
    const read = readPlugins({ plugins: [{ ...deps, token: 'sk-test-1234', keys: [{ name: 'Repository token', isSet: true, value: 'sk-test-1234' }] }] })
    expect(JSON.stringify(read)).not.toContain('sk-test-1234')
  })

  it('refuses an answer whose list is not a list', () => {
    expect(() => readPlugins({ plugins: {} })).toThrow(MalformedAnswer)
    expect(() => readPlugins(null)).toThrow(MalformedAnswer)
    expect(() => readPlugins([])).toThrow(MalformedAnswer)
  })

  it('reads the answer of a switch as one plugin, and refuses one it cannot read', () => {
    expect(readSwitched({ ...deps, isOn: true })).toMatchObject({ id: 'deps', isOn: true })
    expect(() => readSwitched({ ...deps, isOn: undefined })).toThrow(MalformedAnswer)
  })
})
