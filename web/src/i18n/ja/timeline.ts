import type { Messages } from '../en'

// 言葉は、決めたタイムラインの画面の見本に合わせる。言葉どうしは「・」でつながない。
export const timeline: Messages['timeline'] = {
  title: 'タイムライン',
  what: 'タイムライン',
  states: { todo: '未着手', doing: '進行中', waiting: '待ち', blocked: 'ブロック中', unchanged: '変化なし', paused: '一時停止', done: '完了', dropped: 'やめた' },
  lasted: (minutes) => (minutes < 1 ? '1分未満' : minutes < 60 ? `${minutes}分` : `${Math.floor(minutes / 60)}時間${minutes % 60 === 0 ? '' : `${minutes % 60}分`}`),
  waitingFor: (time) => `${time}待っています`,
  unchangedFor: (time) => `${time}変化なし`,
  pausedFor: (time) => `${time}一時停止`,
  running: (text, time) => (text === undefined ? `バックグラウンドで実行中（${time}）` : `バックグラウンドで実行中：${text}（${time}）`),
  ran: (text, time) => (text === undefined ? `バックグラウンドで実行済み（${time}）` : `バックグラウンドで実行済み：${text}（${time}）`),
  droppedNote: 'やめた',
  between: (from, to) => `${from}〜${to}`,
  since: (from) => `${from}から`,
  fold: (count) => `完了した${count}件`,
  ended: '終了',
  endedRuns: (count) => `終了したバックグラウンド処理${count}件`,
  untitledRun: 'バックグラウンド処理',
  often: (count) => `${count}回`,
  openRequest: 'リクエストを開く',
  withheld: '内容は表示しません',
  unreadable: '記録を読めません',
  noPlan: '手順はありません',
  progress: (done, total) => `${total}件のうち${done}件が完了`,
}
