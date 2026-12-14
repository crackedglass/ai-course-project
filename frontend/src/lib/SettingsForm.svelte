<script lang="ts">
  import { api } from '../api'
  import type { Settings, TaskSpec } from '../types'
  import PromptBox from './PromptBox.svelte'

  interface Props {
    initial: Settings
    onSaved: () => void | Promise<void>
  }

  let { initial, onSaved }: Props = $props()

  let form = $state<Settings>(structuredClone(initial))
  let saving = $state(false)
  let error = $state('')

  function addTask() {
    form.tasks.push({ name: '', keywords: '', priority: 5 })
  }

  function removeTask(index: number) {
    form.tasks.splice(index, 1)
  }

  function applyTasks(tasks: TaskSpec[], prompt: string) {
    form.tasks = tasks.map((task) => ({ ...task }))
    form.prompt = prompt
    error = ''
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    saving = true
    error = ''
    try {
      await api.saveSettings($state.snapshot(form))
      await onSaved()
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }
</script>

<section class="panel">
  <h2>{initial.role ? 'Настройки' : 'Первый запуск'}</h2>
  <p class="muted">Укажите роль, задачи с приоритетами и расписание — дайджест соберётся по кнопке и по расписанию.</p>

  <form onsubmit={save}>
    <label>
      Роль
      <input type="text" bind:value={form.role} placeholder="Например: разработчик, добавляющий интеграционные тесты" maxlength="120" required />
    </label>

    <fieldset>
      <legend>Задачи и приоритеты (1–10, выше — важнее)</legend>
      {#each form.tasks as task, index}
        <div class="task-row">
          <input type="text" bind:value={task.name} placeholder="Задача, например «Подготовка тестовых данных»" maxlength="150" required />
          <input type="text" bind:value={task.keywords} placeholder="Ключевые слова через запятую" maxlength="500" required />
          <input type="number" bind:value={task.priority} min="1" max="10" required />
          <button type="button" class="danger" onclick={() => removeTask(index)} disabled={form.tasks.length <= 1}>✕</button>
        </div>
      {/each}
      <button type="button" onclick={addTask} disabled={form.tasks.length >= 20}>+ Задача</button>
    </fieldset>

    <div class="grid">
      <label>
        Cron-расписание
        <input type="text" bind:value={form.cron} placeholder="0 9 * * mon" required />
        <small class="muted">5 полей; для проверки возьмите «* * * * *» (раз в минуту)</small>
      </label>
      <label>
        Таймзона (IANA)
        <input type="text" bind:value={form.timezone} placeholder="Europe/Moscow" required />
      </label>
      <label>
        Период свежести, дней
        <input type="number" bind:value={form.days} min="1" max="365" required />
      </label>
      <label>
        Максимум карточек
        <input type="number" bind:value={form.limit} min="1" max="30" required />
      </label>
    </div>

    <label class="inline">
      <input type="checkbox" bind:checked={form.include_unknown} />
      Показывать находки с неизвестной датой
    </label>

    <PromptBox onApply={applyTasks} />

    {#if error}<p class="error">{error}</p>{/if}
    <button type="submit" class="primary" disabled={saving}>{saving ? 'Сохраняем…' : 'Сохранить настройки'}</button>
  </form>
</section>
