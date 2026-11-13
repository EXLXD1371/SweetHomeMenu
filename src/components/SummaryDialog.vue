<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, messageOf } from '../api'
import { invoke } from '@tauri-apps/api/core'
const props = defineProps<{ ids: number[] }>()
defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const text = ref('')
const error = ref('')
const copied = ref(false)
const busy = ref(true)
async function load() { busy.value = true; error.value = ''; try { text.value = (await api.summary(props.ids)).text } catch (e) { error.value = messageOf(e) } finally { busy.value = false } }
onMounted(() => { dialog.value?.showModal(); void load() })
async function copy() {
  error.value = ''; copied.value = false
  try { await invoke('copy_text', { text: text.value }); copied.value = true } catch { error.value = '复制失败，可选中下方文字后手动复制。' }
}
</script>
<template><dialog ref="dialog" class="app-dialog" aria-labelledby="summary-title" @cancel.prevent="$emit('close')"><header class="editor-header"><h2 id="summary-title">这一餐的食材清单</h2><button class="secondary" @click="$emit('close')">关闭</button></header><p v-if="busy">正在汇总最新已保存的数据…</p><textarea v-if="text" class="summary-text" :value="text" readonly aria-label="食材清单文字" /><p v-if="error" class="editor-error" role="alert">{{ error }}</p><p v-if="copied" role="status">已复制食材清单。</p><div class="dialog-actions"><button class="secondary" :disabled="busy" @click="load">重新生成</button><button class="primary" :disabled="busy || !text" @click="copy">复制清单</button></div></dialog></template>
