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

describe('a change of which the node says what became', () => {
  const at = (fields: HistoryChange, words: typeof ja = ja) => sayingOf(fields, names, words)
  const WEB = { about: 'team', id: 'web', name: 'Web' } as const
  const ROOT = { kind: 'changed', about: 'root' } as const

  it.each([
    [{ kind: 'changed', about: 'weeklyBudget', id: 'docs', name: 'Docs', became: { weeklyBudgetUsd: 50 } }, 'Docsの週次予算を50ドルに変更', 'Docs: weekly budget changed to $50'],
    [{ kind: 'added', about: 'weeklyBudget', id: 'docs', name: 'Docs', became: { weeklyBudgetUsd: 1200 } }, 'Docsの週次予算を1,200ドルに設定', 'Docs: weekly budget set to $1,200'],
    [{ kind: 'changed', ...WEB, became: { unit: '画面' } }, 'Webを「画面」の下に移動', 'Web moved under “画面”'],
    [{ kind: 'changed', about: 'department', id: 'qa', name: 'QA', became: { unit: '画面' } }, 'QAを「画面」の下に移動', 'QA moved under “画面”'],
    [{ kind: 'changed', about: 'agent', id: 'scout', name: 'Scout', became: { unit: 'Web' } }, 'Scoutを「Web」に移動', 'Scout moved to “Web”'],
    [{ kind: 'changed', about: 'member', id: 'bob', name: 'Bob', became: { unit: 'Web' } }, 'Bobを「Web」に移動', 'Bob moved to “Web”'],
    [{ kind: 'changed', about: 'seat', id: 'designer', name: 'Designer', became: { unit: 'Web' } }, 'Designerを「Web」に移動', 'Designer moved to “Web”'],
    [{ kind: 'changed', ...WEB, became: { node: 'Lab' } }, 'Webをノード「Lab」に移動', 'Web moved to the node “Lab”'],
    [{ kind: 'changed', ...WEB, place: 'Lab' }, 'Webをノード「Lab」に配置', 'Web placed on the node “Lab”'],
    [{ kind: 'changed', about: 'member', id: 'carol', name: 'Carol', became: { role: 'answerer' } }, 'Carolを「回答のみ」に変更', 'Carol changed to “Answers only”'],
    [{ kind: 'changed', about: 'member', id: 'carol', name: 'Carol', became: { role: 'member' } }, 'Carolの「回答のみ」を解除', 'Carol is no longer “Answers only”'],
    [{ ...ROOT, became: { root: 'newKey' } }, '組織の鍵を新しい鍵に変更', 'Root key replaced by a new one'],
    [{ ...ROOT, became: { root: 'recoveryStarted' } }, '組織の鍵の復旧を開始', 'Root key: recovery started'],
    [{ ...ROOT, became: { root: 'recoveryCancelled' } }, '組織の鍵の復旧を取り消し', 'Root key: recovery cancelled'],
  ] as const satisfies readonly (readonly [HistoryChange, string, string])[])('says %o whole, with nothing beside it', (fields, japanese, english) => {
    for (const [words, expected] of [[ja, japanese], [en as unknown as typeof ja, english]] as const) {
      const saying = at(fields, words)
      expect(`${saying?.name}${saying?.rest}`).toBe(expected)
      expect(saying).toMatchObject({ aside: undefined, isWhole: true })
    }
  })

  it('says beside something added what it was put in, and whose a browser is, by the name that the version itself gives', () => {
    expect(said({ kind: 'added', about: 'agent', id: 'scout', name: 'Scout', place: 'Web' })).toEqual(['Scoutを追加', 'Web'])
    expect(said({ kind: 'added', ...WEB, place: '画面' })).toEqual(['Webを追加', '画面'])
    expect(said({ kind: 'added', about: 'device', id: 'd-1', name: 'Laptop', member: 'bob', place: 'Robert' })).toEqual(['Laptopを追加', 'Robert'])
    expect(said({ kind: 'added', about: 'agent', id: 'scout', name: 'Scout', place: '' })).toEqual(['Scoutを追加', 'エージェント'])
    const carol = at({ kind: 'added', about: 'member', id: 'carol', name: 'Carol', place: 'Web', became: { role: 'answerer' } })
    expect(carol).toEqual({ name: 'Carol', rest: 'を「回答のみ」として追加', aside: 'Web', isWhole: true })
  })

  it('names a unit by its id too, since two units may have one name', () => {
    const agent = { about: 'agent', id: 'scout', name: 'Scout' } as const
    expect(at({ kind: 'changed', ...agent, became: { unit: 'Web' }, unit: 'web-2' })?.rest).toBe('を「Web (web-2)」に移動')
    expect(at({ kind: 'changed', ...WEB, became: { unit: '画面' }, unit: 'screens' }, en as unknown as typeof ja)?.rest).toBe(' moved under “画面 (screens)”')
    expect(at({ kind: 'added', ...agent, place: 'Web', unit: 'web-2' })?.aside).toBe('Web (web-2)')
    expect(at({ kind: 'added', ...agent, place: 'web', unit: 'web' })?.aside).toBe('web')
    expect(at({ kind: 'added', ...agent, place: '', unit: 'web' })?.aside).toBe('エージェント')
  })

  it('says a change as without it where the fields go together in a way it does not know', () => {
    const plain = at({ kind: 'changed', ...WEB })
    for (const became of [{ weeklyBudgetUsd: 5 }, { role: 'answerer' }, { root: 'newKey' }, { unit: '' }, { node: '' }] as const) expect(at({ kind: 'changed', ...WEB, became })).toEqual(plain)
    const agent = { kind: 'changed', about: 'agent', id: 'scout', name: 'Scout' } as const
    expect(at({ ...agent, became: { node: 'Lab' } })).toEqual(at(agent))
    const org = { kind: 'changed', about: 'org', name: 'Acme' } as const
    expect(at({ ...org, became: { unit: 'Web' } })).toEqual(at(org))
    for (const kind of ['added', 'removed'] as const) for (const became of [{ unit: 'Web' }, { node: 'Lab' }] as const) expect(at({ kind, ...WEB, became })).toEqual(at({ kind, ...WEB }))
    expect(at({ kind: 'removed', about: 'weeklyBudget', id: 'web', name: 'Web', became: { weeklyBudgetUsd: 5 } })?.rest).toBe('の週次予算を削除')
    expect(at({ ...ROOT, became: { unit: 'Web' } })).toBeUndefined()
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

  describe('of a node that marks the lines whose fields say all', () => {
    const KEY = { kind: 'added', about: 'unitKey', id: 'finance', name: 'Finance' } as const
    it.each([
      ['set a key of unit finance for agent scout (pairing code 1, weekly budgets up to 50 USD)', { ...KEY, saysAll: false }],
      ['revoke 1 key(s)', { kind: 'removed', about: 'revokedKeys', saysAll: false }],
      ['make bob the head of team app', { kind: 'changed', ...APP, became: { head: { id: 'bob', name: 'Bob' } }, saysAll: true }],
    ] as const satisfies readonly (readonly [string, HistoryChange])[])('stands there for "%s", which the page does not say whole', (sentence, fields) => {
      expect(moreOf(sentence, fields, sayingOf(fields, names, ja))).toBe(sentence)
    })

    it.each([
      ['remove the key of unit finance', { ...KEY, kind: 'removed', saysAll: true }],
      ['make carol an answerer', { kind: 'changed', ...BOB, became: { role: 'answerer' }, saysAll: true }],
      // The sentence says only that it changed, and the page says that.
      ['change member bob', { kind: 'changed', ...BOB, saysAll: false }],
    ] as const satisfies readonly (readonly [string, HistoryChange])[])('does not for "%s", which the page says whole', (sentence, fields) => {
      expect(moreOf(sentence, fields, sayingOf(fields, names, ja))).toBeUndefined()
    })

    it('goes by the mark before what the page takes for whole', () => {
      const fields: HistoryChange = { kind: 'changed', ...BOB, became: { role: 'answerer' } }
      const saying = sayingOf(fields, names, ja)
      expect(saying?.isWhole).toBe(true)
      expect(moreOf('make bob an answerer, and more', { ...fields, saysAll: false }, saying)).toBe('make bob an answerer, and more')
      expect(moreOf('make bob an answerer', fields, saying)).toBeUndefined()
    })
  })

  it('stands beside what the page says where the fields hold more than that: what a thing was before, the agent of a key, or a value the page has no words for', () => {
    const budget = { kind: 'changed', about: 'weeklyBudget', id: 'app', name: 'App', became: { weeklyBudgetUsd: 60 }, saysAll: true } as const
    const more = (fields: HistoryChange) => moreOf('the sentence', fields, sayingOf(fields, names, ja))
    expect(more(budget)).toBeUndefined()
    expect(more({ ...budget, was: { weeklyBudgetUsd: 50 } })).toBe('the sentence')
    expect(more({ kind: 'removed', about: 'unitKey', id: 'app', name: 'App', saysAll: true })).toBeUndefined()
    expect(more({ kind: 'removed', about: 'unitKey', id: 'app', name: 'App', agent: { id: 'scout' }, saysAll: true })).toBe('the sentence')
    expect(more({ kind: 'changed', ...APP, became: { head: { id: 'bob' } }, saysAll: true })).toBe('the sentence')
  })
})
