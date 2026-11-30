// すべての作業の画面: エピックとその子チケット、どのエピックにも属さないチケットを、作業を配る順に並べる。
import type { Messages } from '../en'

export const tickets: Messages['tickets'] = {
  title: 'チケット',
  lead: '組織のすべてのエピックとその子チケット、どのエピックにも属さないチケットを、各チームのハーネスがボードから読んだとおりに表示します。作業を配る順である優先度の順に並びます。',
  org: '組織',
  orgNotShown: (asked, shown) => `組織「${asked}」のチケットは読めません。${shown} を表示しています。`,
  unavailable: 'このノードはまだチケットを返しません。',
  empty: 'チケットを返したチームはありません。',
  epics: 'エピック',
  withoutEpic: 'エピックに属さないチケット',
  finished: (count) => `完了したエピック(${count})`,
  doneTickets: (count) => `完了(${count})`,
  openTickets: (count) => `未完了(${count})`,
  priorities: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し', unknown: 'この画面が知らない優先度', none: '優先度なし' },
  notHandedOut: '配られません',
  fromEpic: (priority) => `${priority}(エピックから)`,
  status: { backlog: 'バックログ', next: '次', inProgress: '進行中', release: 'リリース', done: '完了', unknown: 'この画面が知らない状態' },
  progress: (done, total) => `${total} 件中 ${done} 件完了`,
  noChildren: '子チケットはまだありません。',
  team: (team) => `チーム ${team}`,
  heldBy: (who) => `担当 ${who}`,
  unheld: '担当なし',
  points: (points) => `${points} ポイント`,
  pullRequests: '開いているプルリクエスト',
  teamsMissing: '次のチームのチケットはここにありません:',
  missing: (team, reason) => `${team}: ${reason}`,
  source: (path) => `AI エージェントが読むのと同じ答えです: GET ${path}`,
  // チケットの優先度を決める: チームの既定の回答者の決定。この端末が署名し、ほかの決定と同じように送る。
  set: {
    label: (title) => `${title} の優先度`,
    placeholder: '優先度を決める…',
    clear: '外す(エピックのものに従う)',
    notSent: (reason) => `優先度を送れませんでした: ${reason}`,
  },
}
