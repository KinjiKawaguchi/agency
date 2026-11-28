// The chart of an org's people and AI agents.
import type { Messages } from '../en'

export const chart: Messages['chart'] = {
  empty: 'この図には、まだだれもいません。',
  holds: (people, agents) => `組織のメンバー ${people} 人、AI エージェント ${agents} 体`,
  waiting: (count) => `${count} 件のリクエストが待っています`,
  head: (role, name) => `${role}: ${name}`,
  noHead: '責任者はいません',
  roles: { organization: '組織の長', department: '部長', team: 'リーダー' },
  reportsTo: (name) => `報告先: ${name}`,
  alsoHeads: (count) => `${count} つを兼務`,
  sitsIn: (unit) => `所属: ${unit}`,
  fold: (unit) => `${unit} を畳む`,
  unfold: (unit) => `${unit} を開く`,
  foldAll: 'すべて畳む',
  unfoldAll: 'すべて開く',
  folding: '畳み',
  openOrg: (org) => `${org} の図を開く`,
  runtimeLead: (name) => `チームのランタイムは、${name} をリーダーとしています`,
  crumbs: 'この図の中の位置',
  teamPages: 'このチームのページ',
  noSuchFocus: 'これはこの組織にありません。',
  agent: 'AI エージェント',
  person: '組織のメンバー',
}
