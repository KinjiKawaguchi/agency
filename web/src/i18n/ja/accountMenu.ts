import type { Messages } from '../en'

export const accountMenu: Messages['accountMenu'] = {
  limits: '契約の枠',
  readRefused: '契約の枠を読み込めませんでした。',
  windows: { sevenDay: '1週間', fiveHour: '5時間' },
  used: (window, percent) => `${window}の枠の${percent}を使用`,
  runsOut: (when) => `${when}ごろに使い切る見込み`,
  resets: (when) => `${when}にリセット`,
  stale: (window) => `${window}: リセット後の使用状況は、まだ読み取れていません。`,
  unread: 'この契約の使用状況は読み取れませんでした。',
  more: (count) => `ほか${count}件`,
  fold: 'たたむ',
}
