// すべての作業の画面: エピックとその子チケット、どのエピックにも属さないチケットを、作業を配る順に並べる。
import type { Messages } from '../en'

export const tickets: Messages['tickets'] = {
  title: 'チケット',
  lead: '組織のすべてのエピックとその子チケット、どのエピックにも属さないチケットを、各チームのハーネスがボードから読んだとおりに表示します。作業を配る順である優先度の順に並びます。',
  org: '組織',
  unavailable: 'このノードはまだチケットを返しません。',
  empty: 'チケットを返したチームはありません。',
  epics: 'エピック',
  withoutEpic: 'エピックに属さないチケット',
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
    // チームのノードが断ったときの言葉(この画面の言葉で)。
    refusals: {
      harness: 'このチームのハーネスは、まだ優先度を受け付けません。',
      owner: '優先度を決められるのは、チームの既定の回答者だけです。',
      newer: 'このチケットには、より新しい決定がすでに適用されています。',
    },
    // 決定の記録の行。
    logged: (ticket, priority) => `${ticket} の優先度を「${priority}」にしました。`,
    loggedClear: (ticket) => `${ticket} の優先度を外しました。`,
  },
}
