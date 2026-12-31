import type { Messages } from '../en'

export const whoCard: Messages['whoCard'] = {
  place: '組織の中の場所',
  main: '主務',
  also: '兼務',
  head: '責任者',
  // A template, as the other words with holes: the Apple apps' tests read this file.
  post: (words) => `${words.join('・')}`,
  levels: (count) => `ほか${count}段`,
  mates: (count) => `+${count}`,
  waits: (when) => `あなたの返信を待っています・${when}`,
  moreRequests: (count) => `ほか${count}件`,
  reply: '返信する',
  tasks: '担当タスク',
  unread: (teams) => `${teams.join('、')} を読めませんでした。そこのタスクは分かりません。`,
  failed: '読み込めませんでした',
  again: 'もう一度読み込む',
  talk: 'チャット',
  organization: '組織で見る',
}
