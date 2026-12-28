import type { Messages } from '../en'
export const unitGoal: Messages['unitGoal'] = {
  title: '目標',
  scope: '目標は、KPI が届くべき値と期限を、単位ごとに決めたものです。',
  empty: {
    title: 'この単位の目標は、まだありません',
    text: '目標は、KPI がいつまでにどの値に届くかを決めたものです。この単位に目標が決まると、KPI の数字の推移と並んで、ここに出ます。',
  },
  target: (value, date) => `目標 ${value}（${date}まで）`,
  noTarget: 'この KPI の、この単位の目標は、まだありません。',
  above: (unit, value, date) => `上の単位（${unit}）の目標: ${value}（${date}まで）`,
  aboutAbove: '上の単位の目標は、参考として出します。下の単位が受け継ぐものではありません。',
  below: '下の単位の目標',
  wholeOrg: '組織全体',
  numbersUnread: 'KPI の数字を読み込めませんでした。',
  readingsUnread: '読み取りを読み込めませんでした。',
  readingsNone: 'この単位のどのチームにも、まだ狙いがないため、読み取る対象がありません。',
}
