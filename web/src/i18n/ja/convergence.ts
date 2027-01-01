import type { convergence as english } from '../en/convergence'

// Which of the org's changes each node of the org has, by the numbers of the change history (docs/glossary.md, "Convergence"), as the iPhone and Android apps say it. Their tools and tests read this file; no screen of the web loads it.
export const convergence: typeof english = {
  title: '組織の変更の反映状況',
  what: '組織の変更の反映状況',
  loading: '組織のノードに、どの変更まで反映したかを問い合わせています。',
  newest: (version) => `最新の変更は#${version}です。`,
  newestSince: (version, when) => `最新の変更は#${version}です（${when}から）。`,
  thisNode: 'このノード',
  upToDate: (version) => `#${version}まで反映（最新）`,
  behind: (version, newest) => `#${version}まで反映（最新は#${newest}）`,
  tookAt: (when) => `${when}に受け取りました`,
  late: '10 分以上遅れています',
  notOffered: (release) => `そのノードのリリース ${release} は、どの変更まで反映したかを返しません。そのノードを更新すると表示されます。`,
  reasons: {
    couldNotReach: 'このノードは、そのノードから答えを得られませんでした。',
    refused: 'そのノードがエラーを返しました。',
    notServed: 'そのノードは、どの変更まで反映したかを返しません。',
    badAnswer: 'そのノードが返した答えは、使えませんでした。',
    notAsked: 'このノードは、まだそのノードに問い合わせていません。',
    unknown: '理由は分かりません。',
  },
  team: {
    applied: (version) => `動いています（#${version}まで反映済み）`,
    notSaid: '動いています（どの変更まで反映したかは、まだ返していません）',
    notStarted: '動いていません: 起動しないか、応答しません',
    notConfigured: 'このノードに置かれていますが、動かす設定がありません',
  },
}
