// チャットに、メッセージのほかに出すことば: まだない、返信を待っている、返信を表示しない、読めない。
import type { Messages } from '../en'

export const chatState: Messages['chatState'] = {
  awaiting: '返信を待っています',
  noMessages: 'メッセージはまだありません',
  notShown: 'この返信は表示していません',
  notShownWhy: 'シークレットのような文字列が含まれていました。',
  notFound: 'このチャットは見つかりません',
  notFoundWhy: 'エージェントが組織を離れたか、チームがチャットを受け付けていないか、チームのノードを読めませんでした。',
  toList: 'チャットの一覧へ',
  latestFailed: '最新の返信を読み込めませんでした',
  toNewest: '最新へ',
  newReply: '新しい返信',
  whole: { enter: '全画面にする', leave: '元の大きさに戻す' },
  readAgain: 'もう一度読み込む',
}
