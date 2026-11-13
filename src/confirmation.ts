import { ref } from 'vue'
export const confirmation = ref<string | null>(null)
let resolveAnswer: ((answer: boolean) => void) | null = null
export function confirmAction(message: string): Promise<boolean> {
  if (resolveAnswer) return Promise.resolve(false)
  confirmation.value = message
  return new Promise(resolve => { resolveAnswer = resolve })
}
export function answerConfirmation(answer: boolean) {
  const resolve = resolveAnswer; resolveAnswer = null; confirmation.value = null; resolve?.(answer)
}
