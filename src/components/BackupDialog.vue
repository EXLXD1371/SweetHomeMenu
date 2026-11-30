<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { confirmAction } from '../confirmation'
import { reload } from '../menu-state'
const emit = defineEmits<{ close: []; restored: [] }>()
const dialog = ref<HTMLDialogElement | null>(null)
const busy = ref(false)
const error = ref('')
const status = ref('')
const preview = ref<{ token: string; dishes: number; ingredients: number; categories: number; dishGroups: number; ingredientGroups: number; mealRecords: number; images: number } | null>(null)
onMounted(() => dialog.value?.showModal())
async function run(work: () => Promise<void>) { if (busy.value) return; busy.value = true; error.value = ''; status.value = ''; try { await work() } catch (e) { error.value = (e as { message?: string })?.message || String(e) } finally { busy.value = false } }
async function exportFile() { await run(async () => { const path = await invoke<string | null>('export_backup'); if (path) status.value = `备份已导出：${path}` }) }
async function inspect() { preview.value = null; await run(async () => { preview.value = await invoke('inspect_backup') }) }
async function restore() {
  if (!preview.value || !await confirmAction('恢复将覆盖当前全部菜品、食材、分类和用餐记录。当前数据会先自动保存为恢复备份。确定继续吗？')) return
  await run(async () => {
    const recovery = await invoke<string>('restore_backup', { token: preview.value!.token })
    preview.value = null; emit('restored'); status.value = `恢复完成。覆盖前的数据已保存在：${recovery}`
    try { await reload() } catch { error.value = '恢复已完成，但列表刷新失败。关闭后重试加载即可。' }
  })
}
function canLeave() { return !busy.value }
defineExpose({ canLeave })
</script>
<template><dialog ref="dialog" class="app-dialog" aria-labelledby="backup-title" @cancel.prevent="!busy && $emit('close')"><header class="editor-header"><h2 id="backup-title">备份与恢复</h2><button class="secondary" :disabled="busy" @click="$emit('close')">关闭</button></header><p>完整备份包含菜品、食材、别名、大组、子分类、食材组、排列顺序、用餐记录和图片。请自行保存或分享备份文件；设备之间不会自动同步。</p><p>使用新版 .shmenu 格式 2，不导入历史原型备份。</p><div class="dialog-actions"><button class="secondary" :disabled="busy" @click="exportFile">导出完整备份</button><button class="secondary" :disabled="busy" @click="inspect">选择备份并校验</button></div><section v-if="preview"><h3>待恢复内容</h3><p>{{ preview.dishes }} 道菜品 · {{ preview.ingredients }} 种食材 · {{ preview.dishGroups }} 个大组 · {{ preview.categories }} 个子分类 · {{ preview.ingredientGroups }} 个食材组 · {{ preview.mealRecords }} 条用餐记录 · {{ preview.images }} 张图片</p><p>恢复会替换当前全部菜单数据。</p><button class="primary" :disabled="busy" @click="restore">确认覆盖恢复</button></section><p v-if="busy" role="status">正在处理，请勿关闭应用…</p><p v-if="error" class="editor-error" role="alert">{{ error }}</p><p v-if="status" class="preserve-lines" role="status">{{ status }}</p></dialog></template>
