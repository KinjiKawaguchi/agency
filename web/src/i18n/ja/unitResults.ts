import type { Messages } from '../en'

export const unitResults: Messages['unitResults'] = {
  title: 'KPI',
  // the sentence goes when a unit has numbers of its own (#1509)
  scope: '組織全体の数字です。単位ごとの数字は、まだありません。',
  empty: {
    title: 'この単位の成果は、まだありません',
    text: '成果は、目標に対する KPI の数字です。組織に KPI を足して、この単位の目標と数字が入ると、推移と期限までの見込みが、ここに出ます。',
  },
  noNumber: '数字は、まだ入っていません。',
}
