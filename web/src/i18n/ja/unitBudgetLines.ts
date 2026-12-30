import type { Messages } from '../en'

export const unitBudgetLines: Messages['unitBudgetLines'] = {
  weekly: '週次予算',
  about: '月曜から日曜までに使える金額です。超えても、作業は止まりません。',
  none: '予算は未設定です',
  over: '予算を超えています',
  overBy: (amount) => `予算を ${amount} 超えています`,
  overGivenBy: (amount) => `配った予算の合計が、${amount} 多くなっています`,
}
