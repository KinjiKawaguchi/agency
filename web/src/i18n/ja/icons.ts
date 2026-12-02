// アイコンの言葉（design/icons）: アイコンだけのボタンの名前（title と、読み上げが言う名前）。1 つの意味に 1 つの言葉。状態の印が言う言葉。
// アイコンの `<title>` と同じ言葉で、`icons.test.ts` が design/icons/icons.svg と突き合わせる。
import { TALK_ICON } from '../../icons/names'
import type { Messages } from '../en'

export const icons: Messages['icons'] = {
  words: {
    search: '検索',
    filter: '絞り込み',
    sort: '並べ替え',
    add: '追加',
    close: '閉じる',
    back: '戻る',
    open: '開く',
    more: 'そのほか',
    send: '送信',
    mic: '音声で書く',
    [TALK_ICON]: '話しかける',
    inbox: 'インボックス',
    org: '組織',
    settings: '設定',
    edit: '編集',
    remove: '外す',
    refresh: '読み直す',
    copy: '写す',
    link: '別の画面で開く',
    bell: '通知',
    check: '済み',
    lock: '保留',
    person: '人',
    agent: 'エージェント',
    clock: '待っている',
    plug: 'プラグイン',
  },
  states: { working: '作業中', idle: '待機中', away: '起動していません' },
}
