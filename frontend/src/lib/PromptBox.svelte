<script lang="ts">
  import { api } from '../api'
  import type { TaskSpec } from '../types'

  interface Props {
    onApply: (tasks: TaskSpec[], prompt: string) => void
  }

  let { onApply }: Props = $props()

  let prompt = $state('')
  let parsed = $state<TaskSpec[] | null>(null)
  let busy = $state(false)
  let error = $state('')

  async function parse() {
    busy = true
    error = ''
    parsed = null
    try {
      const result = await api.parsePrompt(prompt)
      parsed = result.tasks
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  function apply() {
    if (parsed) onApply(parsed, prompt)
    parsed = null
  }
</script>

<section class="panel subtle">
  <h3>Настройка из промпта (бонус)</h3>
  <p class="muted">Опишите задачи свободным текстом — приложение извлечёт темы и приоритеты. Пример: «Сейчас добавляю интеграционные тесты. В первую очередь ищи инструменты для подготовки тестовых данных. Ниже можно показать что-нибудь для разбора сбоев в CI.»</p>
  <textarea bind:value={prompt} rows="3" maxlength="2000" placeholder="Опишите, чем вы заняты и что искать в первую очередь…"></textarea>
  <div class="row">
    <button type="button" onclick={parse} disabled={busy || !prompt.trim()}>{busy ? 'Разбираем…' : 'Распознать'}</button>
    {#if parsed}
      <button type="button" class="primary" onclick={apply}>Применить к форме ({parsed.length})</button>
    {/if}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#if parsed}
    <ul class="preview">
      {#each parsed as task}
        <li><b>{task.name}</b> — приоритет {task.priority}; слова: {task.keywords.split(', ').slice(0, 5).join(', ')}…</li>
      {/each}
    </ul>
  {/if}
</section>
