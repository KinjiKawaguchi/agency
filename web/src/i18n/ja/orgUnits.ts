// 組織画面の単位の木。言葉は、オーナーのモック v24 と docs/glossary.md（単位）に従う。
import type { Messages } from '../en'

export const orgUnits: Messages['orgUnits'] = {
  title: '単位',
  treeLabel: '単位の木',
  count: (units, participants) => `単位 ${units} つ、メンバー ${participants} 人`,
  notJoined: 'まだ参加していない',
  seatLabel: (name) => `${name}、まだ参加していない`,
  seatsCount: (count) => `まだ参加していない ${count}`,
  above: '上の単位',
  moreAbove: (hidden) => `… ほか ${hidden} 段上まで`,
  showMore: (shown, rest) => `さらに ${shown} 件を表示（残り ${rest}）`,
  fold: (name) => `${name}をたたむ`,
  unfold: (name) => `${name}を開く`,
  level: (level) => `${level} 段目`,
  loading: '単位を読み込み中です。',
  search: {
    field: '単位やメンバーを検索',
    results: '検索結果',
    found: (count) => `検索結果 ${count} 件`,
    more: (rest) => `ほか ${rest} 件。言葉を足して、絞ってください。`,
    none: '見つかりません。言葉を変えるか、消してください。',
    between: ' › ',
  },
  empty: { title: 'まだ何もありません', text: '組織に単位ができると、ここに表示されます。' },
  chooseOrg: '組織',
  oldNode: { title: 'ホームノードが古いようです', text: '組織の画面を出せません。ノードを更新すると出ます。' },
  what: '単位',
  page: {
    tabsLabel: (name) => `${name}のページ`,
    actionsLabel: (name) => `${name}の操作`,
    back: '単位',
    head: (name) => `責任者: ${name}`,
    notFound: { title: 'この単位はありません', text: '組織にこの単位がありません。' },
    choose: '単位を選んでください。',
    tabs: { state: '状態', tasks: 'タスク', budget: '予算', goal: '目標', results: '成果' },
  },
}
