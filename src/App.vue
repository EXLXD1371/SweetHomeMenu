<script setup lang="ts">
import UiIcon from './components/UiIcon.vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { dishes, ingredients, dishIngredients, categoryRecords, dishGroups, reload, loading, ready, loadError } from './menu-state'
import { api, ApiError, messageOf } from './api'
import { confirmation, confirmAction } from './confirmation'
import type { Dish } from './models'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import ConfirmDialog from './components/ConfirmDialog.vue'
import SettingsDialog from './components/SettingsDialog.vue'
import SummaryDialog from './components/SummaryDialog.vue'
import BackupDialog from './components/BackupDialog.vue'
import RecordsDialog from './components/RecordsDialog.vue'
import { toLinks, validateEdit, type DishEdit } from './edit-draft'
import DishCard from './components/DishCard.vue'
import DishDetail from './components/DishDetail.vue'
import DishEditor from './components/DishEditor.vue'
const editing = ref(false)
const editingDish = ref<Dish | null>(null)
const saving = ref(false)
const saveError = ref('')
const libraryOpen = ref(false)
const summaryOpen = ref(false)
const backupOpen = ref(false)
const recordsOpen = ref(false)
const records = ref<InstanceType<typeof RecordsDialog> | null>(null)
const backup = ref<InstanceType<typeof BackupDialog> | null>(null)
function restored() { selected.value = []; detailId.value = null; window.location.hash = 'main' }
const library = ref<InstanceType<typeof SettingsDialog> | null>(null)
const editor = ref<InstanceType<typeof DishEditor> | null>(null)
function cancelEdit() { editing.value = false; void nextTick(() => document.getElementById('edit-dish-button')?.focus()) }
function startEdit(dish?: Dish) {
  if (!ready.value) return
  editingDish.value = dish || { id: 0, name: '', category: null, categoryId: null, minutes: null, image: null, imageRef: null, palette: null, cooking: 1, preparation: 1, ingredientIds: [] }
  saveError.value = ''; editing.value = true
}
async function saveEdit(draft: DishEdit) {
  if (!editingDish.value || saving.value) return false
  const validation = validateEdit(draft, ingredients.map(i => i.id), draft.fruit)
  if (validation) { saveError.value = validation; return false }
  saving.value = true; saveError.value = ''
  const creating = !editingDish.value.id
  const input = { id: editingDish.value.id || null, name: draft.name, image: draft.image, cooking: draft.cooking, preparation: draft.preparation, minutes: draft.minutes.trim() ? Number(draft.minutes) : null, categoryId: draft.categoryId, fruit: draft.fruit, rows: toLinks(0, draft.rows).map(({ dishId: _, ...row }) => row), allowDuplicate: false }
  try {
    try { await api.saveDish(input) } catch (error) {
      if (!(error instanceof ApiError) || error.code !== 'duplicate_dish') throw error
      if (!await confirmAction(error.message)) return false
      await api.saveDish({ ...input, allowDuplicate: true })
    }
    editing.value = false
    if (creating) { detailId.value = null; window.location.hash = 'main' }
    try { await reload(); notice.value = '菜品已保存。' } catch { notice.value = '菜品已保存，列表刷新失败，请重试加载。' }
    await nextTick(); document.getElementById('edit-dish-button')?.focus({ preventScroll: true })
    return true
  } catch (error) { saveError.value = messageOf(error); return false }
  finally { saving.value = false }
}
async function deleteDish() {
  const dish = editingDish.value
  if (!dish?.id || saving.value || !await confirmAction(`删除「${dish.name}」及其食材关联？食材库条目会保留。`, { danger: true })) return
  saving.value = true; saveError.value = ''
  try {
    await api.deleteDish(dish.id); editing.value = false; selected.value = selected.value.filter(id => id !== dish.id)
    detailId.value = null; window.location.hash = 'main'
    try { await reload(); notice.value = '菜品已删除。' } catch { notice.value = '菜品已删除，列表刷新失败，请重试加载。' }
  } catch (error) { saveError.value = messageOf(error) }
  finally { saving.value = false }
}
const detailId = ref<number | null>(null)
const detailDish = computed(() => dishes.find(dish => dish.id === detailId.value))
let listScroll = 0
let detailTrigger: HTMLElement | null = null
let openedFromList = false
async function syncDetail() {
  if (editing.value) {
    if (!await editor.value?.canLeave()) { window.history.replaceState(null, '', detailId.value ? `#dish/${detailId.value}` : '#main'); return }
    editing.value = false
  }
  const match = window.location.hash.match(/^#dish\/(\d+)$/)
  const previous = detailId.value
  detailId.value = match ? Number(match[1]) : null
  notice.value = ''
  document.title = detailId.value === null ? '家的菜单 · SweetHomeMenu' : `${detailDish.value?.name || '菜品不存在'} · 家的菜单`
  await nextTick()
  if (detailId.value !== null) {
    window.scrollTo(0, 0)
    document.getElementById('detail-title')?.focus({ preventScroll: true })
  } else if (previous !== null) {
    window.scrollTo(0, listScroll)
    if (detailTrigger?.isConnected) detailTrigger.focus({ preventScroll: true })
    else document.getElementById('main')?.focus({ preventScroll: true })
  }
}
function openDetail(id: number) {
  listScroll = window.scrollY
  detailTrigger = document.activeElement instanceof HTMLElement ? document.activeElement : null
  openedFromList = true
  window.location.hash = `dish/${id}`
}
function closeDetail() {
  if (openedFromList) window.history.back()
  else window.location.hash = 'main'
}
const canScrollUp = ref(false)
function updateScrollPosition() {
  canScrollUp.value = window.scrollY > 0
}
function scrollToTop() {
  window.scrollTo(0, 0)
}
let unlistenClose: (() => void) | undefined
onMounted(async () => {
  updateScrollPosition()
  window.addEventListener('scroll', updateScrollPosition, { passive: true })
  window.addEventListener('hashchange', syncDetail)
  try { await reload() } catch { /* Visible connection error and retry entry. */ }
  await syncDetail()
  if (isTauri()) unlistenClose = await getCurrentWindow().onCloseRequested(async event => {
    if (!editing.value && !libraryOpen.value && !backupOpen.value && !recordsOpen.value) return
    event.preventDefault()
    if (editing.value && !await editor.value?.canLeave()) return
    if (libraryOpen.value && !await library.value?.canLeave()) return
    if (backupOpen.value && !backup.value?.canLeave()) return
    if (recordsOpen.value && !await records.value?.canLeave()) return
    await getCurrentWindow().destroy()
  })
})
onUnmounted(() => {
  window.removeEventListener('scroll', updateScrollPosition)
  window.removeEventListener('hashchange', syncDetail)
  unlistenClose?.()
})
async function retryLoad() { try { await reload(); await syncDetail() } catch { /* Error stays visible. */ } }
const query = ref('')
const searchType = ref('name')
const matchMode = ref('all')
const category = ref('全部')
const subcategory = ref<number | null>(null)
const subcategories = computed(() => categoryRecords.filter(c => String(c.groupId) === category.value))
watch(category, () => { subcategory.value = null })
watch(() => categoryRecords.map(c => [c.id,c.groupId]), () => { if (subcategory.value !== null && !subcategories.value.some(c => c.id === subcategory.value)) subcategory.value = null })
const cooking = ref(0)
const preparation = ref(0)
const selected = ref<number[]>([])
const onlySelected = ref(false)
const notice = ref('')
const categories = computed(() => [{ key: '全部', name: '全部' }, ...dishGroups.map(c => ({ key: String(c.id), name: c.name }))])
watch(() => dishes.map(d => d.id), ids => { selected.value = selected.value.filter(id => ids.includes(id)) })
watch(() => dishGroups.map(c => String(c.id)), ids => {
  if (category.value !== '全部' && !ids.includes(category.value)) category.value = '全部'
})
const selectedDishes = computed(() => dishes.filter(d => selected.value.includes(d.id)))
const names = (ids: number[]) => ingredients.filter(i => ids.includes(i.id)).map(i => i.name).join(' · ')
const visible = computed(() => dishes.filter(d => {
  if (onlySelected.value && !selected.value.includes(d.id)) return false
  if (category.value !== '全部' && String(d.groupId) !== category.value) return false
  if (subcategory.value !== null && d.categoryId !== subcategory.value) return false
  if (cooking.value && d.cooking > cooking.value) return false
  if (preparation.value && d.preparation > preparation.value) return false
  const q = query.value.trim().toLocaleLowerCase()
  if (!q) return true
  if (searchType.value === 'name') return d.name.toLocaleLowerCase().includes(q)
  const terms = q.split(/[\s,，、]+/).filter(Boolean)
  const matches = (term: string) => ingredients.some(i => d.ingredientIds.includes(i.id) && [i.name, ...i.aliases].some(n => n.toLocaleLowerCase().includes(term)))
  return matchMode.value === 'all' ? terms.every(matches) : terms.some(matches)
}))
function toggle(id: number) { selected.value = selected.value.includes(id) ? selected.value.filter(v => v !== id) : [...selected.value, id] }
function reset() { query.value = ''; category.value = '全部'; subcategory.value = null; cooking.value = 0; preparation.value = 0; onlySelected.value = false; matchMode.value = 'all' }
</script>
<template>
  <div class="app-shell">
    <header class="site-header"><a class="brand" href="#main"><span class="brand-icon" aria-hidden="true">⌂</span><span>家的菜单<small>SWEET HOME MENU</small></span></a><span class="header-note">把日常，做成喜欢的味道。</span><span class="preview-badge">本地菜单 · 离线保存</span></header>
    <DishEditor v-if="editing && editingDish" ref="editor" :dish="editingDish" :links="dishIngredients.filter(row => row.dishId === editingDish?.id)" :busy="saving" :save-error="saveError" @cancel="cancelEdit" :save-draft="saveEdit" @delete="deleteDish" />
    <SettingsDialog v-if="libraryOpen" ref="library" @close="libraryOpen = false" />
    <SummaryDialog v-if="summaryOpen" :ids="selected" @close="summaryOpen = false" />
    <BackupDialog v-if="backupOpen" ref="backup" @close="backupOpen = false" @restored="restored" />
    <RecordsDialog v-if="recordsOpen" ref="records" @close="recordsOpen = false" />
    <ConfirmDialog v-if="confirmation" />
    <main id="main" tabindex="-1">
      <section v-if="loading || loadError" class="connection-state" role="status"><h2>{{ loading ? '正在读取本地菜单…' : '无法读取菜单' }}</h2><p v-if="loading">首次启动会准备内置菜品和配图，请稍候。</p><p v-if="loadError">{{ loadError }}</p><button v-if="!loading" class="primary" @click="retryLoad">重试加载</button></section>
      <div v-if="ready">
      <DishDetail v-if="detailDish" :key="detailDish.id" :dish="detailDish" :selected="selected.includes(detailDish.id)" :selected-count="selected.length" @back="closeDetail" @toggle="toggle" @edit="startEdit(detailDish)" />
      <section v-else-if="detailId !== null" class="empty-state"><h1 id="detail-title" tabindex="-1">没有找到这道菜</h1><p>这道菜可能已不存在，请返回菜品列表查看。</p><button class="primary" @click="closeDetail">返回菜品</button></section>
      <div v-show="detailId === null">
      <section class="intro"><div><p class="eyebrow">OUR FAMILY COOKBOOK</p><h1>今天，想吃点什么？</h1><p class="subtitle">收藏家的味道，搭配一餐小美好。</p></div><div class="intro-actions"><button class="secondary" @click="recordsOpen = true">记录</button><button class="secondary" @click="backupOpen = true">备份与恢复</button><button class="secondary" @click="libraryOpen = true">设置</button><button class="primary add-button" @click="startEdit()"><UiIcon name="plus" />新增菜品</button></div></section>
      <section class="filter-panel" aria-label="搜索和筛选菜品">
        <div class="search-row"><div class="search-box"><span aria-hidden="true" class="search-symbol">⌕</span><select v-model="searchType" aria-label="搜索方式"><option value="name">菜名</option><option value="ingredient">食材</option></select><input v-model="query" :placeholder="searchType === 'name' ? '找一道想吃的菜…' : '输入食材或别名，多种食材用逗号分隔'" :aria-label="searchType === 'name' ? '搜索菜名' : '搜索食材'" /><button v-if="query" class="clear-search icon-button" aria-label="清空搜索" @click="query = ''"><UiIcon name="close" /></button></div><div class="difficulty"><label>制作<select v-model.number="cooking"><option :value="0">不限难度</option><option v-for="n in 5" :key="n" :value="n">{{ n }} 星及以下</option></select></label><label>备料<select v-model.number="preparation"><option :value="0">不限难度</option><option v-for="n in 5" :key="n" :value="n">{{ n }} 星及以下</option></select></label></div></div>
        <div v-if="searchType === 'ingredient'" class="match-options"><span>多食材匹配</span><label><input v-model="matchMode" type="radio" value="all" /> 包含全部</label><label><input v-model="matchMode" type="radio" value="any" /> 包含任意一种</label></div>
        <div class="category-row"><div class="category-tabs" aria-label="菜品分类"><button v-for="c in categories" :key="c.key" :class="{ active: category === c.key }" :aria-pressed="category === c.key" @click="category = c.key">{{ c.name }}<span v-if="c.key === '全部'">{{ dishes.length }}</span></button></div><button class="text-button reset" @click="reset">重置筛选</button></div>
        <div v-if="subcategory !== null || subcategories.length > 1" class="category-tabs subcategory-tabs" aria-label="子分类筛选"><button :aria-pressed="subcategory === null" :class="{ active: subcategory === null }" @click="subcategory = null">全部子分类</button><button v-for="c in subcategories" :key="c.id" :aria-pressed="subcategory === c.id" :class="{ active: subcategory === c.id }" @click="subcategory = c.id">{{ c.name }}</button></div>
      </section>
      <div class="collection-heading"><h2>{{ onlySelected ? '已选菜品' : '我的菜品' }} <span>{{ visible.length }} 道</span></h2><p>点选右上角 ＋，加入这一餐</p></div>
      <div v-if="visible.length" class="dish-grid"><DishCard v-for="dish in visible" :key="dish.id" :dish="dish" :selected="selected.includes(dish.id)" :ingredient-names="names(dish.ingredientIds)" @toggle="toggle" @detail="openDetail" /></div>
      <section v-else class="empty-state"><span aria-hidden="true">⌕</span><h2>{{ onlySelected && !selected.length ? '还没有选菜' : dishes.length ? '没有找到合口味的结果' : '家的菜单，从第一道菜开始' }}</h2><p>{{ dishes.length ? '试试其他关键词，或清空筛选再看看。' : '添加一道拿手菜，留住熟悉的味道。' }}</p><button class="primary" @click="dishes.length ? reset() : startEdit()">{{ dishes.length ? '清空筛选' : '新增菜品' }}</button></section>
      <p class="collection-footer">一蔬一饭，都是家的味道 <span aria-hidden="true">✳</span></p>
      <section v-if="selected.length" class="selected-list" aria-label="已选菜品"><span>这一餐</span><button v-for="dish in selectedDishes" :key="dish.id" :aria-label="`取消选择${dish.name}`" @click="toggle(dish.id)">{{ dish.name }}<UiIcon name="close" /></button></section>
      </div>
      </div>
    </main>
    <footer v-if="ready && detailId === null" class="selection-bar">
      <button type="button" class="back-to-top" aria-label="回到顶部" title="回到顶部" :disabled="!canScrollUp" @click="scrollToTop"><UiIcon name="up" /></button>
      <div class="selection-inner"><div class="selection-summary"><span class="selection-icon" aria-hidden="true">♧</span><div><strong>已选 <b>{{ selected.length }}</b> 道菜</strong><small>{{ selected.length ? '已选菜品会在切换筛选时保留' : '慢慢挑，选几道喜欢的菜' }}</small></div></div><div class="selection-actions"><button class="text-button" :disabled="!selected.length" @click="selected = []; onlySelected = false">清空</button><button class="secondary" :aria-pressed="onlySelected" @click="onlySelected = !onlySelected">{{ onlySelected ? '查看全部' : '查看已选' }}</button><button class="primary" :disabled="!selected.length" @click="summaryOpen = true">食材清单<UiIcon name="next" /></button></div></div></footer>
    <div v-if="notice" class="notice" role="status"><span>{{ notice }}</span><button class="icon-button" aria-label="关闭提示" @click="notice = ''"><UiIcon name="close" /></button></div>
  </div>
</template>
