<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue'
import { api, messageOf } from '../api'
import { categoryRecords, ingredients, dishes, dishIngredients, reload } from '../menu-state'
import { confirmAction } from '../confirmation'
import type { Ingredient, IngredientInput, MergePreview } from '../models'
const emit = defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const query = ref('')
const busy = ref(false)
const error = ref('')
const status = ref('')
const mode = ref<'ingredients' | 'categories'>('ingredients')
const empty = (): IngredientInput => ({ id: null, name: '', unit: '', aliases: [], note: null, image: null })
const draft = reactive(empty())
const aliasText = ref('')
const baseline = ref('')
const serialize = () => JSON.stringify([draft, aliasText.value])
baseline.value = serialize()
const dirty = computed(() => serialize() !== baseline.value)
const visible = computed(() => ingredients.filter(i => [i.name, ...i.aliases].some(n => n.toLowerCase().includes(query.value.trim().toLowerCase()))))
const references = computed(() => dishes.filter(d => dishIngredients.some(r => r.dishId === d.id && r.ingredientId === draft.id)))
const mergeTarget = ref<number | null>(null)
const preview = ref<MergePreview | null>(null)
const targets = computed(() => ingredients.filter(i => i.id !== draft.id && i.unit === draft.unit))
const categoryId = ref<number | null>(null)
const categoryName = ref('')
const categoryOriginal = ref('')
const categoryDirty = computed(() => categoryName.value !== categoryOriginal.value)
async function canLeave() { return !busy.value && (!(dirty.value || categoryDirty.value) || await confirmAction('食材库中有未保存的修改，确定放弃吗？')) }
defineExpose({ canLeave })
async function close() { if (await canLeave()) emit('close') }
function beforeUnload(e: BeforeUnloadEvent) { if (dirty.value || categoryDirty.value || busy.value) { e.preventDefault(); e.returnValue = '' } }
onMounted(() => { dialog.value?.showModal(); window.addEventListener('beforeunload', beforeUnload) })
onUnmounted(() => window.removeEventListener('beforeunload', beforeUnload))
async function edit(ingredient?: Ingredient) {
  if (dirty.value && !await confirmAction('放弃当前食材的未保存修改吗？')) return
  Object.assign(draft, ingredient ? { id: ingredient.id, name: ingredient.name, unit: ingredient.unit, aliases: [...ingredient.aliases], note: ingredient.note || null, image: ingredient.imageRef || null } : empty())
  aliasText.value = draft.aliases.join('、'); baseline.value = serialize(); error.value = ''; status.value = ''; preview.value = null; mergeTarget.value = null
}
async function run(work: () => Promise<void>) {
  if (busy.value) return; busy.value = true; error.value = ''; status.value = ''
  try { await work() } catch (e) { error.value = messageOf(e) } finally { busy.value = false }
}
async function refreshAfter(message: string) {
  status.value = message
  try { await reload() } catch { error.value = '修改已保存，但列表刷新失败。关闭后重试加载即可。' }
}
async function saveIngredient() { await run(async () => {
  const id = await api.saveIngredient({ ...draft, aliases: aliasText.value.split(/[,，、\n]/).map(s => s.trim()).filter(Boolean) })
  draft.id = id; baseline.value = serialize(); preview.value = null
  await refreshAfter('食材已保存。')
}) }
async function removeIngredient() {
  if (!draft.id || !await confirmAction(`删除食材「${draft.name}」？`)) return
  await run(async () => { await api.deleteIngredient(draft.id!); Object.assign(draft, empty()); aliasText.value = ''; baseline.value = serialize(); await refreshAfter('食材已删除。') })
}
async function makePreview() {
  if (dirty.value) { error.value = '请先保存当前食材的修改，再预览合并。'; return }
  if (!draft.id || !mergeTarget.value) return
  await run(async () => { preview.value = await api.previewMerge(draft.id!, mergeTarget.value!) })
}
async function merge() {
  if (!preview.value || !await confirmAction(`将「${preview.value.source.name}」合并到「${preview.value.target.name}」并删除来源条目？请确认下方预览。`)) return
  await run(async () => {
    await api.merge(preview.value!); preview.value = null; Object.assign(draft, empty()); aliasText.value = ''; baseline.value = serialize()
    await refreshAfter('食材合并完成。')
  })
}
async function selectCategory(id: number | null, name = '') {
  if (categoryDirty.value && !await confirmAction('放弃当前分类的未保存修改吗？')) return
  categoryId.value = id; categoryName.value = name; categoryOriginal.value = name
}
async function saveCategory() { await run(async () => {
  categoryId.value = await api.saveCategory(categoryId.value, categoryName.value)
  categoryOriginal.value = categoryName.value; await refreshAfter('分类已保存。')
}) }
async function removeCategory() {
  if (!categoryId.value || !await confirmAction(`删除分类「${categoryName.value}」？关联菜品将变为未分类。`)) return
  await run(async () => { await api.deleteCategory(categoryId.value!); categoryId.value = null; categoryName.value = ''; categoryOriginal.value = ''; await refreshAfter('分类已删除。') })
}
async function chooseImage(e: Event) {
  const input = e.target as HTMLInputElement; const file = input.files?.[0]; input.value = ''
  if (!file) return
  if (file.size > 20 * 1024 * 1024) { error.value = '图片不能超过 20 MB。'; return }
  await run(async () => { draft.image = await new Promise<string>((resolve, reject) => { const r = new FileReader(); r.onload = () => resolve(String(r.result)); r.onerror = () => reject(new Error('图片读取失败')); r.readAsDataURL(file) }) })
}
const imagePreview = computed(() => draft.image?.startsWith('data:') ? draft.image : ingredients.find(i => i.id === draft.id)?.image)
</script>
<template>
<dialog ref="dialog" class="app-dialog library-dialog" aria-labelledby="library-title" @cancel.prevent="close">
  <header class="editor-header"><h2 id="library-title">食材与分类</h2><button class="secondary" :disabled="busy" @click="close">关闭</button></header>
  <div class="dialog-tabs"><button class="secondary" :aria-pressed="mode === 'ingredients'" @click="mode = 'ingredients'">食材库</button><button class="secondary" :aria-pressed="mode === 'categories'" @click="mode = 'categories'">分类</button></div>
  <fieldset class="editor-fields" :disabled="busy">
  <div v-show="mode === 'ingredients'" class="library-layout">
    <aside><label>搜索食材或别名<input v-model="query" /></label><button class="secondary" @click="edit()">新增食材</button><div class="library-items"><button v-for="i in visible" :key="i.id" :aria-pressed="draft.id === i.id" @click="edit(i)">{{ i.name }} <small>{{ i.unit }}</small></button><p v-if="!visible.length">没有匹配的食材。</p></div></aside>
    <section><form @submit.prevent="saveIngredient"><div class="form-grid"><label>名称<input v-model="draft.name" required /></label><label>单位<input v-model="draft.unit" :readonly="references.length > 0" required /></label></div><label>别名（用顿号或逗号分隔）<input v-model="aliasText" /></label><label>备注<textarea v-model="draft.note" /></label><div class="image-controls"><img v-if="draft.image && imagePreview" :src="imagePreview" alt="食材图片" /><label class="secondary upload-button">选择图片<input type="file" accept="image/png,image/jpeg,image/gif,image/bmp,image/webp" @change="chooseImage" /></label><button type="button" class="text-button" @click="draft.image = null">移除图片</button></div><div class="dialog-actions"><button type="button" class="text-button danger" :disabled="!draft.id || references.length > 0" @click="removeIngredient">删除</button><button class="primary" type="submit">保存食材</button></div></form>
    <p v-if="references.length" class="editor-help">已被 {{ references.length }} 道菜引用，不能直接删除或修改单位。请在对应菜品中替换食材并重新填写用量，或合并到同单位食材。</p><ul><li v-for="dish in references" :key="dish.id">{{ dish.name }}</li></ul>
    <section v-if="draft.id" class="merge-section"><h3>合并食材</h3><label>目标食材（相同单位）<select v-model="mergeTarget" @change="preview = null"><option :value="null">请选择</option><option v-for="i in targets" :key="i.id" :value="i.id">{{ i.name }}</option></select></label><button class="secondary" :disabled="!mergeTarget" @click="makePreview">预览合并</button>
      <div v-if="preview" class="merge-preview"><p>来源：{{ preview.source.name }} → 目标：{{ preview.target.name }}。目标图片和一般备注保留；来源名称和别名转入目标别名。</p><p>合并后的别名：{{ preview.aliases.join('、') || '无' }}</p><p v-if="!preview.after.length">没有受影响菜品。</p><ul><li v-for="row in preview.after" :key="row.dishId"><strong>{{ preview.dishes.find(d => d.id === row.dishId)?.name }}</strong><p>原记录：{{ preview.before.filter(r => r.dishId === row.dishId).map(r => `${r.ingredientId === preview!.source.id ? preview!.source.name : preview!.target.name} ${r.quantity || '未量化'} ${r.note || ''}（${r.optional ? '可选' : '必需'}）`).join('；') }}</p><p>合并后：{{ row.quantity ? `${row.quantity} ${preview.target.unit}` : '' }} {{ row.note || '' }} · {{ row.optional ? '可选' : '必需' }}</p></li></ul><p>任一原记录为必需，合并后即为必需。</p><button class="primary" @click="merge">确认合并</button></div>
    </section></section>
  </div>
  <div v-show="mode === 'categories'" class="library-layout"><aside><button class="secondary" @click="selectCategory(null)">新增分类</button><div class="library-items"><button v-for="c in categoryRecords" :key="c.id" @click="selectCategory(c.id, c.name)">{{ c.name }}</button></div></aside><form @submit.prevent="saveCategory"><label>分类名称<input v-model="categoryName" required /></label><div class="dialog-actions"><button type="button" class="text-button danger" :disabled="!categoryId" @click="removeCategory">删除分类</button><button type="submit" class="primary">保存分类</button></div></form></div>
  </fieldset>
  <p v-if="error" class="editor-error" role="alert">{{ error }}</p><p v-if="status" role="status">{{ status }}</p><p v-if="busy" role="status">正在处理，请稍候…</p>
</dialog>
</template>
