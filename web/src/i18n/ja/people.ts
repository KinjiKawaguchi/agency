// The participants and work screen.
import type { Messages } from '../en'

export const people: Messages['people'] = {
  title: 'メンバーの作業状況',
  team: (label) => `${label} チーム`,
  summary: (working, total) => `メンバー ${total} 人のうち ${working} 人が作業中です。`,
  waitingOnYou: (count) => `メンバー ${count} 人があなたの返事を待っています。`,
  roles: { lead: 'リーダー' },
  stateTags: { 'needs-you': 'あなたの返信待ち', working: '作業中', waiting: '待ち', idle: '待機中', away: '離席' },
  since: (when) => `${when} から`,
  holding: '担当',
  waitingForAnswer: 'あなたの返事を待っています',
  unassigned: '担当なし',
  blockedReasons: {
    needsDecision: '返信待ち',
    external: '外部の対応待ち',
    waitingOnPrevious: '先行する仕事待ち',
    timeOrEquipment: '時間か機材待ち',
  },
  eta: {
    none: '見込みはまだありません',
    around: (when) => `${when} ごろに終わる見込み`,
    latest: (when) => `遅くとも ${when}`,
    overBudget: (basis) => `見込みを過ぎています (${basis})`,
  },
  epicBar: (total, done, doing, blocked) => `${total} 件のうち、完了 ${done}、進行中 ${doing}、停止 ${blocked}`,
  legend: { done: '完了', doing: '進行中', blocked: '停止', rest: '未着手' },
}
