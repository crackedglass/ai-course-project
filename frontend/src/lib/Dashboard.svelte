<script lang="ts">
  import { api } from '../api'
  import type { RunRecord, Settings } from '../types'
  import History from './History.svelte'

  interface Props {
    settings: Settings
    runs: RunRecord[]
    nextRun: string | null
    refresh: () => Promise<void>
    onEdit: () => void
  }

  let { settings, runs, nextRun, refresh, onEdit }: Props = $props()

  let running = $state(false)
  let runError = $state('')

  const latest = $derived(runs.length > 0 ? runs[0] : null)

  function fmtDate(iso: string): string {
    return new Date(iso).toLocaleString('ru-RU', { dateStyle: 'medium', timeStyle: 'short' })
  }

  function fmtDay(iso: string): string {
    return new Date(iso).toLocaleDateString('ru-RU', { dateStyle: 'medium' })
  }

  async function runNow() {
    running = true
    runError = ''
    try {
      await api.run()
      await refresh()
    } catch (e) {
      runError = e instanceof Error ? e.message : String(e)
    } finally {
      running = false
    }
  }
</script>

<section class="panel">
  <div class="row spread">
    <div>
      <p class="muted">Роль: <b>{settings.role}</b></p>
      <p class="muted">
        Расписание: <code>{settings.cron}</code> ({settings.timezone}) ·
        период {settings.days} дн. · лимит {settings.limit}
        {#if nextRun}<span> · следующий запуск: {fmtDate(nextRun)}</span>{/if}
      </p>
    </div>
    <div class="row">
      <button type="button" class="link" onclick={onEdit}>Настройки</button>
      <button type="button" class="primary" onclick={runNow} disabled={running}>{running ? 'Собираем…' : 'Запустить сейчас'}</button>
    </div>
  </div>

  {#if runError}<p class="error">{runError}</p>{/if}

  {#if latest}
    <p class="muted">
      Последний сбор: {fmtDate(latest.started_at)} ·
      {latest.trigger === 'manual' ? 'вручную' : 'по расписанию'} ·
      собрано {latest.collected} · статус <span class="badge {latest.status}">{latest.status}</span>
    </p>

    {#if latest.cards.length === 0}
      <p class="empty">За этот период подходящих обновлений нет.</p>
    {:else}
      <ul class="cards">
        {#each latest.cards as card (card.url)}
          <li class="card">
            <span class="badge {card.kind === 'MCP' ? 'mcp' : 'skill'}">{card.kind}</span>
            <a href={card.url} target="_blank" rel="noreferrer"><b>{card.name}</b></a>
            <span class="muted">
              {#if card.date}· {fmtDay(card.date)}{:else}· дата неизвестна{/if}
            </span>
            <p class="reason">{card.reason}</p>
          </li>
        {/each}
      </ul>
    {/if}

    {#if latest.warnings.length > 0}
      <details class="warnings">
        <summary>Предупреждения сбора ({latest.warnings.length})</summary>
        <ul>
          {#each latest.warnings as warning}
            <li class="muted">{warning}</li>
          {/each}
        </ul>
      </details>
    {/if}
  {:else}
    <p class="empty">Сбор ещё не запускался — нажмите «Запустить сейчас».</p>
  {/if}
</section>

<History {runs} />
