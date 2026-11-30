<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { categoryRecords, categoryPath, dishGroups, ingredientGroups, ingredients, dishes, dishIngredients, reload } from '../menu-state'
import type { Dish, Entity, Ingredient, ManagementOperation } from '../models'
import { api, ApiError, messageOf } from '../api'
import { confirmAction } from '../confirmation'
import { toLinks, type DishEdit } from '../edit-draft'
import IngredientEditor from './IngredientEditor.vue'
import DishEditor from './DishEditor.vue'
import GroupEditor from './GroupEditor.vue'
import ManagementDialog from './ManagementDialog.vue'
const emit = defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const tab = ref<'ingredients' | 'categories'>('ingredients'), mobilePage = ref(false)
const query = ref(''), groupFilter = ref<number | 'all' | 'none'>('all'), referenceFilter = ref('all'), page = ref(0)
const selected = ref<number[]>([]), expandedGroups = ref<number[]>([]), expandedCategories = ref<number[]>([])
const busy = ref(false), error = ref(''), status = ref(''), showGroups = ref(false)
const ingredientEdit = ref<{ item?: Ingredient; groupId: number | null } | null>(null), ingredientEditor = ref<InstanceType<typeof IngredientEditor> | null>(null)
const groupEdit = ref<{ entity: Entity; id: number | null; name: string; groupId?: number } | null>(null), groupEditor = ref<InstanceType<typeof GroupEditor> | null>(null)
const operation = ref<ManagementOperation | null>(null), management = ref<InstanceType<typeof ManagementDialog> | null>(null)
const dishEdit = ref<Dish | null>(null), dishEditor = ref<InstanceType<typeof DishEditor> | null>(null), savingDish = ref(false), dishError = ref('')
const references = computed(() => { const counts = new Map<number, number>(); for (const r of dishIngredients) counts.set(r.ingredientId, (counts.get(r.ingredientId) ?? 0) + 1); return counts })
const matching = (value: string) => value.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())
const visibleIngredients = computed(() => ingredients.filter(i =>
  (groupFilter.value === 'all' || (groupFilter.value === 'none' ? !i.groupId : i.groupId === groupFilter.value)) &&
  (referenceFilter.value === 'all' || (referenceFilter.value === 'used' ? (references.value.get(i.id) ?? 0) > 0 : !references.value.get(i.id))) &&
  [i.name, ...i.aliases].some(matching)))
const pages = computed(() => Math.max(1, Math.ceil(visibleIngredients.value.length / 40)))
const pageItems = computed(() => visibleIngredients.value.slice(page.value * 40, page.value * 40 + 40))
watch([query, groupFilter, referenceFilter, tab], () => { if (selected.value.length) status.value = '筛选已变化，管理勾选已清空。'; selected.value = []; page.value = 0 })
watch(page, () => { selected.value = [] })
watch(pages, n => { if (page.value >= n) page.value = n - 1 })
watch(() => ingredientGroups.map(g => g.id), ids => { if (typeof groupFilter.value === 'number' && !ids.includes(groupFilter.value)) groupFilter.value = 'all' })
const tree = computed(() => [...dishGroups, { id: -1, name: '未分类', position: 0, fruitDefault: false }].map(group => {
  const children = group.id === -1 ? [{ id: -1, name: '未分类', groupId: -1, position: 0 }] : categoryRecords.filter(c => c.groupId === group.id)
  const categories = children.map(category => {
    const all = dishes.filter(d => category.id === -1 ? !d.categoryId : d.categoryId === category.id)
    const whole = matching(group.name) || matching(category.name)
    return { ...category, all, matches: whole ? all : all.filter(d => matching(d.name)), whole }
  }).filter(c => !query.value.trim() || c.whole || c.matches.length)
  return { ...group, categories, total: dishes.filter(d => group.id === -1 ? !d.categoryId : d.groupId === group.id).length }
}).filter(g => !query.value.trim() || matching(g.name) || g.categories.length))
const searchDishCount = computed(() => tree.value.reduce((sum,g) => sum + g.categories.reduce((n,c) => n + c.matches.length, 0), 0))
function toggle(values: number[], id: number) { return values.includes(id) ? values.filter(x => x !== id) : [...values, id] }
function check(id: number) { selected.value = toggle(selected.value, id) }
function manage(entity: Entity, action: ManagementOperation['action'], ids: number[]) { error.value = ''; operation.value = { entity, action, ids: [...ids], targetId: null } }
function newIngredient(item?: Ingredient) { ingredientEdit.value = { item, groupId: typeof groupFilter.value === 'number' ? groupFilter.value : null } }
function editGroup(entity: Entity, id: number | null = null, name = '', groupId?: number) { groupEdit.value = { entity, id, name, groupId } }
function newDish(categoryId: number) { dishError.value = ''; dishEdit.value = { id: 0, name: '', category: categoryPath(categoryId), categoryId, minutes: null, image: null, palette: null, cooking: 1, preparation: 1, ingredientIds: [] } }
function editDish(id: number) { const dish = dishes.find(d => d.id === id); if (dish) { dishError.value = ''; dishEdit.value = dish } }
async function saveDish(draft: DishEdit) {
  if (!dishEdit.value || savingDish.value) return false
  savingDish.value = true; dishError.value = ''
  const input = { id: dishEdit.value.id || null, name: draft.name, fruit: draft.fruit, categoryId: draft.categoryId, image: draft.image, cooking: draft.cooking, preparation: draft.preparation, minutes: draft.minutes.trim() ? Number(draft.minutes) : null, rows: toLinks(0, draft.rows).map(({ dishId: _, ...r }) => r), allowDuplicate: false }
  try {
    try { await api.saveDish(input) } catch (e) { if (!(e instanceof ApiError) || e.code !== 'duplicate_dish') throw e; if (!await confirmAction(e.message)) return false; await api.saveDish({ ...input, allowDuplicate: true }) }
    dishEdit.value = null
    try { await reload(); status.value = '菜品已保存。' } catch { error.value = '菜品已保存，列表刷新失败，请重试加载。' }
    return true
  } catch (e) { dishError.value = messageOf(e); return false } finally { savingDish.value = false }
}
async function deleteDish() {
  if (!dishEdit.value?.id || !await confirmAction(`删除「${dishEdit.value.name}」？食材库条目保留。`, { danger: true })) return
  savingDish.value = true
  try { await api.deleteDish(dishEdit.value.id); dishEdit.value = null; await reload(); status.value = '菜品已删除。' } catch (e) { dishError.value = messageOf(e) } finally { savingDish.value = false }
}
async function reorder(entity: Entity, id: number, step: number, parent?: number) {
  const peers = entity === 'dish_group' ? dishGroups : entity === 'ingredient_group' ? ingredientGroups : categoryRecords.filter(c => c.groupId === parent)
  const ids = peers.map(g => g.id), at = ids.indexOf(id), other = at + step
  if (other < 0 || other >= ids.length) return
  ;[ids[at], ids[other]] = [ids[other]!, ids[at]!]
  busy.value = true; error.value = ''
  try { const preview = await api.previewManagement({ entity, action: 'reorder', ids, targetId: null }); await api.executeManagement(preview); await reload(); status.value = '排列顺序已保存。' } catch (e) { error.value = messageOf(e) } finally { busy.value = false }
}
async function canLeave() {
  if (busy.value || savingDish.value) return false
  if (dishEdit.value && !await dishEditor.value?.canLeave()) return false
  if (ingredientEdit.value && !await ingredientEditor.value?.canLeave()) return false
  if (groupEdit.value && !await groupEditor.value?.canLeave()) return false
  return !operation.value || !!management.value?.canLeave()
}
async function close() { if (await canLeave()) emit('close') }
function changeTab(value: 'ingredients' | 'categories') { tab.value = value; query.value = ''; mobilePage.value = true; error.value = '' }
function changed() { selected.value = []; status.value = '修改已保存。' }
onMounted(() => dialog.value?.showModal())
defineExpose({ canLeave })
</script>
<template>
<dialog ref="dialog" class="app-dialog settings-dialog" :class="{ 'mobile-page': mobilePage }" aria-labelledby="settings-title" @cancel.prevent="close">
  <header class="settings-header"><button v-if="mobilePage" class="text-button settings-back" @click="mobilePage = false">‹ 返回</button><h2 id="settings-title">设置</h2><button class="secondary" :disabled="busy || savingDish" @click="close">关闭</button></header>
  <div class="settings-body"><nav class="settings-nav" aria-label="设置页面"><p>内容管理</p><button :aria-current="tab === 'ingredients' ? 'page' : undefined" @click="changeTab('ingredients')"><span aria-hidden="true">♧</span> 食材管理<small>{{ ingredients.length }}</small></button><button :aria-current="tab === 'categories' ? 'page' : undefined" @click="changeTab('categories')"><span aria-hidden="true">▤</span> 菜品分类<small>{{ dishes.length }}</small></button><p class="settings-nav-note">家的菜单<br />让每种味道都有自己的位置。</p></nav>
  <section class="settings-content"><fieldset class="editor-fields" :disabled="busy"><div class="settings-heading"><div><p class="eyebrow">{{ tab === 'ingredients' ? 'INGREDIENT LIBRARY' : 'MENU COLLECTIONS' }}</p><h2>{{ tab === 'ingredients' ? '食材管理' : '菜品分类' }}</h2><p>{{ tab === 'ingredients' ? '维护名称、单位与分组，查看食材被哪些菜品使用。' : '按大组和子分类整理菜品，展开即可编辑或移动。' }}</p></div><button class="primary" @click="tab === 'ingredients' ? newIngredient() : editGroup('dish_group')">＋ {{ tab === 'ingredients' ? '新增食材' : '新增大组' }}</button></div>
  <label class="settings-search"><span class="sr-only">{{ tab === 'ingredients' ? '搜索食材或别名' : '搜索大组、子分类或菜名' }}</span><input v-model="query" type="search" :placeholder="tab === 'ingredients' ? '搜索食材名称或别名…' : '搜索大组、子分类或菜名…'" /></label>
  <p v-if="error" class="editor-error" role="alert">{{ error }}</p><p v-if="status" class="settings-status" role="status">{{ status }}</p>
  <template v-if="tab === 'ingredients'"><div class="settings-filters"><label>食材组<select v-model="groupFilter"><option value="all">全部食材</option><option value="none">未分组</option><option v-for="g in ingredientGroups" :key="g.id" :value="g.id">{{ g.name }}</option></select></label><label>引用情况<select v-model="referenceFilter"><option value="all">全部</option><option value="used">已被引用</option><option value="unused">未被引用</option></select></label><button class="secondary" :aria-expanded="showGroups" @click="showGroups = !showGroups">管理食材组</button><button v-if="groupFilter !== 'all'" class="text-button" @click="groupFilter = 'all'">搜索全部食材</button></div>
  <section v-if="showGroups" class="group-manager"><div class="group-manager-heading"><h3>食材组</h3><button class="secondary" @click="editGroup('ingredient_group')">＋ 新增组</button></div><div v-for="(g,index) in ingredientGroups" :key="g.id" class="managed-group"><strong>{{ g.name }} <small>{{ ingredients.filter(i => i.groupId === g.id).length }} 种</small></strong><div class="row-actions"><button :disabled="index === 0" :aria-label="`上移${g.name}`" @click="reorder('ingredient_group',g.id,-1)">↑</button><button :disabled="index === ingredientGroups.length - 1" :aria-label="`下移${g.name}`" @click="reorder('ingredient_group',g.id,1)">↓</button><button @click="editGroup('ingredient_group',g.id,g.name)">改名</button><button @click="manage('ingredient_group','merge',[g.id])">合并</button><button class="danger" @click="manage('ingredient_group','delete',[g.id])">删除组</button></div></div></section>
  <div class="settings-list-heading"><span>匹配 {{ visibleIngredients.length }} / {{ ingredients.length }} 种食材</span><div v-if="selected.length" class="row-actions"><strong>已勾选 {{ selected.length }} 项</strong><button @click="manage('ingredient','move',selected)">移动到组</button><button class="danger" @click="manage('ingredient','delete',selected)">删除食材</button><button @click="selected = []">取消勾选</button></div></div>
  <div class="settings-table-wrap"><table class="settings-table"><thead><tr><th><input type="checkbox" aria-label="选择当前页食材" :checked="!!pageItems.length && pageItems.every(i => selected.includes(i.id))" @change="selected = pageItems.every(i => selected.includes(i.id)) ? [] : pageItems.map(i => i.id)" /></th><th>食材 / 别名</th><th>单位</th><th>食材组</th><th>引用</th><th>操作</th></tr></thead><tbody><tr v-for="i in pageItems" :key="i.id"><td><input type="checkbox" :aria-label="`管理${i.name}`" :checked="selected.includes(i.id)" @change="check(i.id)" /></td><td><button class="name-button" @click="newIngredient(i)">{{ i.name }}</button><small>{{ i.aliases.join('、') || '—' }}</small></td><td>{{ i.unit }}</td><td>{{ ingredientGroups.find(g => g.id === i.groupId)?.name || '未分组' }}</td><td><button class="text-button" @click="newIngredient(i)">{{ references.get(i.id) || 0 }} 道菜</button></td><td><div class="row-actions"><button @click="newIngredient(i)">编辑</button><button @click="manage('ingredient','move',[i.id])">移动</button><button class="danger" @click="manage('ingredient','delete',[i.id])">删除</button></div></td></tr></tbody></table></div>
  <p v-if="!visibleIngredients.length" class="settings-empty">没有匹配的食材。可以清空筛选，或新增食材。</p><div class="settings-pagination"><span>每页 40 项 · 第 {{ page + 1 }} / {{ pages }} 页</span><button class="secondary" :disabled="page === 0" @click="page--">上一页</button><button class="secondary" :disabled="page + 1 >= pages" @click="page++">下一页</button></div></template>
  <template v-else><div class="settings-list-heading"><span>{{ query ? `匹配 ${searchDishCount} / ` : '共 ' }}{{ dishes.length }} 道菜</span><div v-if="selected.length" class="row-actions"><strong>已勾选 {{ selected.length }} 道</strong><button @click="manage('dish','move',selected)">移动菜品</button><button class="danger" @click="manage('dish','delete',selected)">删除菜品</button><button @click="selected = []">取消勾选</button></div></div>
  <section v-for="g in tree" :key="g.id" class="category-group"><div class="category-group-heading"><button class="tree-toggle" :aria-expanded="!!query || expandedGroups.includes(g.id)" @click="expandedGroups = toggle(expandedGroups,g.id)"><span aria-hidden="true">{{ query || expandedGroups.includes(g.id) ? '▾' : '▸' }}</span><strong>{{ g.name }}</strong><small>{{ g.total }} 道</small></button><div v-if="g.id !== -1" class="row-actions"><button @click="editGroup('category',null,'',g.id)">＋ 子分类</button><button @click="editGroup('dish_group',g.id,g.name)">改名</button><button :disabled="dishGroups[0]?.id === g.id" :aria-label="`上移大组${g.name}`" @click="reorder('dish_group',g.id,-1)">↑</button><button :disabled="dishGroups[dishGroups.length - 1]?.id === g.id" :aria-label="`下移大组${g.name}`" @click="reorder('dish_group',g.id,1)">↓</button><button @click="manage('dish_group','merge',[g.id])">合并</button><button class="danger" @click="manage('dish_group','delete',[g.id])">删除</button></div></div>
    <div v-if="query || expandedGroups.includes(g.id)" class="category-children"><p v-if="!g.categories.length" class="settings-empty">暂无子分类，先添加一个子分类。</p><div v-for="c in g.categories" :key="c.id" class="subcategory"><div class="subcategory-heading"><button class="tree-toggle" :aria-expanded="!!query || expandedCategories.includes(c.id)" @click="expandedCategories = toggle(expandedCategories,c.id)"><span aria-hidden="true">{{ query || expandedCategories.includes(c.id) ? '▾' : '▸' }}</span>{{ c.name }}<small>{{ query ? `${c.matches.length} / ` : '' }}{{ c.all.length }} 道</small></button><div class="row-actions"><button v-if="c.matches.length" @click="selected = [...new Set([...selected,...c.matches.map(d => d.id)])]">勾选{{ query ? '匹配' : '组内' }}菜品</button><template v-if="c.id !== -1"><button @click="newDish(c.id)">＋ 菜品</button><button @click="editGroup('category',c.id,c.name,g.id)">改名</button><button :disabled="categoryRecords.filter(x => x.groupId === g.id)[0]?.id === c.id" :aria-label="`上移子分类${c.name}`" @click="reorder('category',c.id,-1,g.id)">↑</button><button :disabled="categoryRecords.filter(x => x.groupId === g.id).at(-1)?.id === c.id" :aria-label="`下移子分类${c.name}`" @click="reorder('category',c.id,1,g.id)">↓</button><button @click="manage('category','move',[c.id])">移组</button><button @click="manage('category','merge',[c.id])">合并</button><button class="danger" @click="manage('category','delete',[c.id])">删除</button></template></div></div>
    <div v-if="query || expandedCategories.includes(c.id)" class="category-dishes"><p v-if="!c.matches.length" class="settings-empty">这个子分类还没有菜品。</p><div v-for="d in c.matches" :key="d.id" class="managed-dish"><input type="checkbox" :aria-label="`管理${d.name}`" :checked="selected.includes(d.id)" @change="check(d.id)" /><div class="managed-dish-name"><button class="name-button" @click="editDish(d.id)">{{ d.name }}</button><small>{{ d.fruit ? '水果条目' : d.ingredientIds.slice(0,3).map(id => ingredients.find(i => i.id === id)?.name).filter(Boolean).join(' · ') }}</small></div><div class="row-actions"><button @click="editDish(d.id)">编辑</button><button @click="manage('dish','move',[d.id])">移动</button><button class="danger" @click="manage('dish','delete',[d.id])">删除</button></div></div></div></div></div>
  </section><p v-if="!tree.length" class="settings-empty">没有匹配的分类或菜品。</p></template>
  </fieldset></section></div>
  <IngredientEditor v-if="ingredientEdit" ref="ingredientEditor" :ingredient="ingredientEdit.item" :group-id="ingredientEdit.groupId" @close="ingredientEdit = null" @saved="status = '食材已保存。'" @edit-dish="editDish" />
  <GroupEditor v-if="groupEdit" ref="groupEditor" v-bind="groupEdit" @close="groupEdit = null" />
  <ManagementDialog v-if="operation" ref="management" :operation="operation" @close="operation = null" @changed="changed" />
  <DishEditor v-if="dishEdit" ref="dishEditor" :dish="dishEdit" :links="dishIngredients.filter(r => r.dishId === dishEdit?.id)" :busy="savingDish" :save-error="dishError" @cancel="dishEdit = null" :save-draft="saveDish" @delete="deleteDish" />
</dialog>
</template>
