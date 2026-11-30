<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { confirmation, answerConfirmation } from '../confirmation'
const dialog = ref<HTMLDialogElement | null>(null)
onMounted(() => dialog.value?.showModal())
</script>
<template><dialog ref="dialog" class="app-dialog confirmation-dialog" aria-labelledby="confirm-title" @cancel.prevent="answerConfirmation(false)"><h2 id="confirm-title">{{ confirmation?.unsaved ? '未保存的修改' : '请确认' }}</h2><p class="preserve-lines">{{ confirmation?.message }}</p><div class="dialog-actions"><button class="secondary" autofocus @click="answerConfirmation(false)">{{ confirmation?.unsaved ? '继续编辑' : '取消' }}</button><button :class="confirmation?.unsaved ? 'secondary' : ['primary', { danger: confirmation?.danger }]" @click="answerConfirmation(true)">{{ confirmation?.unsaved ? '放弃修改' : '确认' }}</button><button v-if="confirmation?.unsaved" class="primary" @click="answerConfirmation('save')">保存并继续</button></div></dialog></template>
