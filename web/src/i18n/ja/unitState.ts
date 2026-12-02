import type { Messages } from '../en'

export const unitState: Messages['unitState'] = {
  title: 'いまの動き',
  live: 'ライブ',
  agents: {
    title: 'エージェント',
    none: '状態を返すエージェントは、いません。',
    unreadable: '状態は読めません',
    since: (time) => `${time} から`,
  },
  flow: {
    title: '流れ',
    empty: 'この単位の出来事は、まだありません。',
    unread: (teams) => `${teams.join('、')}の出来事は、まだ読めません。`,
    from: (from, to) => `${from} → ${to}`,
    messageTo: 'にメッセージ',
    added: (ref) => `${ref} を足しました`,
    addedFor: (ref, who) => `${ref} を足しました（担当 ${who}）`,
    changed: (ref, from, to) => `${ref} が ${from} → ${to}`,
    opened: (ref) => `${ref} を出しました`,
    merged: (ref) => `${ref} をマージしました`,
  },
  status: { backlog: 'バックログ', next: '次にやる', inProgress: '作業中', release: 'リリース待ち', done: '完了' },
}
