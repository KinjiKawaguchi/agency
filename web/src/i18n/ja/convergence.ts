// The region of the org screen that says which version of the org's definition each node of the org holds (docs/glossary.md, "Convergence").
import type { Messages } from '../en'

export const convergence: Messages['convergence'] = {
  title: '組織の構成と権限の反映状況',
  what: '組織の構成と権限の反映状況',
  loading: '組織のノードに、どの版を持っているかを問い合わせています。',
  newest: (version) => `最新は版 ${version} です。`,
  newestSince: (version, when) => `最新は版 ${version} です（${when}から）。`,
  thisNode: 'このノード',
  upToDate: (version) => `版 ${version}（最新）`,
  behind: (version, newest) => `版 ${version}（最新は版 ${newest}）`,
  tookAt: (when) => `${when}に受け取りました`,
  late: '10 分以上遅れています',
  notOffered: (release) => `そのノードのリリース ${release} は、どの版を持っているかを返しません。そのノードを更新すると表示されます。`,
  reasons: {
    couldNotReach: 'このノードは、そのノードから答えを得られませんでした。',
    refused: 'そのノードがエラーを返しました。',
    notServed: 'そのノードは、どの版を持っているかを返しません。',
    badAnswer: 'そのノードが返した答えは、使えませんでした。',
    notAsked: 'このノードは、まだそのノードに問い合わせていません。',
    unknown: '理由は分かりません。',
  },
  team: {
    applied: (version) => `動いています（版 ${version} を反映済み）`,
    notSaid: '動いています（どの版を反映したかは、まだ返していません）',
    notStarted: '動いていません: 起動しないか、応答しません',
    notConfigured: 'このノードに置かれていますが、動かす設定がありません',
  },
}
