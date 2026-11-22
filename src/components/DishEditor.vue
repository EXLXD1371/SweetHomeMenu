<script setup lang="ts">
import UiIcon from './UiIcon.vue'
import { computed, nextTick, onMounted, onUnmounted, reactive, ref } from 'vue'
import type { Dish, DishIngredient } from '../models'
import { ingredients, categoryRecords, isFruitCategory } from '../menu-state'
import { confirmAction } from '../confirmation'
import LibraryDialog from './LibraryDialog.vue'
import { validateEdit, type DishEdit } from '../edit-draft'
import DishArt from './DishArt.vue'
import { useMenuImage } from '../use-menu-image'

const props = defineProps<{ dish: Dish; links: DishIngredient[]; busy: boolean; saveError: string }>()
const emit = defineEmits<{ cancel: []; save: [draft: DishEdit]; delete: [] }>()
const libraryOpen = ref(false)
const library = ref<InstanceType<typeof LibraryDialog> | null>(null)
const dialog = ref<HTMLDialogElement | null>(null)
const errorBox = ref<HTMLParagraphElement | null>(null)
const draft = reactive<DishEdit>({ name: props.dish.name, categoryId: props.dish.categoryId ?? null, minutes: props.dish.minutes?.toString() || '', image: props.dish.imageRef ?? props.dish.image, palette: props.dish.palette, cooking: props.dish.cooking, preparation: props.dish.preparation, rows: props.links.map((row, key) => ({ key, ingredientId: row.ingredientId, quantity: row.quantity || '', note: row.note || '', optional: row.optional })) })
const previewImage = useMenuImage(() => draft.image)
let nextKey = draft.rows.length
const original = JSON.stringify(draft)
const dirty = computed(() => JSON.stringify(draft) !== original)
const error = ref('')
const loadingImage = ref(false)
const previewFailed = ref(false)
let imageRequest = 0
const available = computed(() => ingredients.filter(i => !draft.rows.some(row => row.ingredientId === i.id)))
const unit = (id: number) => ingredients.find(i => i.id === id)?.unit || ''
async function canLeave() {
  if (props.busy) return false
  if (libraryOpen.value) { if (!await library.value?.canLeave()) return false; libraryOpen.value = false }
  return (!dirty.value && !loadingImage.value) || await confirmAction('有尚未保存的修改，确定放弃吗？')
}
defineExpose({ canLeave })
async function cancel() { if (await canLeave()) emit('cancel') }
function beforeUnload(event: BeforeUnloadEvent) { if (dirty.value || loadingImage.value) { event.preventDefault(); event.returnValue = '' } }
onMounted(() => { dialog.value?.showModal(); window.addEventListener('beforeunload', beforeUnload) })
onUnmounted(() => { imageRequest++; window.removeEventListener('beforeunload', beforeUnload) })
function addRow() {
  const ingredient = available.value[0]
  if (ingredient) draft.rows.push({ key: nextKey++, ingredientId: ingredient.id, quantity: '', note: '', optional: false })
}
function replaceIngredient(key: number) {
  const row = draft.rows.find(row => row.key === key)
  if (row) { row.quantity = ''; row.note = '' }
}
async function report(message: string) { error.value = message; await nextTick(); errorBox.value?.focus() }
function removeImage() { imageRequest++; loadingImage.value = false; draft.image = null; draft.palette = null; previewFailed.value = false; error.value = '' }
async function chooseImage(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  const request = ++imageRequest
  loadingImage.value = false
  if (!['image/png', 'image/jpeg', 'image/gif', 'image/bmp', 'image/webp'].includes(file.type)) { void report('请选择 PNG、JPEG、GIF、BMP 或 WebP 图片。'); return }
  if (file.size > 20 * 1024 * 1024) { void report('图片不能超过 20 MB。'); return }
  loadingImage.value = true
  error.value = ''
  try {
    const url = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => resolve(String(reader.result))
      reader.onerror = () => reject(new Error('读取失败'))
      reader.readAsDataURL(file)
    })
    await new Promise<void>((resolve, reject) => { const image = new Image(); image.onload = () => resolve(); image.onerror = () => reject(new Error('无效图片')); image.src = url })
    if (request === imageRequest) { draft.image = url; draft.palette = null; previewFailed.value = false }
  } catch { if (request === imageRequest) void report('无法读取这张图片，请选择其他图片。原图片已保留。') }
  finally { if (request === imageRequest) loadingImage.value = false }
}
function save() {
  if (loadingImage.value || props.busy) return
  const message = validateEdit(draft, ingredients.map(i => i.id), isFruitCategory(draft.categoryId))
  if (message) { void report(message); return }
  emit('save', { ...draft, rows: isFruitCategory(draft.categoryId) ? [] : draft.rows.map(row => ({ ...row })) })
}
</script>

<template>
  <dialog ref="dialog" class="dish-editor" aria-labelledby="editor-title" @cancel.prevent="cancel">
    <form novalidate @submit.prevent="save"><fieldset class="editor-fields" :disabled="busy">
      <header class="editor-header"><div><p class="eyebrow">MAKE IT YOUR OWN</p><h2 id="editor-title">{{ dish.id ? `修改 · ${dish.name}` : '新增菜品' }}</h2></div><button type="button" class="icon-button" aria-label="关闭修改界面" @click="cancel"><UiIcon name="close" /></button></header>
      <div class="form-grid">
        <label>分类
          <select v-model="draft.categoryId" required autofocus @change="error = ''">
            <option :value="null" disabled hidden>请选择分类</option>
            <option v-for="category in categoryRecords" :key="category.id" :value="category.id">{{ category.name }}</option>
          </select>
        </label>
      </div>
      <Transition name="editor-reveal">
        <div v-if="draft.categoryId !== null" class="editor-details">
          <div class="form-grid">
            <label>菜名<input v-model="draft.name" required /></label>
            <label>预计耗时（分钟）<input v-model="draft.minutes" inputmode="numeric" placeholder="可留空" /></label>
          </div>
          <div class="editor-top">
            <section aria-labelledby="edit-image-title"><h3 id="edit-image-title">菜品图片</h3><div class="editor-image"><img v-if="previewImage && !previewFailed" :src="previewImage" :alt="dish.name" @error="previewFailed = true" /><DishArt v-else :palette="previewFailed ? null : draft.palette" /></div><div class="editor-image-actions"><label class="secondary upload-button">{{ loadingImage ? '读取中…' : '更换图片' }}<input type="file" accept="image/png,image/jpeg,image/gif,image/bmp,image/webp" aria-label="更换菜品图片" @change="chooseImage" /></label><button type="button" class="text-button" @click="removeImage">移除图片</button></div><p class="editor-help">PNG、JPEG、GIF、BMP、WebP，最大 20 MB。</p></section>
            <section class="editor-ratings" aria-label="难度设置"><fieldset v-for="rating in ([{ key: 'cooking', name: '制作难度', hint: '操作技巧与制作过程的难易程度' }, { key: 'preparation', name: '备料难度（食材复杂度）', hint: '采购食材和预处理的难易程度' }] as const)" :key="rating.key"><legend>{{ rating.name }}</legend><p class="editor-help">{{ rating.hint }}</p><div class="rating-inputs"><label v-for="n in 5" :key="n" :class="{ filled: n <= draft[rating.key] }"><input v-model.number="draft[rating.key]" type="radio" :name="rating.key" :value="n" :aria-label="`${rating.name} ${n} 星`" /><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m12 3 2.78 5.63L21 9.54l-4.5 4.39 1.06 6.2L12 17.2l-5.56 2.93 1.06-6.2L3 9.54l6.22-.91Z" /></svg></label><span>{{ draft[rating.key] }} / 5</span></div></fieldset><p class="editor-help">1 星最简单，5 星最难。</p></section>
          </div>
          <section v-if="!isFruitCategory(draft.categoryId)" class="editor-ingredients" aria-labelledby="edit-ingredients-title"><div class="detail-section-heading"><h3 id="edit-ingredients-title">食材与用量</h3><button type="button" class="secondary" :disabled="!available.length" @click="addRow"><UiIcon name="plus" />添加食材</button></div><p class="editor-help">从食材库选择，单位自动读取。更换食材后请重新填写用量；数量可留空。</p>
            <div v-for="(row, index) in draft.rows" :key="row.key" class="edit-ingredient-row">
              <label>食材<select v-model.number="row.ingredientId" :aria-label="`第 ${index + 1} 行食材`" @change="replaceIngredient(row.key)"><option v-for="ingredient in ingredients" :key="ingredient.id" :value="ingredient.id" :disabled="draft.rows.some(other => other.key !== row.key && other.ingredientId === ingredient.id)">{{ ingredient.name }}</option></select></label>
              <label>数量 <span v-if="unit(row.ingredientId)">（{{ unit(row.ingredientId) }}）</span><input v-model="row.quantity" inputmode="decimal" :aria-label="`第 ${index + 1} 行数量`" placeholder="未指定" maxlength="32" /></label>
              <label>用量备注<input v-model="row.note" :aria-label="`第 ${index + 1} 行用量备注`" placeholder="如：适量、少许" /></label>
              <label class="optional-input"><input v-model="row.optional" type="checkbox" :aria-label="`第 ${index + 1} 行为可选食材`" />可选</label>
              <button type="button" class="text-button remove-ingredient" :aria-label="`移除第 ${index + 1} 行食材`" @click="draft.rows.splice(index, 1)">移除</button>
            </div>
            <p v-if="!draft.rows.length" class="editor-help">还没有食材，请至少添加一种。</p><button type="button" class="text-button" @click="libraryOpen = true">找不到食材？新增或维护食材库</button>
          </section>
          <p v-if="error || saveError" ref="errorBox" class="editor-error" role="alert" tabindex="-1">{{ saveError || error }}</p>
          <footer class="editor-footer"><button v-if="dish.id" type="button" class="primary danger" @click="$emit('delete')">删除菜品</button><span>{{ dirty ? '有未保存的修改' : '修改后点击保存' }}</span><button type="button" class="secondary" @click="cancel">取消</button><button type="submit" class="primary" :disabled="loadingImage || busy">{{ busy ? '保存中…' : '保存修改' }}</button></footer>
        </div>
      </Transition>
      </fieldset>
    </form>
  </dialog>
  <LibraryDialog v-if="libraryOpen" ref="library" @close="libraryOpen = false" />
</template>
