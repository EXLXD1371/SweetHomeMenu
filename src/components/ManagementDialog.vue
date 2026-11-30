<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { ManagementOperation, ManagementPreview } from '../models'
import { api, messageOf } from '../api'
import { categoryRecords, categoryPath, dishGroups, ingredientGroups, reload } from '../menu-state'
const props = defineProps<{ operation: ManagementOperation }>()
const emit = defineEmits<{ close: []; changed: [] }>()
const dialog = ref<HTMLDialogElement | null>(null), target = ref<number | null>(props.operation.targetId)
const mergeMatching = ref(false), busy = ref(false), error = ref(''), preview = ref<ManagementPreview | null>(null)
const title = computed(() => ({ move: '移动', delete: '删除', merge: '合并', reorder: '排序' }[props.operation.action]))
const hasTarget = computed(() => props.operation.action !== 'delete' || !['dish','ingredient'].includes(props.operation.entity))
const allowEmpty = computed(() => props.operation.action === 'delete' || (props.operation.entity === 'ingredient' && props.operation.action === 'move'))
const targetKind = computed(() => props.operation.entity === 'dish' ? 'category' : props.operation.entity === 'ingredient' ? 'ingredient_group' : props.operation.entity === 'category' && props.operation.action === 'move' ? 'dish_group' : props.operation.entity)
const options = computed(() => {
  const list = targetKind.value === 'category' ? dishGroups.flatMap(g => categoryRecords.filter(c => c.groupId === g.id).map(c => ({ id: c.id, name: categoryPath(c.id) }))) : targetKind.value === 'dish_group' ? dishGroups : ingredientGroups
  return list.filter(x => targetKind.value !== props.operation.entity || !props.operation.ids.includes(x.id))
})
watch([target, mergeMatching], () => { preview.value = null; error.value = '' })
async function inspect() {
  if (hasTarget.value && !allowEmpty.value && target.value === null) { error.value = '请选择目标。'; return }
  busy.value = true; error.value = ''
  try { preview.value = await api.previewManagement({ ...props.operation, targetId: target.value, mergeMatching: mergeMatching.value }) } catch (e) { error.value = messageOf(e) } finally { busy.value = false }
}
async function execute() {
  if (!preview.value || busy.value) return
  busy.value = true; error.value = ''
  try { await api.executeManagement(preview.value); preview.value = null; await reload(); emit('changed'); emit('close') } catch (e) { error.value = messageOf(e); preview.value = null } finally { busy.value = false }
}
function canLeave() { return !busy.value }
onMounted(() => dialog.value?.showModal())
defineExpose({ canLeave })
</script>
<template><dialog ref="dialog" class="app-dialog management-dialog" aria-labelledby="management-title" @cancel.prevent="canLeave() && emit('close')"><header class="editor-header"><h2 id="management-title">{{ title }} · {{ operation.ids.length }} 项</h2><button class="secondary" :disabled="busy" @click="emit('close')">取消</button></header>
  <p v-if="operation.entity.endsWith('group') || operation.entity === 'category'" class="editor-help">组内菜品或食材会保留。请选择去向并核对影响预览。</p>
  <label v-if="hasTarget">目标位置<select v-model="target" :disabled="busy"><option :value="null">{{ allowEmpty ? '保留成员，移至未分类／未分组' : '请选择目标' }}</option><option v-for="item in options" :key="item.id" :value="item.id">{{ item.name }}</option></select></label>
  <label v-if="operation.entity === 'dish_group' && target !== null" class="check-label"><input v-model="mergeMatching" type="checkbox" :disabled="busy" />合并目标大组内的同名子分类（菜品分别保留）</label>
  <div v-if="preview" class="merge-preview"><h3>请核对以下变化</h3><ul class="operation-lines"><li v-for="(line,index) in preview.lines" :key="index">{{ line }}</li></ul></div>
  <p v-if="error" class="editor-error" role="alert">{{ error }}</p><div class="dialog-actions"><button class="secondary" :disabled="busy" @click="inspect">{{ preview ? '重新预览' : '预览影响' }}</button><button v-if="preview" class="primary" :class="{ danger: operation.action === 'delete' }" :disabled="busy" @click="execute">确认{{ title }}</button></div>
</dialog></template>
