<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { confirmation, answerConfirmation } from '../confirmation'
const dialog = ref<HTMLDialogElement | null>(null)
onMounted(() => dialog.value?.showModal())
</script>
<template><dialog ref="dialog" class="app-dialog confirmation-dialog" aria-labelledby="confirm-title" @cancel.prevent="answerConfirmation(false)"><h2 id="confirm-title">请确认</h2><p class="preserve-lines">{{ confirmation?.message }}</p><div class="dialog-actions"><button class="secondary" autofocus @click="answerConfirmation(false)">取消</button><button class="primary" :class="{ danger: confirmation?.danger }" @click="answerConfirmation(true)">确认</button></div></dialog></template>
