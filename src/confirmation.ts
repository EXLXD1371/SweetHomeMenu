import { ref } from 'vue'
export const confirmation = ref<{ message: string; danger: boolean; unsaved?: boolean } | null>(null)
let resolveAnswer: ((answer: boolean | 'save') => void) | null = null
export function confirmAction(message: string, options: { danger?: boolean } = {}): Promise<boolean> {
  if (resolveAnswer) return Promise.resolve(false)
  confirmation.value = { message, danger: options.danger ?? false }
  return new Promise(resolve => { resolveAnswer = answer => resolve(answer === true) })
}
export function confirmUnsaved(): Promise<'save' | 'discard' | 'cancel'> {
  if (resolveAnswer) return Promise.resolve('cancel')
  confirmation.value = { message: '有尚未保存的修改，离开前如何处理？', danger: false, unsaved: true }
  return new Promise(resolve => { resolveAnswer = answer => resolve(answer === 'save' ? 'save' : answer ? 'discard' : 'cancel') })
}
export function answerConfirmation(answer: boolean | 'save') {
  const resolve = resolveAnswer; resolveAnswer = null; confirmation.value = null; resolve?.(answer)
}
