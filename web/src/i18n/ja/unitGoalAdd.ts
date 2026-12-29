import type { Messages } from '../en'
export const unitGoalAdd: Messages['unitGoalAdd'] = {
  add: '目標を追加',
  close: '閉じる',
  start: '目標を決めましょう',
  pick: '目標にする数字を選ぶ',
  byHand: '手入力',
  back: '数字を選び直す',
  now: value => `いま ${value}`,
  target: '目標',
  atLeast: unit => `${unit}以上`,
  atMost: unit => `${unit}以下`,
  save: '保存',
  sourcesUnread: 'どのプラグインの数字かを読み込めませんでした。',
}
