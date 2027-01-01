// The line about the nodes that have not taken the organization's newest changes, and the list behind it.
import type { Messages } from '../en'

export const nodesBehind: Messages['nodesBehind'] = {
  one: (node, since) => `組織の変更の反映が、${node}で${since}から遅れています`,
  oneNoTime: (node) => `組織の変更の反映が、${node}で遅れています`,
  many: (count) => `組織の変更の反映が、${count} ノードで遅れています`,
  since: (when) => `${when}から`,
  why: (held, newest) => `変更履歴の#${held}までが反映されています。最新は#${newest}です。`,
  untilOne: '反映されるまで、このノードのチームは、前のメンバーと権限で動きます。',
  until: '反映されるまで、これらのノードのチームは、前のメンバーと権限で動きます。',
  about: '反映状況の詳細',
}
