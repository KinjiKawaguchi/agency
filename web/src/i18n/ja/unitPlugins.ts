import type { Messages } from '../en'
export const unitPlugins: Messages['unitPlugins'] = {
  from: (unit) => `${unit} に付いています`,
  attach: {
    add: '＋ プラグインを足す',
    title: 'プラグインを足す',
    scope: (unit) => `${unit} に付けます。下の単位にも出ます。`,
    taken: (name) => `${name}（付いています）`,
    submit: '足す',
    cancel: 'やめる',
    failed: 'プラグインを足せませんでした。',
    detach: '外す',
    detachFailed: 'プラグインを外せませんでした。',
  },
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
    beyond: { label: '守れていない:', separator: '、', count: (count) => `全部で ${count} 件` },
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
