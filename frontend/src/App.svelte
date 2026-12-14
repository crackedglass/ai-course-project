<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from './api'
  import { emptySettings, type AppStateResponse, type Settings } from './types'
  import SettingsForm from './lib/SettingsForm.svelte'
  import Dashboard from './lib/Dashboard.svelte'

  let state = $state<AppStateResponse | null>(null)
  let loading = $state(true)
  let error = $state('')
  let editing = $state(false)

  async function refresh() {
    state = await api.state()
  }

  onMount(async () => {
    try {
      await refresh()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  })

  async function handleSaved() {
    await refresh()
    editing = false
  }
</script>

<main>
  <header>
    <h1>Дайджест MCP и Skills</h1>
    {#if state?.settings}
      <nav>
        <button type="button" class="link" onclick={() => (editing = !editing)}>
          {editing ? '← К дайджесту' : 'Настройки'}
        </button>
      </nav>
    {/if}
  </header>

  {#if loading}
    <p class="muted">Загрузка…</p>
  {:else if error}
    <p class="error">Не удалось связаться с бэкендом: {error}</p>
  {:else if state}
    {#if !state.settings || editing}
      <SettingsForm initial={state.settings ?? emptySettings()} onSaved={handleSaved} />
    {:else}
      <Dashboard settings={state.settings} runs={state.runs} nextRun={state.next_run} {refresh} onEdit={() => (editing = true)} />
    {/if}
  {/if}
</main>
