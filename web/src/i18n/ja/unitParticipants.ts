import type { Messages } from '../en'

export const unitParticipants: Messages['unitParticipants'] = {
  title: 'メンバー',
  none: 'この単位のチームに、メンバーの記載はありません。',
  lanes: { 'needs-you': 'あなたの返信待ち', working: '作業中', waiting: '待ち', idle: '待機中', away: '離席' },
  since: (time) => `${time} から`,
  // The Apple app draws these two sentences and ties its words to them (UnitParticipantsWordsTieTests); the web does not draw them.
  summary: (working, total) => `メンバー ${total} 人のうち ${working} 人が作業中です。`,
  waitingOnYou: (count) => `メンバー ${count} 人があなたの返事を待っています。`,
  blocked: {
    title: '止まっている仕事',
    reasons: { needsDecision: '返信待ち', external: '外部の対応待ち', waitingOnPrevious: '先行する仕事待ち', timeOrEquipment: '時間か機材待ち' },
    since: (when) => `${when} から`,
    unassigned: '担当なし',
    more: (count) => `あと ${count} 件を表示`,
  },
  person: {
    states: { 'needs-you': 'あなたの返信待ち', waiting: '待ち' },
    waitingForAnswer: (title) => `あなたの返事を待っています: 「${title}」`,
    moreRequests: (count) => `ほか ${count} 件`,
  },
}
