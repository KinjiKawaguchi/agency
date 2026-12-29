import type { HistoryChange } from '@/api/clientApi'
import { history as en } from '@/i18n/en/history'
import { history as ja } from '@/i18n/ja/history'
import { moreOf, sayingOf } from './sayings'

const names = new Map([['bob', 'Bob']])
const said = (fields: HistoryChange, words: typeof ja = ja) => {
  const saying = sayingOf(fields, names, words)
  return saying === undefined ? undefined : [`${saying.name}${saying.rest}`, saying.aside]
}
const KINDS = ['added', 'changed', 'removed'] as const

describe('a change in words', () => {
  it.each([
    [{ kind: 'added', about: 'agent', id: 'app-builder', name: 'Builder' }, ['Builderを追加', 'エージェント']],
    [{ kind: 'removed', about: 'department', id: 'old', name: '旧デザイン' }, ['旧デザインを削除', '部署']],
    [{ kind: 'changed', about: 'weeklyBudget', id: 'docs', name: 'Docs' }, ['Docsの週次予算を変更', undefined]],
    [{ kind: 'added', about: 'device', id: 'd-1', name: 'iPhone のアプリ', member: 'bob' }, ['iPhone のアプリを追加', 'Bob']],
    [{ kind: 'added', about: 'org', name: 'Acme' }, ['Acmeを作成', undefined]],
    [{ kind: 'added', about: 'unitKey', id: 'app', name: 'App', member: 'bob' }, ['Appの委任を追加', 'Bob']],
    [{ kind: 'removed', about: 'revokedKeys' }, ['鍵を失効', undefined]],
  ] as const satisfies readonly (readonly [HistoryChange, readonly [string, string | undefined]])[])('says %o', (fields, expected) => {
    expect(said(fields)).toEqual(expected)
  })

  it('never says a budget, a delegation or a revoked key as if the thing it is on were added or removed', () => {
    for (const about of ['weeklyBudget', 'unitKey', 'revokedKeys'] as const) {
      for (const kind of KINDS) {
        const usual = `Docs${ja.done.usual[kind]}`
        expect(said({ kind, about, id: 'docs', name: 'Docs' })?.[0]).not.toBe(usual)
      }
    }
  })

  it('names the root key by its word, and who holds it now beside it', () => {
    expect(said({ kind: 'changed', about: 'root', name: 'Bob', member: 'bob' })).toEqual(['組織の鍵を変更', 'Bob'])
    expect(said({ kind: 'changed', about: 'root', member: 'bob' })).toEqual(['組織の鍵を変更', 'Bob'])
  })

  it('does not say a change of the root of which the node names no holder: a recovery that starts has the same fields as a new key', () => {
    expect(said({ kind: 'changed', about: 'root' })).toBeUndefined()
    expect(said({ kind: 'changed', about: 'root', name: '' })).toBeUndefined()
  })

  it('stands on the id where there is no name, and says nothing where there is neither or the app does not know what it is about', () => {
    expect(said({ kind: 'added', about: 'agent', id: 'scout', name: '' })).toEqual(['scoutを追加', 'エージェント'])
    expect(said({ kind: 'added', about: 'agent' })).toBeUndefined()
    expect(said({ kind: 'removed', about: 'toString' as HistoryChange['about'], name: 'Docs' })).toBeUndefined()
  })

  it('has words for every subject and kind, in both languages', () => {
    for (const words of [en, ja]) {
      for (const about of Object.keys(en.subjects) as HistoryChange['about'][]) {
        for (const kind of KINDS) expect(sayingOf({ kind, about, id: 'x', name: 'X' }, names, words as typeof ja)?.rest.trim()).toBeTruthy()
      }
    }
  })
})

describe('the node’s sentence beside a change', () => {
  const BOB = { about: 'member', id: 'bob', name: 'Bob' } as const
  const APP = { about: 'team', id: 'app', name: 'App' } as const
  const NODE = { about: 'node', id: 'https://two.example.com', name: 'Two' } as const

  it.each([
    ['replace the key of member bob', { kind: 'changed', ...BOB }],
    ['bob takes seat dan (Dan)', { kind: 'changed', ...BOB }],
    ['make bob an answerer', { kind: 'changed', ...BOB }],
    ['add member bob (Bob) as answerer', { kind: 'added', ...BOB }],
    ['replace the key of device d-1 of bob', { kind: 'changed', about: 'device', id: 'd-1', name: 'Laptop', member: 'bob' }],
    ['let browsers write to the agents of team app', { kind: 'changed', ...APP }],
    ['make bob the owner of team app', { kind: 'changed', ...APP }],
    ['let member bob read the funding of node https://two.example.com', { kind: 'changed', ...NODE }],
    ['set the key of unit app for bob (pairing code 1, at most 1 unit below it, at most 2 agents in it)', { kind: 'added', about: 'unitKey', id: 'app', name: 'App', member: 'bob' }],
    ['change something these words do not name', { kind: 'changed', about: 'org', name: 'Acme' }],
    ['words that no one knows yet', { kind: 'changed', about: 'agent', id: 'scout', name: 'Scout' }],
  ] as const satisfies readonly (readonly [string, HistoryChange])[])('stands there for "%s"', (sentence, fields) => {
    expect(moreOf(sentence, fields)).toBe(sentence)
  })

  it.each([
    ['change member bob', { kind: 'changed', ...BOB }],
    ['add member bob (Bob)', { kind: 'added', ...BOB }],
    ['remove member bob', { kind: 'removed', ...BOB }],
    ['change device d-1 of bob', { kind: 'changed', about: 'device', id: 'd-1', name: 'Laptop', member: 'bob' }],
    ['change team app', { kind: 'changed', ...APP }],
    ['rename the org to Acme', { kind: 'changed', about: 'org', name: 'Acme' }],
    ['set a weekly budget of 50 USD for unit app', { kind: 'changed', about: 'weeklyBudget', id: 'app', name: 'App' }],
  ] as const satisfies readonly (readonly [string, HistoryChange])[])('does not for "%s", which the page says whole or keeps in the record', (sentence, fields) => {
    expect(moreOf(sentence, fields)).toBeUndefined()
  })
})
