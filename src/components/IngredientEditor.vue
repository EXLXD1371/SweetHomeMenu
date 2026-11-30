<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import type { Ingredient, IngredientInput, MergePreview } from '../models'
import { api, messageOf } from '../api'
import { ingredients, ingredientGroups, dishes, dishIngredients, categoryPath, reload } from '../menu-state'
import { confirmAction, confirmUnsaved } from '../confirmation'
import { useMenuImage } from '../use-menu-image'
const props = defineProps<{ ingredient?: Ingredient; groupId?: number | null; quick?: boolean }>()
const emit = defineEmits<{ close: []; saved: [id: number]; editDish: [id: number] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const draft = reactive<IngredientInput>({ id: props.ingredient?.id ?? null, name: props.ingredient?.name ?? '', unit: props.ingredient?.unit ?? '', aliases: props.ingredient?.aliases ?? [], groupId: props.ingredient?.groupId ?? props.groupId ?? null, note: props.ingredient?.note ?? null, image: props.ingredient?.imageRef ?? null })
const aliases = ref(draft.aliases.join('、'))
const serialize = () => JSON.stringify([draft, aliases.value])
const baseline = ref(serialize())
const dirty = computed(() => baseline.value !== serialize())
const busy = ref(false), error = ref('')
const references = computed(() => dishIngredients.filter(r => r.ingredientId === draft.id).map(r => ({ ...r, dish: dishes.find(d => d.id === r.dishId)! })))
const image = useMenuImage(() => draft.image)
const target = ref<number | null>(null), preview = ref<MergePreview | null>(null)
const targets = computed(() => ingredients.filter(i => i.id !== draft.id && i.unit === draft.unit))
const existingDetail = ref<number | null>(null)
const conflicts = computed(() => {
  const fold = (value: string) => value.trim().replace(/[A-Z]/g, c => c.toLowerCase())
  const names = [draft.name, ...aliases.value.split(/[,，、\n]/)].map(fold).filter(Boolean)
  return ingredients.filter(i => i.id !== draft.id && [i.name, ...i.aliases].some(n => names.includes(fold(n))))
})
watch(serialize, () => { preview.value = null })
async function save() {
  if (busy.value) return false
  if (conflicts.value.length) { error.value = '名称或别名与已有食材重复，请查看下方条目并调整。'; return false }
  busy.value = true; error.value = ''
  try {
    const id = await api.saveIngredient({ ...draft, aliases: aliases.value.split(/[,，、\n]/).map(v => v.trim()).filter(Boolean) })
    draft.id = id; baseline.value = serialize()
    try { await reload() } catch { error.value = '食材已保存，列表刷新失败。请关闭后重试加载。'; return false }
    emit('saved', id); return true
  } catch (e) { error.value = messageOf(e); return false } finally { busy.value = false }
}
async function canLeave() {
  if (busy.value) return false
  if (!dirty.value) return true
  const answer = await confirmUnsaved()
  if (answer === 'discard') { const [saved, savedAliases] = JSON.parse(baseline.value); Object.assign(draft, saved); aliases.value = savedAliases }
  return answer === 'save' ? await save() : answer === 'discard'
}
async function close() { if (await canLeave()) emit('close') }
async function submit() { if (await save()) emit('close') }
async function editDish(id: number) { if (await canLeave()) emit('editDish', id) }
async function mergePreview() {
  if (dirty.value) { error.value = '请先保存当前食材修改，再预览合并。'; return }
  if (!draft.id || !target.value || busy.value) return
  busy.value = true; error.value = ''
  try { preview.value = await api.previewMerge(draft.id, target.value) } catch (e) { error.value = messageOf(e) } finally { busy.value = false }
}
async function merge() {
  if (!preview.value || !await confirmAction(`将「${draft.name}」并入「${preview.value.target.name}」并删除来源条目？请核对受影响菜品。`, { danger: true })) return
  busy.value = true; error.value = ''
  try { await api.merge(preview.value); baseline.value = serialize(); await reload(); emit('close') } catch (e) { error.value = messageOf(e); preview.value = null } finally { busy.value = false }
}
async function chooseImage(e: Event) {
  const input = e.target as HTMLInputElement, file = input.files?.[0]; input.value = ''
  if (!file) return
  if (file.size > 20 * 1024 * 1024) { error.value = '图片不能超过 20 MB。'; return }
  busy.value = true
  try { draft.image = await new Promise<string>((resolve,reject) => { const reader = new FileReader(); reader.onload = () => resolve(String(reader.result)); reader.onerror = () => reject(new Error('无法读取图片')); reader.readAsDataURL(file) }) } catch (e) { error.value = messageOf(e) } finally { busy.value = false }
}
function beforeUnload(e: BeforeUnloadEvent) { if (dirty.value || busy.value) { e.preventDefault(); e.returnValue = '' } }
onMounted(() => { dialog.value?.showModal(); window.addEventListener('beforeunload', beforeUnload) })
onUnmounted(() => window.removeEventListener('beforeunload', beforeUnload))
defineExpose({ canLeave })
</script>
<template>
  <dialog ref="dialog" class="app-dialog ingredient-editor" aria-labelledby="ingredient-editor-title" @cancel.prevent="close">
    <header class="editor-header"><h2 id="ingredient-editor-title">{{ draft.id ? '编辑食材' : '新增食材' }}</h2><button class="secondary" :disabled="busy" @click="close">关闭</button></header>
    <form @submit.prevent="submit"><fieldset class="editor-fields" :disabled="busy">
      <div class="form-grid"><label>名称<input v-model="draft.name" required autofocus /></label><label>单位<input v-model="draft.unit" required :readonly="references.length > 0" /></label></div>
      <label>食材组<select v-model="draft.groupId"><option :value="null">未分组</option><option v-for="g in ingredientGroups" :key="g.id" :value="g.id">{{ g.name }}</option></select></label>
      <label>别名（用顿号或逗号分隔）<input v-model="aliases" /></label><label>备注<textarea v-model="draft.note" /></label>
      <aside v-if="conflicts.length" class="ingredient-conflicts"><p>以下食材已使用这个名称或别名：</p><div v-for="i in conflicts" :key="i.id"><button type="button" class="text-button" :aria-expanded="existingDetail === i.id" @click="existingDetail = existingDetail === i.id ? null : i.id">查看已有食材：{{ i.name }}</button><p v-if="existingDetail === i.id">单位：{{ i.unit }} · 分组：{{ ingredientGroups.find(g => g.id === i.groupId)?.name || '未分组' }}<br />别名：{{ i.aliases.join('、') || '无' }}<br />引用菜品：{{ dishIngredients.filter(r => r.ingredientId === i.id).map(r => dishes.find(d => d.id === r.dishId)?.name).filter(Boolean).join('、') || '无' }}</p></div></aside>
      <div class="image-controls"><img v-if="image" :src="image" alt="食材图片" /><label class="secondary upload-button">选择图片<input type="file" accept="image/png,image/jpeg,image/webp,image/gif,image/bmp" @change="chooseImage" /></label><button type="button" class="text-button" @click="draft.image = null">移除图片</button></div>
      <p v-if="references.length" class="editor-help">已被 {{ references.length }} 道菜引用，单位不可直接修改。可从下方菜品替换食材，或合并到同单位食材。</p>
      <div class="dialog-actions"><button type="button" class="secondary" @click="close">取消</button><button class="primary" type="submit">保存食材</button></div>
    </fieldset></form>
    <section v-if="draft.id && !quick" class="merge-section"><h3>引用菜品 · {{ references.length }} 道</h3><p v-if="!references.length">尚未被菜品引用。</p><ul class="reference-list"><li v-for="r in references" :key="r.dishId"><button class="text-button" :disabled="busy" @click="editDish(r.dishId)">{{ r.dish.name }}</button><small>{{ categoryPath(r.dish.categoryId) }}</small><span>{{ r.quantity ? `${r.quantity} ${draft.unit}` : r.note || '用量未指定' }} {{ r.quantity ? r.note : '' }} · {{ r.optional ? '可选' : '必需' }}</span></li></ul>
      <h3>合并重复食材</h3><label>保留的目标食材（同单位）<select v-model="target" :disabled="busy" @change="preview = null"><option :value="null">请选择</option><option v-for="i in targets" :key="i.id" :value="i.id">{{ i.name }}</option></select></label><button class="secondary" :disabled="busy || !target" @click="mergePreview">预览合并</button>
      <div v-if="preview" class="merge-preview"><p>保留目标图片、备注和分组；来源名称、别名并入目标。任一原记录为必需时，合并结果为必需。</p><p>合并后别名：{{ preview.aliases.join('、') || '无' }}</p><ul><li v-for="row in preview.after" :key="row.dishId"><strong>{{ preview.dishes.find(d => d.id === row.dishId)?.name }}</strong><p>原记录：{{ preview.before.filter(r => r.dishId === row.dishId).map(r => `${r.ingredientId === preview!.source.id ? preview!.source.name : preview!.target.name} ${r.quantity || '未量化'} ${r.note || ''}（${r.optional ? '可选' : '必需'}）`).join('；') }}</p><p>合并后：{{ row.quantity || '未量化' }} {{ preview.target.unit }} {{ row.note }} · {{ row.optional ? '可选' : '必需' }}</p></li></ul><button class="primary danger" :disabled="busy" @click="merge">确认合并</button></div>
    </section><p v-if="error" class="editor-error" role="alert">{{ error }}</p><p v-if="busy" role="status">正在保存，请稍候…</p>
  </dialog>
</template>
