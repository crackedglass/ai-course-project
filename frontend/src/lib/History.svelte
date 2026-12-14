<script lang="ts">
  import type { RunRecord } from '../types'

  interface Props {
    runs: RunRecord[]
  }

  let { runs }: Props = $props()

  function fmt(iso: string): string {
    return new Date(iso).toLocaleString('ru-RU', { dateStyle: 'short', timeStyle: 'medium' })
  }
</script>

<section class="panel">
  <h2>История запусков</h2>
  {#if runs.length === 0}
    <p class="muted">Запусков пока не было.</p>
  {:else}
    <table>
      <thead>
        <tr><th>Начало</th><th>Запуск</th><th>Статус</th><th>Собрано</th><th>Предупреждения</th></tr>
      </thead>
      <tbody>
        {#each runs as run (run.id ?? run.started_at)}
          <tr>
            <td>{fmt(run.started_at)}</td>
            <td>{run.trigger === 'manual' ? 'Вручную' : 'По расписанию'}</td>
            <td><span class="badge {run.status}">{run.status}</span></td>
            <td>{run.collected}</td>
            <td class="delivery">{run.warnings.length || '—'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>
