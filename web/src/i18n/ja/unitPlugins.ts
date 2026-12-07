import type { Messages } from '../en'
export const unitPlugins: Messages['unitPlugins'] = {
  rules: {
    title: '守る決まり',
    scope: 'この単位の目標は、数字を伸ばすことではなく、プラグインの決まりを守り続けることです。',
    states: { kept: '守れています', broken: '守れていません', off: '決めていません', unknown: '読めていません' },
    now: (value) => `いま ${value}`,
    limit: (value) => `上限 ${value}`,
    noLimit: '上限がありません',
    beyond: { label: '守れていない:', separator: '、', count: (count) => `全部で ${count} 件` },
    from: (unit) => `${unit} に付いています`,
    value: {
      count: (value) => `${value} 件`,
      percent: (value) => `${value}%`,
      seconds: (value) => `${value} 秒`,
      ratio: (value) => value,
    },
  },
  mark: {
    title: 'プラグインの決まりを守れていません',
    label: '決まりを守れていません',
  },
}
