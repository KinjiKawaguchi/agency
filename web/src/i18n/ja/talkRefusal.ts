// What the line under a message of the owner's says when the team's node refused it. The words are AgencyWeb's (refusal-2211/words.txt); the lines are never the node's sentence.
import type { Messages } from '../en'

export const talkRefusal: Messages['talkRefusal'] = {
  undelivered: '届いていないメッセージがあります',
  notSent: '送れませんでした',
  messageNotAllowed: 'このホームノードでは許可されていません。',
  teamGone: 'このチームは、もう組織にありません。',
  lead: '届きませんでした。',
  lines: {
    agentGone: 'このエージェントは、もう組織にいません。',
    custody: 'このブラウザの鍵は、このチームが受け付ける場所にありません。',
    expired: 'エージェントが受け取る前に、期限が切れました。',
    takesNone: 'このチームは、いま、メッセージを受け付けていません。',
    ownerOnly: 'このチームのエージェントに書けるのは、既定の回答者だけです。',
    noAgent: 'このエージェントは、いま、メッセージを受け付けていません。',
    runtime: 'チームのランタイムが受け付けませんでした。',
    node: 'チームのノードが受け付けませんでした。',
  },
  runtimeBecause: (reason) => `チームのランタイムが受け付けませんでした（${reason}）。`,
  runtimeReasons: {
    signature: '署名が合いません',
    device: '署名に使うブラウザとアプリが、登録と合いません',
    definition: 'チームの定義と合いません',
    malformed: 'メッセージの形が正しくありません',
  },
  howToFix: '直し方',
  writeAgain: '書き直す',
  seeAgents: '話せるエージェントを見る',
  custodySheet: {
    title: 'このブラウザでは、エージェントに書けません',
    why: 'このチームがメッセージを受け取るのは、鍵をハードウェアに置いた iPhone や Mac のアプリからだけです。ブラウザの鍵は、このチームの設定では受け付けません。',
    keep: 'このブラウザの登録を解除する必要はありません。ほかの操作は、これまでどおりです。',
  },
}
