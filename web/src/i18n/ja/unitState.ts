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
  progress: {
    title: '進み',
    period: '期間',
    days: (count) => `${count} 日`,
    figures: { merged: 'マージ', reverts: 'リバート', members: '動いたメンバー', busy: '稼働', cost: '費用' },
    perDay: '1 日にマージした数',
    day: (date, count) => `${date}: ${count} 件マージ`,
    teams: 'チーム',
    teamMerged: 'マージ',
    waited: (time) => `${time}以上`,
    waitedWhy: '返信を待った時間（実際はこれより長いことがあります）',
    teamFailed: (team) => `${team} の数字を読み込めませんでした。`,
    failed: '数字を読み込めませんでした。',
  },
  status: { backlog: 'バックログ', next: '次にやる', inProgress: '作業中', release: 'リリース待ち', done: '完了' },
}
