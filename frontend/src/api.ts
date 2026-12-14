import type { AppStateResponse, RunRecord, Settings, TaskSpec } from './types'

async function unwrap<T>(response: Response): Promise<T> {
  if (!response.ok) {
    const body = await response.json().catch(() => ({ error: response.statusText }))
    throw new Error(body.error ?? `HTTP ${response.status}`)
  }
  return response.json() as Promise<T>
}

const post = (url: string, body?: unknown) =>
  fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })

export const api = {
  state: (): Promise<AppStateResponse> => fetch('/api/state').then((r) => unwrap(r)),
  saveSettings: (settings: Settings): Promise<Settings> =>
    fetch('/api/settings', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(settings),
    }).then((r) => unwrap(r)),
  run: (): Promise<RunRecord> => post('/api/run').then((r) => unwrap(r)),
  parsePrompt: (prompt: string): Promise<{ tasks: TaskSpec[] }> =>
    post('/api/prompt', { prompt }).then((r) => unwrap(r)),
}
