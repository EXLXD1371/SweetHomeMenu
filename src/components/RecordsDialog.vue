<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { api, messageOf } from '../api'
import { confirmAction, confirmUnsaved } from '../confirmation'
import { dishes } from '../menu-state'
import type { Dish, MealEntry, MealRecord, RecordExportFormat } from '../models'
import { localDate, matchingDishes, validRecordDate } from '../record-draft'

const emit = defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const date = ref(localDate())
const dates = ref<string[]>([])
const query = ref('')
const entries = ref<(MealEntry & { name: string })[]>([])
const saved = ref<MealRecord[]>([])
const loaded = ref(false)
const busy = ref(false)
const leaving = ref(false)
const error = ref('')
const status = ref('')
const start = ref(date.value)
const end = ref(date.value)
const format = ref<RecordExportFormat>('txt')
const locked = computed(() => busy.value || leaving.value)
const entryIds = (rows: MealEntry[]) => rows.map(({ id, dishId }) => ({ id, dishId }))
const dirty = computed(() => JSON.stringify(entryIds(entries.value)) !== JSON.stringify(entryIds(saved.value)))
const matches = computed(() => matchingDishes(dishes, query.value))
const chosenIds = computed(() => new Set(entries.value.map(e => e.dishId).filter(id => id !== null)))
const duplicateNames = computed(() => {
  const names = new Set<string>(), duplicates = new Set<string>()
  for (const dish of dishes) { if (names.has(dish.name)) duplicates.add(dish.name); names.add(dish.name) }
  return duplicates
})

function accept(rows: MealRecord[]) { saved.value = rows; entries.value = rows.map(row => ({ ...row })) }
async function loadDay(value: string, initial = false) {
  busy.value = true; loaded.value = false; error.value = ''; status.value = ''
  date.value = value; query.value = ''; accept([])
  try {
    const [rows, history] = await Promise.all([api.mealRecords(value, value), initial ? api.mealDates() : Promise.resolve(dates.value)])
    accept(rows); dates.value = history; loaded.value = true
  } catch (e) { error.value = messageOf(e) }
  finally { busy.value = false }
}
onMounted(() => { dialog.value?.showModal(); void loadDay(date.value, true) })

function add(dish: Dish) {
  if (locked.value || !loaded.value || chosenIds.value.has(dish.id)) return
  // Re-adding a removed saved entry keeps the original historical name.
  const previous = saved.value.find(row => row.dishId === dish.id)
  entries.value.push(previous ? { ...previous } : { id: null, dishId: dish.id, name: dish.name })
  status.value = ''
}
async function save(): Promise<boolean> {
  if (busy.value || !loaded.value) return false
  if (!entries.value.length && saved.value.length && !await confirmAction(`清空 ${date.value} 的全部用餐记录？`, { danger: true })) return false
  busy.value = true; error.value = ''; status.value = ''
  try {
    accept(await api.saveMealRecord(date.value, entryIds(entries.value)))
    dates.value = dates.value.filter(day => day !== date.value)
    if (saved.value.length) dates.value.push(date.value)
    dates.value.sort().reverse()
    status.value = saved.value.length ? `${date.value} 的记录已保存。` : `${date.value} 的记录已清空。`
    return true
  } catch (e) { error.value = messageOf(e); return false }
  finally { busy.value = false }
}
async function canLeave(): Promise<boolean> {
  if (locked.value) return false
  if (!dirty.value) return true
  leaving.value = true
  try {
    const answer = await confirmUnsaved()
    if (answer === 'cancel') return false
    if (answer === 'save') return await save()
    accept(saved.value)
    return true
  } finally { leaving.value = false }
}
defineExpose({ canLeave })
async function close() { if (await canLeave()) emit('close') }
async function changeDate(value: string) {
  if (locked.value || value === date.value) return
  if (!validRecordDate(value)) { error.value = '请选择有效日期。'; return }
  if (!await canLeave()) return
  start.value = value; end.value = value
  await loadDay(value)
}
async function dateInput(event: Event) {
  const input = event.target as HTMLInputElement
  const value = input.value
  input.value = date.value
  await changeDate(value)
}
async function historyInput(event: Event) {
  const input = event.target as HTMLSelectElement
  const value = input.value
  input.value = ''
  if (value) await changeDate(value)
}
async function exportFile() {
  if (locked.value) return
  if (!validRecordDate(start.value) || !validRecordDate(end.value) || start.value > end.value) {
    error.value = '请选择有效的起止日期，开始日期不能晚于结束日期。'; return
  }
  if (!await canLeave()) return
  busy.value = true; error.value = ''; status.value = ''
  try {
    const path = await api.exportMealRecords(start.value, end.value, format.value)
    status.value = path ? `记录已导出：${path}` : '已取消导出。'
  } catch (e) { error.value = messageOf(e) }
  finally { busy.value = false }
}
</script>

<template>
  <dialog ref="dialog" class="app-dialog records-dialog" aria-labelledby="records-title" @cancel.prevent="close">
    <header class="editor-header"><div><h2 id="records-title">用餐记录</h2><p>记下每天吃过的菜，留住日常的味道。</p></div><button class="secondary" :disabled="locked" @click="close">关闭</button></header>
    <div class="form-grid record-dates">
      <label>记录日期<input type="date" :value="date" min="0001-01-01" max="9999-12-31" :disabled="locked" @change="dateInput" /></label>
      <label>查看已有记录<select value="" :disabled="locked || !dates.length" @change="historyInput"><option value="">{{ dates.length ? '选择已记录的日期' : '还没有用餐记录' }}</option><option v-for="day in dates" :key="day" :value="day">{{ day }}</option></select></label>
    </div>
    <section aria-labelledby="record-dishes-title">
      <h3 id="record-dishes-title">当天吃了什么 <span class="record-count">{{ entries.length }} 道菜</span></h3>
      <ul v-if="entries.length" class="record-selected">
        <li v-for="(entry, index) in entries" :key="entry.id ?? `new-${entry.dishId}`"><span>{{ entry.name }}<small v-if="entry.dishId === null">菜品已从库中删除，历史记录保留</small></span><button class="text-button" :aria-label="`移除${entry.name}`" :disabled="locked" @click="entries.splice(index, 1); status = ''">移除</button></li>
      </ul>
      <p v-else-if="loaded" class="record-hint">当天还没有记录，从下方选择吃过的菜吧。</p>
      <label for="record-search">添加菜品</label>
      <input id="record-search" v-model="query" type="search" autocomplete="off" placeholder="输入菜名即时匹配，例如：肉" :disabled="locked || !loaded" aria-controls="record-matches" />
      <p class="record-hint" aria-live="polite">{{ matches.length }} 道匹配菜品 · 只能选择菜品库已有菜品</p>
      <div id="record-matches" class="record-matches" aria-label="匹配菜品">
        <button v-for="dish in matches" :key="dish.id" type="button" :disabled="locked || !loaded || chosenIds.has(dish.id)" @click="add(dish)"><span>{{ dish.name }}<small>{{ dish.category || '未分类' }}<template v-if="duplicateNames.has(dish.name)"> · 编号 {{ dish.id }}</template></small></span><span>{{ chosenIds.has(dish.id) ? '已添加' : '＋ 添加' }}</span></button>
        <p v-if="!matches.length" class="record-hint">{{ dishes.length ? '没有匹配的菜品，请换个关键词。' : '菜品库为空，请先在首页新增菜品。' }}</p>
      </div>
      <div class="dialog-actions"><span v-if="dirty" class="record-hint">有未保存的修改</span><button class="primary" :disabled="locked || !loaded || !dirty" @click="save">保存当天记录</button></div>
    </section>
    <section class="record-export" aria-labelledby="record-export-title">
      <h3 id="record-export-title">导出记录</h3><p class="record-hint">包含起止两天；导出单日时选择相同日期。仅导出已保存的记录。</p>
      <div class="form-grid">
        <label>开始日期<input v-model="start" type="date" min="0001-01-01" max="9999-12-31" :disabled="locked" /></label>
        <label>结束日期<input v-model="end" type="date" min="0001-01-01" max="9999-12-31" :disabled="locked" /></label>
        <label>导出格式<select v-model="format" :disabled="locked"><option value="txt">文本 (.txt)</option><option value="markdown">Markdown (.md)</option><option value="csv">CSV (.csv)</option><option value="xlsx">Excel (.xlsx)</option></select></label>
      </div>
      <div class="dialog-actions"><button class="secondary" :disabled="locked" @click="exportFile">选择位置并导出</button></div>
    </section>
    <p v-if="busy" role="status">正在处理，请稍候…</p>
    <p v-if="error" class="editor-error" role="alert">{{ error }}</p>
    <button v-if="!loaded && !busy" class="secondary" @click="loadDay(date, true)">重新加载记录</button>
    <p v-if="status" class="preserve-lines record-status" role="status">{{ status }}</p>
  </dialog>
</template>

<style scoped>
.records-dialog { width: min(820px, calc(100% - 32px)); }
.editor-header p { margin: 8px 0 0; font-size: 14px; color: #687762; }
.record-dates { margin-bottom: 0; }
h3 { font-size: 17px; }
.record-count, .record-hint { color: #687762; font-size: 13px; font-weight: normal; }
.record-count { margin-left: 8px; }
.record-selected { list-style: none; padding: 0; margin: 12px 0 20px; }
.record-selected li { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 9px 12px; background: #edf2e8; border-radius: 8px; margin: 5px 0; overflow-wrap: anywhere; }
.record-selected button { flex-shrink: 0; }
small { display: block; color: #687762; font-size: 12px; margin-top: 4px; }
.record-matches { max-height: 240px; overflow: auto; border: 1px solid var(--line); border-radius: 10px; }
.record-matches button { display: flex; width: 100%; justify-content: space-between; align-items: center; gap: 12px; min-height: 58px; border: 0; border-bottom: 1px solid var(--line); padding: 10px 14px; text-align: left; background: transparent; color: #293b32; }
.record-matches button:hover:not(:disabled) { background: #f1f3e9; }
.record-matches button > span:first-child { overflow-wrap: anywhere; min-width: 0; }
.record-matches button > span:last-child { flex-shrink: 0; color: #61764b; font-size: 13px; }
.record-matches > p { padding: 10px 14px; }
.record-export { border-top: 1px solid var(--line); padding-top: 12px; margin-top: 22px; }
.record-export .form-grid { margin: 12px 0 0; }
.record-status { overflow-wrap: anywhere; }
@media (max-width: 500px) { .record-dates { grid-template-columns: 1fr; gap: 0; } .record-export .form-grid { grid-template-columns: 1fr; gap: 0; } }
</style>
