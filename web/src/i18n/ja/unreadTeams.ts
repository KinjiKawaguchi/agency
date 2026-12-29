// The one line about the teams that could not be read, on every screen that shows what they hold.
import type { Messages } from '../en'

export const unreadTeams: Messages['unreadTeams'] = {
  requests: {
    one: (name) => `${name}のリクエストを読み込めませんでした`,
    many: (count) => `${count} チームのリクエストを読み込めませんでした`,
  },
  work: {
    one: (name) => `${name}を読み込めませんでした`,
    many: (count) => `${count} チームを読み込めませんでした`,
  },
  about: '読み込めなかった内容の詳細',
  nodeSaid: (reason) => `チームのノードに接続できません: ${reason}`,
  since: (when) => `${when} に読んだ内容を表示しています。`,
  never: 'まだ読み込めていません。',
  workMissing: '読み込めなかったチームの止まっている仕事は、ここにありません。',
  readAgain: 'もう一度読み込む',
}
