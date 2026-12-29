// リクエストの保留の言葉。保留は、本人がインボックスから外しておくこと（docs/glossary.md の「保留」）。
import type { Messages } from '../en'

export const putOff: Messages['putOff'] = {
  button: '保留',
  row: (title) => `「${title}」を保留`,
  menu: 'いつ戻すか',
  backAt: 'インボックスに戻す日時',
  aboutAuthor: 'エージェントからの見え方',
  author: '送ったエージェントには、いつまで保留するかだけが伝わります。理由は伝わりません。別のノードのチームには、期限も伝わりません。',
  heldGroup: '保留中',
  talkGroup: 'やり取り中',
  unread: '返信があります',
  waiting: '返信を待っています',
  changed: '更新あり',
  choices: { hours: '3時間後', tomorrow: '明日の朝', monday: '月曜日の朝', open: '日時を決めない' },
  today: (clock) => `今日 ${clock}`,
  tomorrow: (clock) => `明日 ${clock}`,
  heldUntil: (time) => `${time}まで保留`,
  held: '日時を決めずに保留',
  wasUntil: (time) => `${time}まで保留しました`,
  was: '保留しました',
  takeBack: '今すぐ戻す',
  next: '次のリクエスト',
  notPutOff: '保留できませんでした。',
  notTakenBack: '戻せませんでした。',
}
