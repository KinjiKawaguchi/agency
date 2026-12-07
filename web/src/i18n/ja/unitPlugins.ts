import type { Messages } from '../en'
export const unitPlugins: Messages['unitPlugins'] = {
  from: (unit) => `${unit} に付いています`,
  panel: {
    kind: 'プラグイン',
    every: {
      seconds: (count) => `${count} 秒ごと`,
      minutes: (count) => `${count} 分ごと`,
      hours: (count) => `${count} 時間ごと`,
      days: (count) => `${count} 日ごと`,
    },
    unread: '読めません',
    rules: (labels) => `守る決まり: ${labels.join('。')}。`,
  },
  rules: {
    title: '守る決まり',
    scope: 'この単位の目標は、数字を伸ばすことではなく、プラグインの決まりを守り続けることです。',
    states: { kept: '守れています', broken: '守れていません', off: '決めていません', unknown: '読めていません' },
    now: (value) => `いま ${value}`,
    limit: (value) => `上限 ${value}`,
    noLimit: '上限がありません',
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
