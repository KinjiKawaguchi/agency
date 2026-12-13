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
  settings: {
    open: '設定',
    title: 'プラグインの設定',
    interval: '読む間隔',
    mark: '組織の木で、単位に印を付ける',
    save: '保存',
    failed: '設定を保存できませんでした。',
  },
  write: {
    alreadyAttached: 'この単位には、すでに付いています。',
    changed: 'ほかで変更されたため、開き直してください。',
    notKnown: '反映されたかどうか分かりません。',
    notRead: 'この単位のプラグインを、いま読めません。',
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
    limit: { atMost: (value) => `上限 ${value}`, atLeast: (value) => `下限 ${value}` },
    noLimit: { atMost: '上限がありません', atLeast: '下限がありません' },
    beyond: { label: '守れていない:', separator: '、', count: (count) => `${count} つ` },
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
