<script setup lang="ts">
import UiIcon from './components/UiIcon.vue'
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { ingredients } from './demo'
import { dishes, dishIngredients } from './preview-state'
import { toLinks, validateEdit, type DishEdit } from './edit-draft'
import DishCard from './components/DishCard.vue'
import DishDetail from './components/DishDetail.vue'
import DishEditor from './components/DishEditor.vue'
const editing = ref(false)
const editor = ref<InstanceType<typeof DishEditor> | null>(null)
function cancelEdit() { editing.value = false; void nextTick(() => document.getElementById('edit-dish-button')?.focus()) }
function saveEdit(draft: DishEdit) {
  const dish = detailDish.value
  if (!dish || validateEdit(draft, ingredients.map(i => i.id))) return
  const links = toLinks(dish.id, draft.rows)
  Object.assign(dish, { image: draft.image, palette: draft.palette, cooking: draft.cooking, preparation: draft.preparation, ingredientIds: links.map(row => row.ingredientId) })
  dishIngredients.splice(0, dishIngredients.length, ...dishIngredients.filter(row => row.dishId !== dish.id), ...links)
  editing.value = false
  notice.value = '修改已保存到本次预览，刷新后将恢复示例数据。'
  void nextTick(() => document.getElementById('edit-dish-button')?.focus({ preventScroll: true }))
}
const detailId = ref<number | null>(null)
const detailDish = computed(() => dishes.find(dish => dish.id === detailId.value))
let listScroll = 0
let detailTrigger: HTMLElement | null = null
let openedFromList = false
async function syncDetail() {
  if (editing.value) {
    if (!editor.value?.canLeave()) { window.history.replaceState(null, '', `#dish/${detailId.value}`); return }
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
onMounted(() => { window.addEventListener('hashchange', syncDetail); void syncDetail() })
onUnmounted(() => window.removeEventListener('hashchange', syncDetail))
const query = ref('')
const searchType = ref('name')
const matchMode = ref('all')
const category = ref('全部')
const cooking = ref(0)
const preparation = ref(0)
const selected = ref<number[]>([])
const onlySelected = ref(false)
const notice = ref('')
const categories = ['全部', '荤菜', '素菜', '汤', '主食', '未分类']
const selectedDishes = computed(() => dishes.filter(d => selected.value.includes(d.id)))
const names = (ids: number[]) => ingredients.filter(i => ids.includes(i.id)).map(i => i.name).join(' · ')
const visible = computed(() => dishes.filter(d => {
  if (onlySelected.value && !selected.value.includes(d.id)) return false
  if (category.value !== '全部' && (d.category || '未分类') !== category.value) return false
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
function reset() { query.value = ''; category.value = '全部'; cooking.value = 0; preparation.value = 0; onlySelected.value = false; matchMode.value = 'all' }
function pending(feature: string) { notice.value = `${feature}暂未开放，当前可浏览、筛选和选择菜品。` }
</script>
<template>
  <div class="app-shell">
    <header class="site-header"><a class="brand" href="#main"><span class="brand-icon" aria-hidden="true">⌂</span><span>家的菜单<small>SWEET HOME MENU</small></span></a><span class="header-note">把日常，做成喜欢的味道。</span><span class="preview-badge">设计预览 · 示例菜品</span></header>
    <DishEditor v-if="editing && detailDish" ref="editor" :dish="detailDish" :links="dishIngredients.filter(row => row.dishId === detailDish?.id)" @cancel="cancelEdit" @save="saveEdit" />
    <main id="main" tabindex="-1">
      <DishDetail v-if="detailDish" :key="detailDish.id" :dish="detailDish" :selected="selected.includes(detailDish.id)" :selected-count="selected.length" @back="closeDetail" @toggle="toggle" @edit="editing = true" />
      <section v-else-if="detailId !== null" class="empty-state"><h1 id="detail-title" tabindex="-1">没有找到这道菜</h1><p>这道菜可能已不存在，请返回菜品列表查看。</p><button class="primary" @click="closeDetail">返回菜品</button></section>
      <div v-show="detailId === null">
      <section class="intro"><div><p class="eyebrow">OUR FAMILY COOKBOOK</p><h1>今天，想吃点什么？</h1><p class="subtitle">收藏家的味道，搭配一餐小美好。</p></div><button class="primary add-button" @click="pending('新增菜品')"><UiIcon name="plus" />新增菜品</button></section>
      <section class="filter-panel" aria-label="搜索和筛选菜品">
        <div class="search-row"><div class="search-box"><span aria-hidden="true" class="search-symbol">⌕</span><select v-model="searchType" aria-label="搜索方式"><option value="name">菜名</option><option value="ingredient">食材</option></select><input v-model="query" :placeholder="searchType === 'name' ? '找一道想吃的菜…' : '输入食材或别名，多种食材用逗号分隔'" :aria-label="searchType === 'name' ? '搜索菜名' : '搜索食材'" /><button v-if="query" class="clear-search icon-button" aria-label="清空搜索" @click="query = ''"><UiIcon name="close" /></button></div><div class="difficulty"><label>制作<select v-model.number="cooking"><option :value="0">不限难度</option><option v-for="n in 5" :key="n" :value="n">{{ n }} 星及以下</option></select></label><label>备料<select v-model.number="preparation"><option :value="0">不限难度</option><option v-for="n in 5" :key="n" :value="n">{{ n }} 星及以下</option></select></label></div></div>
        <div v-if="searchType === 'ingredient'" class="match-options"><span>多食材匹配</span><label><input v-model="matchMode" type="radio" value="all" /> 包含全部</label><label><input v-model="matchMode" type="radio" value="any" /> 包含任意一种</label></div>
        <div class="category-row"><div class="category-tabs" aria-label="菜品分类"><button v-for="c in categories" :key="c" :class="{ active: category === c }" :aria-pressed="category === c" @click="category = c">{{ c }}<span v-if="c === '全部'">{{ dishes.length }}</span></button></div><button class="text-button reset" @click="reset">重置筛选</button></div>
      </section>
      <div class="collection-heading"><h2>{{ onlySelected ? '已选菜品' : '我的菜品' }} <span>{{ visible.length }} 道</span></h2><p>点选右上角 ＋，加入这一餐</p></div>
      <div v-if="visible.length" class="dish-grid"><DishCard v-for="dish in visible" :key="dish.id" :dish="dish" :selected="selected.includes(dish.id)" :ingredient-names="names(dish.ingredientIds)" @toggle="toggle" @detail="openDetail" /></div>
      <section v-else class="empty-state"><span aria-hidden="true">⌕</span><h2>{{ onlySelected && !selected.length ? '还没有选菜' : dishes.length ? '没有找到合口味的结果' : '家的菜单，从第一道菜开始' }}</h2><p>{{ dishes.length ? '试试其他关键词，或清空筛选再看看。' : '添加一道拿手菜，留住熟悉的味道。' }}</p><button class="primary" @click="dishes.length ? reset() : pending('新增菜品')">{{ dishes.length ? '清空筛选' : '新增菜品' }}</button></section>
      <p class="collection-footer">一蔬一饭，都是家的味道 <span aria-hidden="true">✳</span></p>
      <section v-if="selected.length" class="selected-list" aria-label="已选菜品"><span>这一餐</span><button v-for="dish in selectedDishes" :key="dish.id" :aria-label="`取消选择${dish.name}`" @click="toggle(dish.id)">{{ dish.name }}<UiIcon name="close" /></button></section>
      </div>
    </main>
    <footer v-if="detailId === null" class="selection-bar"><div class="selection-inner"><div class="selection-summary"><span class="selection-icon" aria-hidden="true">♧</span><div><strong>已选 <b>{{ selected.length }}</b> 道菜</strong><small>{{ selected.length ? '已选菜品会在切换筛选时保留' : '慢慢挑，选几道喜欢的菜' }}</small></div></div><div class="selection-actions"><button class="text-button" :disabled="!selected.length" @click="selected = []; onlySelected = false">清空</button><button class="secondary" :aria-pressed="onlySelected" @click="onlySelected = !onlySelected">{{ onlySelected ? '查看全部' : '查看已选' }}</button><button class="primary" :disabled="!selected.length" @click="pending('食材清单')">食材清单<UiIcon name="next" /></button></div></div></footer>
    <div v-if="notice" class="notice" role="status"><span>{{ notice }}</span><button class="icon-button" aria-label="关闭提示" @click="notice = ''"><UiIcon name="close" /></button></div>
  </div>
</template>
