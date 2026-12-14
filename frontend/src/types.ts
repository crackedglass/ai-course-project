export interface TaskSpec {
  name: string
  keywords: string
  priority: number
}

export interface Settings {
  role: string
  tasks: TaskSpec[]
  cron: string
  timezone: string
  days: number
  limit: number
  include_unknown: boolean
  prompt: string
}

export interface Card {
  kind: string
  name: string
  description: string
  url: string
  date?: string | null
  date_kind: string
  sources: string[]
  score: number
  reason: string
}

export interface RunRecord {
  id?: number
  trigger: string
  started_at: string
  finished_at?: string | null
  status: string
  collected: number
  cards: Card[]
  text: string
  warnings: string[]
}

export interface AppStateResponse {
  settings: Settings | null
  runs: RunRecord[]
  next_run: string | null
}

export const emptySettings = (): Settings => ({
  role: '',
  tasks: [{ name: '', keywords: '', priority: 10 }],
  cron: '0 9 * * mon',
  timezone: 'Europe/Moscow',
  days: 7,
  limit: 10,
  include_unknown: true,
  prompt: '',
})
