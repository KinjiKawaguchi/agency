import type { Messages } from '../en'

export const orgDraft: Messages['orgDraft'] = {
  join: (team, name, id) => `${team}のメンバーに、${id}を「${name}」として追加します。`,
  leave: (team, name, id) => `${team}のメンバーから、${id}の「${name}」を外します。`,
  team: (team, parent) => `${parent}の下にチーム「${team}」を追加します。`,
  agent: (agent, unit, job) => `${unit}にエージェント「${agent}」を追加します。${job ? `担当は「${job}」です。` : ''}`,
  seat: (seat, unit) => `${unit}に未参加のメンバー「${seat}」を追加します。`,
  rename: (seat, name) => `未参加のメンバー「${seat}」の名前を「${name}」に変えます。`,
  head: (unit, who, previous) => `${unit}の責任者を${previous ? `${previous}から` : ''}${who}にします。`,
  move: (what, to, from) => `${what}を${from ? `${from}から` : ''}${to}に移します。`,
  out: (agent, unit) => `${agent}を${unit}から外し、チームに所属しないエージェントとして組織に残します。`,
}
