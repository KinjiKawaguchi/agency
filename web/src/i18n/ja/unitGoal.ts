import type { Messages } from '../en'
export const unitGoal: Messages['unitGoal'] = {
  title: '目標',
  recordNumber: (name) => `${name}を記録`,
  number: '数字',
  scope: '目標は、KPI が届くべき値と期限を、チームごとに決めたものです。',
  empty: {
    title: 'このチームの目標は、まだありません',
    text: '目標は、KPI がいつまでにどの値に届くかを決めたものです。このチームに目標が決まると、KPI の数字の推移と並んで、ここに出ます。',
  },
  target: (value, date) => `目標 ${value}（${date}まで）`,
  noTarget: 'この KPI の、このチームの目標は、まだありません。',
  above: (unit, value, date) => `上のチーム（${unit}）の目標: ${value}（${date}まで）`,
  aboutAbove: '上のチームの目標は、参考として出します。下のチームが受け継ぐものではありません。',
  below: '下のチームの目標',
  wholeOrg: '組織全体',
  numbersUnread: 'KPI の数字を読み込めませんでした。',
  readingsUnread: '読み取りを読み込めませんでした。',
  readingsNone: 'このチームのエージェントのチームには、まだどこにも狙いがないため、読み取る対象がありません。',
}
