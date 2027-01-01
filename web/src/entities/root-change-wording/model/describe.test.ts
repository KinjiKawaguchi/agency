import { en } from '@/i18n/en'
import { ja } from '@/i18n/ja'
import type { Me, OrgDefinition } from '@/api/clientApi'
import { rootChangesOf, type HeldChange } from '@/entities/root-change/@x/root-change-wording'
import { describeChange, titleOfChange } from './describe'
import { namesOf, NO_NAMES, type HeldNames } from './names'

const JA = ja.rootChanges
const EN = en.rootChanges
const base = { id: 'c', org: 'acme', receivedAt: '2026-12-10T00:00:00Z' }
const change = (fields: Partial<HeldChange>): HeldChange => ({ ...base, what: 'the node’s english', ...fields })

const UNITS: Readonly<Record<string, string>> = { web: 'Web' }
const TEAMS: Readonly<Record<string, string>> = { app: 'アプリ' }
const KPIS: Readonly<Record<string, string>> = { signups: 'Sign-ups', revenue: 'Revenue' }

/** The names a definition gives, and the present target and budget it holds, for the org `acme`. */
const NAMES: HeldNames = {
  unit: (org, id) => (org === 'acme' ? UNITS[id] : undefined),
  team: (org, id) => (org === 'acme' ? TEAMS[id] : undefined),
  kpi: (org, id) => (org === 'acme' ? KPIS[id] : undefined),
  seat: () => undefined,
  version: () => undefined,
  memberOf: () => undefined,
  target: (org, unit, kpi) => (org === 'acme' && unit === 'web' && kpi === 'signups' ? { value: '300', by: '2026-12-01' } : undefined),
  budget: (org, unit) => (org === 'acme' && unit === 'web' ? 300 : undefined),
  isReading: () => false,
}

describe('what a held addition of a KPI says (agency#5370)', () => {
  const add = (newKpi: HeldChange['newKpi']) => change({ kind: 'addKpi', newKpi })
  const count = { label: '登録者数', unit: 'count', goodWhen: 'higher' } as const

  it('names the KPI, its unit and which way is better, in Japanese and never in the node’s English', () => {
    expect(describeChange(add(count), JA)).toBe('組織の KPI「登録者数」を足す（単位: 件、高いほどよい）')
    expect(describeChange(add({ ...count, unit: 'percent', goodWhen: 'lower' }), JA)).toBe('組織の KPI「登録者数」を足す（単位: %、低いほどよい）')
    expect(describeChange(add({ ...count, unit: 'ratio' }), JA)).toContain('単位: 倍')
    expect(describeChange(add({ ...count, unit: 'seconds' }), JA)).toContain('単位: 秒')
    expect(describeChange(add({ label: 'Revenue', unit: 'money', currency: 'USD', goodWhen: 'higher' }), JA)).toContain('単位: ドル')
    expect(describeChange(add({ label: 'Revenue', unit: 'money', currency: 'JPY', goodWhen: 'higher' }), JA)).toContain('単位: JPY')
  })

  it('does not wait for the definition’s names, which it does not use', () => {
    expect(describeChange(add(count), JA, { ...NAMES, isReading: () => true })).toContain('登録者数')
  })

  it('reads the KPI from the node’s answer, and leaves the node’s words where a part is missing or unknown', () => {
    const read = (newKpi: unknown) => describeChange(rootChangesOf({ rootChanges: [{ ...base, kind: 'addKpi', what: 'the node’s english', newKpi }] } as unknown as Me)[0]!, JA)
    expect(read({ id: 'kpi-1', kind: 'product', ...count })).toBe('組織の KPI「登録者数」を足す（単位: 件、高いほどよい）')
    const unread = [undefined, 'count', { ...count, label: '' }, { ...count, unit: 'kilograms' }, { ...count, unit: 'money' }, { ...count, goodWhen: 'sideways' }]
    for (const newKpi of unread) expect(read(newKpi)).toBe('the node’s english')
  })

  it('stays the node’s English where the language has no words for it', () => {
    expect(describeChange(add(count), EN)).toBe('the node’s english')
  })
})

describe('what a held change says in Japanese, from its kind and fields (agency#3829)', () => {
  it('keeps the four sentences the page has always had', () => {
    expect(describeChange(change({ kind: 'addMember', member: 'carol', label: 'Carol' }), JA)).toBe('組織のメンバー Carol（carol）の追加')
    expect(describeChange(change({ kind: 'addDevice', member: 'bob', label: 'iPhone' }), JA)).toBe('bob のブラウザやアプリ「iPhone」の登録')
    expect(describeChange(change({ kind: 'removeDevice', member: 'bob', device: 'd1' }), JA)).toBe('bob のブラウザやアプリ d1 の登録解除')
    expect(describeChange(change({ kind: 'renameDevice', member: 'bob', device: 'd1', label: 'Work' }), JA)).toBe('bob のブラウザやアプリ d1 の名前を「Work」に変える')
  })

  it('words a seat that becomes a member', () => {
    expect(describeChange(change({ kind: 'claimSeat', member: 's1', label: 'iPhone', device: 'd1' }), JA)).toBe('まだ参加していない人 s1 を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）')
  })

  type Listed = [id: string, label: string]
  /** What is said of the seat `s1` of an org with these seats, members and external parties. */
  const seatSaid = (listed: { seats: Listed[]; people?: Listed[]; externals?: Listed[] }): string => {
    const named: object = Object.fromEntries(Object.entries(listed).map(([what, all]) => [what, all.map(([id, label]) => ({ id, label }))]))
    const other = { people: [], teams: [], seats: [{ id: 's1', label: 'Of another org' }] }
    const names = namesOf(new Map([['lab', other], ['acme', { ...other, ...named }]]) as unknown as Map<string, OrgDefinition>)
    return describeChange(change({ kind: 'claimSeat', member: 's1', label: 'iPhone', device: 'd1' }), JA, names).replace('を、組織のメンバーにする（ブラウザやアプリ「iPhone」で参加）', '')
  }

  it('names the seat by its definition, and adds the id where the name alone does not tell which seat it is', () => {
    const said = (...seats: Listed[]) => seatSaid({ seats })
    expect(said(['s1', 'Dana'], ['s2', 'Erin'])).toBe('まだ参加していない人「Dana」')
    expect(said(['s1', 'Da\u202Ena '])).toBe('まだ参加していない人「Da?na」')
    expect(said(['s1', 'Dana'], ['s2', 'Dana'])).toBe('まだ参加していない人「Dana」（s1）')
    expect(said(['s1', ' Dana'], ['s2', 'Dana  ']), 'spaces at the ends').toBe('まだ参加していない人「Dana」（s1）')
    expect(said(['s1', 'Da\u202Ena'], ['s2', 'Da\u200Bna']), 'alike once they are printed').toBe('まだ参加していない人「Da?na」（s1）')
    expect(said(['s1', 's2'], ['s2', 'Erin']), 'the id of another seat').toBe('まだ参加していない人「s2」（s1）')
    expect(said(['s1', 's1'])).toBe('まだ参加していない人「s1」')
    for (const unnamed of [said(), said(['s2', 'Dana']), said(['s1', '  '])]) expect(unnamed).toBe('まだ参加していない人 s1 ')
  })

  it('adds the id to a name that holds a mark of the sentence, which could read as the name and the id of another seat', () => {
    expect(seatSaid({ seats: [['s1', 'Dana」（s2）'], ['s2', 'Erin']] })).toBe('まだ参加していない人「Dana」（s2）」（s1）')
    for (const mark of '「」（）') expect(seatSaid({ seats: [['s1', `Da${mark}na`]] }), mark).toBe(`まだ参加していない人「Da${mark}na」（s1）`)
    expect(seatSaid({ seats: [['s1', 'Dana (legal)']] })).toBe('まだ参加していない人「Dana (legal)」')
  })

  it.each(['people', 'externals'] as const)('adds the id to a name that is the shown name or the id of one of the %s', (who) => {
    const beside = (name: string, other: Listed) => seatSaid({ seats: [['s1', name]], [who]: [['carol', 'Carol'], other] })
    expect(beside('Dana', ['d1', ' Dana '])).toBe('まだ参加していない人「Dana」（s1）')
    expect(beside('Da\u202Ena', ['d1', 'Da\u200Bna']), 'alike once they are printed').toBe('まだ参加していない人「Da?na」（s1）')
    expect(beside('dana', ['dana', 'Dana B.'])).toBe('まだ参加していない人「dana」（s1）')
    expect(beside('Dana', ['d1', 'Dan'])).toBe('まだ参加していない人「Dana」')
  })

  it('words an aim by the team’s and the KPIs’ names, and moves one', () => {
    const set = change({ kind: 'setAim', team: 'app', epic: 'P-12', kpi: 'signups' })
    expect(describeChange(set, JA, NAMES)).toBe('チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Sign-ups」にする')
    expect(describeChange({ ...set, replaces: 'revenue' }, JA, NAMES)).toBe('チーム「アプリ」の方針で、プロジェクト「P-12」の狙いを KPI「Revenue」から KPI「Sign-ups」に変える')
    expect(describeChange(change({ kind: 'clearAim', team: 'app', epic: 'P-12', kpi: 'signups' }), JA, NAMES)).toBe('チーム「アプリ」の方針から、プロジェクト「P-12」の KPI「Sign-ups」への狙いを外す')
  })

  it('says the id where the definition does not give the name, and where it could not be read', () => {
    expect(describeChange(change({ kind: 'setAim', team: 'app', epic: 'P-12', kpi: 'signups' }), JA)).toBe('チーム「app」の方針で、プロジェクト「P-12」の狙いを KPI「signups」にする')
    expect(describeChange(change({ kind: 'setAim', team: 'other', epic: 'P', kpi: 'x' }), JA, NAMES)).toBe('チーム「other」の方針で、プロジェクト「P」の狙いを KPI「x」にする')
  })

  it('words a target, and says the present one only when the definition holds it', () => {
    const set = change({ kind: 'setTarget', unit: 'web', kpi: 'signups', value: '500', by: '2026-12-31' })
    expect(describeChange(set, JA)).toBe('チーム「web」の KPI「signups」の目標を、2026-12-31 までに 500 にする')
    expect(describeChange(set, JA, NAMES)).toBe('チーム「Web」の KPI「Sign-ups」の目標を、2026-12-01 までに 300 から、2026-12-31 までに 500 に変える')
    expect(describeChange({ ...set, kpi: 'revenue' }, JA, NAMES)).toBe('チーム「Web」の KPI「Revenue」の目標を、2026-12-31 までに 500 にする')
    expect(describeChange(change({ kind: 'clearTarget', unit: 'web', kpi: 'signups' }), JA, NAMES)).toBe('チーム「Web」から、KPI「Sign-ups」の目標を外す')
  })

  it('words a unit’s weekly budget, and says the present one only when the definition holds it', () => {
    const set = change({ kind: 'setUnitBudget', unit: 'web', weeklyBudgetUsd: 500 })
    expect(describeChange(set, JA)).toBe('チーム「web」の週次予算を 500 米ドルにする')
    expect(describeChange(set, JA, NAMES)).toBe('チーム「Web」の週次予算を、300 米ドルから 500 米ドルに変える')
    expect(describeChange({ ...set, weeklyBudgetUsd: 0 }, JA)).toBe('チーム「web」の週次予算を 0 米ドルにする')
  })

  it('says a budget taken away only with the amount the definition holds, and the node’s words when it holds none', () => {
    const clear = change({ kind: 'clearUnitBudget', unit: 'web' })
    expect(describeChange(clear, JA, NAMES)).toBe('チーム「Web」の週次予算（300 米ドル）を取り除く')
    expect(describeChange(clear, JA)).toBe('the node’s english')
    expect(describeChange({ ...clear, unit: 'other' }, JA, NAMES)).toBe('the node’s english')
  })

  it('words who may write to a team’s agents', () => {
    expect(describeChange(change({ kind: 'setTalkCustody', team: 'app', custody: ['hardware', 'browser'] }), JA, NAMES)).toBe('チーム「アプリ」のエージェントに、鍵をハードウェアに置くアプリに加えて、ブラウザからも書けるようにする')
    expect(describeChange(change({ kind: 'setTalkCustody', team: 'app', custody: ['hardware'] }), JA, NAMES)).toBe('チーム「アプリ」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする')
    expect(describeChange(change({ kind: 'setTalkCustody', team: 'app', custody: ['file'] }), JA, NAMES)).toBe('the node’s english')
  })

  it('puts the node’s own English lines under the Japanese frame of an agent’s change, unchanged', () => {
    const lines = ['add member erin (Erin)', 'remove device d2 of bob']
    expect(describeChange(change({ kind: 'unitChange', member: 'bot-1', unit: 'web', changes: lines }), JA, NAMES)).toBe('エージェント bot-1 がチーム「Web」で変えた内容への署名: add member erin (Erin); remove device d2 of bob')
  })

  it('makes what somebody wrote printable, and quotes it', () => {
    expect(describeChange(change({ kind: 'setAim', team: 'app', epic: 'P\u202E-12', kpi: 'signups' }), JA, NAMES)).toContain('プロジェクト「P?-12」')
  })

  it('shows the node’s own words for a kind it does not know and for a field a sentence needs that is missing', () => {
    expect(describeChange(change({ kind: 'rotateMoon' }), JA)).toBe('the node’s english')
    for (const odd of [
      { kind: 'claimSeat', member: 's1' }, { kind: 'setAim', team: 'app', kpi: 'k' }, { kind: 'clearAim', epic: 'P', kpi: 'k' }, { kind: 'setTarget', unit: 'web', kpi: 'k', value: '1' },
      { kind: 'clearTarget', unit: 'web' }, { kind: 'setUnitBudget', unit: 'web' }, { kind: 'setTalkCustody', team: 'app' }, { kind: 'unitChange', member: 'b', unit: 'web' },
    ]) {
      expect(describeChange(change(odd), JA, NAMES), JSON.stringify(odd)).toBe('the node’s english')
    }
    expect(describeChange({ ...base, kind: 'rotateMoon' }, JA)).toBe(JA.unknownChange)
  })

  it('keeps the node’s words until the org’s definition is read, so that no id stands in for a name', () => {
    const reading: HeldNames = { ...NO_NAMES, isReading: (org) => org === 'acme' }
    expect(describeChange(change({ kind: 'setTarget', unit: 'web', kpi: 'signups', value: '5', by: '2026-12-31' }), JA, reading)).toBe('the node’s english')
    expect(describeChange(change({ kind: 'setTarget', org: 'lab', unit: 'web', kpi: 'signups', value: '5', by: '2026-12-31' }), JA, reading)).toContain('チーム「web」')
  })

  it('leaves English as it is: the four sentences, and the node’s own English for every other kind', () => {
    expect(EN.held).toBeUndefined()
    expect(describeChange(change({ kind: 'addMember', member: 'carol', label: 'Carol' }), EN)).toBe('Add member Carol (carol)')
    expect(describeChange(change({ kind: 'setTarget', unit: 'web', kpi: 'signups', value: '5', by: '2026-12-31' }), EN, NAMES)).toBe('the node’s english')
  })
})

describe('what a held change is called where its card says the rest', () => {
  it('names a new member alone, and calls any other change by what it does', () => {
    const joins = change({ kind: 'addMember', member: 'carol', label: 'Carol' })
    expect(titleOfChange(joins, JA)).toBe('Carolさんを組織に追加する')
    expect(titleOfChange(joins, EN)).toBe('Add Carol to the organization')
    expect(titleOfChange({ ...joins, label: 'Ca\u202Erol' }, EN)).not.toContain('\u202E')
    expect(titleOfChange(change({ kind: 'addMember', member: 'carol' }), EN)).toBe('the node’s english')
    for (const other of [change({ kind: 'addDevice', member: 'bob', label: 'iPhone' }), change({ kind: 'clearTarget', unit: 'web', kpi: 'signups' }), change({ kind: 'rotateMoon' })]) {
      expect(titleOfChange(other, JA, NAMES)).toBe(describeChange(other, JA, NAMES))
    }
  })
})
