import type { Messages } from '../en'

export const funding: Messages['funding'] = {
  reachesThreshold: (percent, time) => `${time} に ${percent} の見込み`,
  reachesThresholdTitle: 'このペースでしきい値に届く時刻',
  limitTitle: 'このペースで枠を使い切る時刻',
  expected: (percent) => `リセットまで約 ${percent}`,
  expectedTitle: 'リセットまでの見込み',
  noPace: 'ペースはまだありません',
  noPaceTitle: '読み取りが足りないため、ペースはまだ出せません',
  over: (percent) => `${percent} を超えています`,
  resets: (when) => `リセット ${when}`,
  resetsIn: (when, left) => `リセット ${when}（あと ${left}）`,
  same: (source, node) => `${node} の ${source} と同じ`,
  sameTitle: 'ノードの申告で、確かめられません',
}
