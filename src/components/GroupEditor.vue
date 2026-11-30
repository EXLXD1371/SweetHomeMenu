<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { Entity } from '../models'
import { api, messageOf } from '../api'
import { dishGroups, reload } from '../menu-state'
import { confirmUnsaved } from '../confirmation'
const props = defineProps<{ entity: Entity; id: number | null; name: string; groupId?: number }>()
const emit = defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement | null>(null), name = ref(props.name), groupId = ref(props.groupId ?? null), busy = ref(false), error = ref('')
const dirty = computed(() => name.value !== props.name || groupId.value !== (props.groupId ?? null))
const kind = computed(() => props.entity === 'category' ? '子分类' : props.entity === 'dish_group' ? '大组' : '食材组')
async function save() {
  if (busy.value) return false
  if (props.entity === 'category' && !groupId.value) { error.value = '请选择大组。'; return false }
  busy.value = true; error.value = ''
  try { if (props.entity === 'category') await api.saveSubcategory(props.id, name.value, groupId.value!); else await api.saveGroup(props.entity, props.id, name.value); await reload(); emit('close'); return true } catch (e) { error.value = messageOf(e); return false } finally { busy.value = false }
}
async function canLeave() { if (busy.value) return false; if (!dirty.value) return true; const answer = await confirmUnsaved(); return answer === 'save' ? await save() : answer === 'discard' }
async function close() { if (await canLeave()) emit('close') }
onMounted(() => dialog.value?.showModal())
defineExpose({ canLeave })
</script>
<template><dialog ref="dialog" class="app-dialog group-editor" aria-labelledby="group-editor-title" @cancel.prevent="close"><h2 id="group-editor-title">{{ id ? '编辑' : '新增' }}{{ kind }}</h2><form @submit.prevent="save"><fieldset class="editor-fields" :disabled="busy"><label v-if="entity === 'category'">所属大组<select v-model="groupId" required :disabled="id !== null"><option :value="null">请选择大组</option><option v-for="g in dishGroups" :key="g.id" :value="g.id">{{ g.name }}</option></select></label><label>{{ kind }}名称<input v-model="name" required autofocus /></label><p v-if="error" class="editor-error" role="alert">{{ error }}</p><div class="dialog-actions"><button class="secondary" type="button" @click="close">取消</button><button class="primary" type="submit">保存</button></div></fieldset></form></dialog></template>
