// Changes held for the signature of the root key. A file of its own with no runtime import, as en/rootChanges.ts.
import type { Messages } from '../en'

export const rootChanges: Messages['rootChanges'] = {
  label: '組織の鍵の署名を待っている変更',
  title: (count) => `組織の鍵の署名を待っている変更が ${count} 件あります。`,
  item: (what, org, when) => `${what}（${org}、${when}にリクエスト）`,
  unknownChange: 'この画面では説明できない変更',
  addMember: (label, member) => `組織のメンバー ${label}（${member}）の追加`,
  addMemberTitle: (label) => `${label}さんを組織に追加する`,
  addDevice: (label, member) => `${member} のブラウザやアプリ「${label}」の登録`,
  removeDevice: (device, member) => `${member} のブラウザやアプリ ${device} の登録解除`,
  renameDevice: (device, label, member) => `${member} のブラウザやアプリ ${device} の名前を「${label}」に変える`,
  command: ['まとめて署名するには、組織の鍵のノードで ', ' を実行してください。'],
  // The kinds beyond the four above, from the owner's table (the answer to agency#3829): a name is said as the org's definition gives it, or its id.
  held: {
    claimSeat: (seat, label) => `まだ参加していない人 ${seat} を、組織のメンバーにする（ブラウザやアプリ「${label}」で参加）`,
    claimNamedSeat: (name, id, label) => `まだ参加していない人「${name}」${id === undefined ? '' : `（${id}）`}を、組織のメンバーにする（ブラウザやアプリ「${label}」で参加）`,
    setAim: (team, epic, kpi) => `チーム「${team}」の方針で、プロジェクト「${epic}」の狙いを KPI「${kpi}」にする`,
    changeAim: (team, epic, from, to) => `チーム「${team}」の方針で、プロジェクト「${epic}」の狙いを KPI「${from}」から KPI「${to}」に変える`,
    clearAim: (team, epic, kpi) => `チーム「${team}」の方針から、プロジェクト「${epic}」の KPI「${kpi}」への狙いを外す`,
    setTarget: (unit, kpi, value, by) => `チーム「${unit}」の KPI「${kpi}」の目標を、${by} までに ${value} にする`,
    changeTarget: (unit, kpi, currentValue, currentBy, value, by) => `チーム「${unit}」の KPI「${kpi}」の目標を、${currentBy} までに ${currentValue} から、${by} までに ${value} に変える`,
    clearTarget: (unit, kpi) => `チーム「${unit}」から、KPI「${kpi}」の目標を外す`,
    setUnitBudget: (unit, usd) => `チーム「${unit}」の週次予算を ${usd} 米ドルにする`,
    changeUnitBudget: (unit, from, to) => `チーム「${unit}」の週次予算を、${from} 米ドルから ${to} 米ドルに変える`,
    clearUnitBudget: (unit, usd) => `チーム「${unit}」の週次予算（${usd} 米ドル）を取り除く`,
    addKpi: (kpi, unit, better) => `組織の KPI「${kpi}」を足す（単位: ${unit}、${better}）`,
    kpiUnits: { percent: '%', count: '件', ratio: '倍', seconds: '秒', usd: 'ドル' },
    kpiBetter: { higher: '高いほどよい', lower: '低いほどよい' },
    talkWithBrowsers: (team) => `チーム「${team}」のエージェントに、鍵をハードウェアに置くアプリに加えて、ブラウザからも書けるようにする`,
    talkWithHardwareOnly: (team) => `チーム「${team}」のエージェントに書けるのを、鍵をハードウェアに置くブラウザやアプリだけにする`,
    unitChange: (agent, unit, changes) => `エージェント ${agent} がチーム「${unit}」で変えた内容への署名: ${changes}`,
  },
}
