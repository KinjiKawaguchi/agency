import type { Messages } from '../en'

export const unitPerson: Messages['unitPerson'] = {
  back: (unit) => `‹ ${unit}`,
  notFound: { title: 'このメンバーはいません', text: '組織にこのメンバーがいません。' },
  kinds: { agent: 'エージェント', person: '人' },
  now: {
    title: 'いまやっていること',
    live: 'ライブ',
    unreadable: 'チームは、状態を知らせていません。',
    human: '人の状態は、チームのランタイムが返すときだけ出ます。',
    waiting: {
      title: 'あなた宛てのリクエスト',
      none: 'あなたの返事を待っているリクエストは、ありません。',
      some: (count, perTeam) => `あなたの返事を待っているリクエストが ${count} 件あります（${perTeam.join('、')}）。`,
      team: (team, count) => `${team} ${count} 件`,
      inbox: 'インボックスで見る',
      unread: 'あなたの返事を待っているリクエストは、まだ読めません。',
      partial: (perTeam) => `あなたの返事を待っているリクエスト: ${perTeam.join('、')}。`,
      teamsUnread: (teams) => `${teams.join('、')} は、まだ読めません。そこで待っているリクエストは分かりません。`,
    },
  },
  recent: { title: '最近の動き', empty: '直近 6 時間の動きは、ありません。', noTeam: '所属の単位の下に、動きを知らせるチームがありません。' },
  held: {
    title: '抱えているタスク',
    empty: '作業中、リリース待ち、次にやるタスクは、ありません。',
    noProject: 'プロジェクトなし',
    backlog: (count, team) => ({ link: `${team} のバックログに ${count} 件`, rest: '。' }),
    unnamed: 'どのチームにもこのエージェントの名前がないため、タスクを探せません。',
    unread: (teams) => `${teams.join('、')} は、まだ読めません。そこで抱えているタスクは分かりません。`,
  },
  where: { title: '所属', main: '主務', also: '兼務', head: '責任者' },
}
