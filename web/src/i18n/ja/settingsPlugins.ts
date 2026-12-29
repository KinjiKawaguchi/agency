// 設定のプラグイン: 入れてあるもの、入れられるもの、チームに付ける場所。プラグインの名前と読むものは、ノードの言葉。
import type { Messages } from '../en'

export const settingsPlugins: Messages['settingsPlugins'] = {
  on: '入れてあるもの',
  available: '入れられるもの',
  noneOn: 'ありません。',
  attachedTo: '付いているチーム: ',
  keys: '使う鍵: ',
  key: (name, isSet) => `${name}（${isSet ? '設定済み' : '未設定'}）`,
  keysUnreadable: '使う鍵を読めませんでした',
  separator: '、',
  turnOn: (name) => `${name}を入れる`,
  turnOff: (name) => `${name}を外す`,
  turningOn: '入れています',
  turningOff: '外しています',
  switchFailed: {
    refused: '切り替えられませんでした。ノードが受け付けませんでした。',
    unreachable: '切り替えられませんでした。ノードに接続できません。',
    couldNotAnswer: '切り替えられませんでした。ノードがいま、答えを返せませんでした。',
  },
  attachHint: 'プラグインをチームに付けるのは、組織の画面のチームの「状態」からです。',
  attachAtTargets: 'プラグインをチームに付けるのは、組織の画面のチームの「目標」からです。',
}
