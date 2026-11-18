import { onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'
import { api } from './api'

// Never request an entire high-resolution catalog at once. Waiting tasks that
// scrolled out of view are discarded before crossing IPC.
const pending: Array<() => void> = []
let running = 0
const thumbnails = new Map<string, string>()
let cacheBytes = 0
const cacheLimit = 24 * 1024 * 1024
const inFlight = new Map<string, Promise<string>>()
function cached(reference: string) {
  const value = thumbnails.get(reference)
  if (value) { thumbnails.delete(reference); thumbnails.set(reference, value) }
  return value
}
function remember(reference: string, value: string) {
  if (value.length * 2 > cacheLimit) return
  const old = thumbnails.get(reference)
  if (old) cacheBytes -= old.length * 2
  thumbnails.delete(reference)
  thumbnails.set(reference, value)
  cacheBytes += value.length * 2
  while (cacheBytes > cacheLimit) {
    const key = thumbnails.keys().next().value!
    cacheBytes -= thumbnails.get(key)!.length * 2
    thumbnails.delete(key)
  }
}
function drain() {
  while (running < 3 && pending.length) pending.shift()!()
}
export function readVisibleImage(reference: string, current: () => boolean, thumbnail = false): Promise<string | null> {
  const hit = thumbnail ? cached(reference) : undefined
  if (hit) return Promise.resolve(current() ? hit : null)
  return new Promise(resolve => {
    const task = () => {
      if (!current()) { resolve(null); return }
      const hit = thumbnail ? cached(reference) : undefined
      if (hit) { resolve(hit); return }
      running++
      const key = `${thumbnail ? 'small' : 'full'}:${reference}`
      let request = inFlight.get(key)
      if (!request) {
        request = (thumbnail ? api.thumbnail(reference) : api.image(reference)).then(value => {
          if (thumbnail) remember(reference, value)
          return value
        }).finally(() => { inFlight.delete(key) })
        inFlight.set(key, request)
      }
      void request.then(value => resolve(current() ? value : null), () => resolve(null))
        .finally(() => { running--; drain() })
    }
    // Opening a detail should not wait behind speculative card reads.
    if (thumbnail) pending.push(task); else pending.unshift(task)
    drain()
  })
}

/** Keep image data only while its card is near the viewport, or its dialog is open. */
export function useMenuImage(source: () => string | null | undefined, target?: Ref<HTMLElement | null>, thumbnail = false) {
  const url = ref<string | null>(null)
  const visible = ref(!target)
  let observer: IntersectionObserver | undefined
  onMounted(() => {
    if (!target?.value) return
    if (typeof IntersectionObserver === 'undefined') { visible.value = true; return }
    observer = new IntersectionObserver(([entry]) => { visible.value = !!entry?.isIntersecting }, { rootMargin: '800px' })
    observer.observe(target.value)
  })
  onBeforeUnmount(() => { observer?.disconnect(); url.value = null })
  watch([source, visible], ([reference, shown], _, onCleanup) => {
    let cancelled = false
    onCleanup(() => { cancelled = true })
    url.value = null
    if (!reference || !shown) return
    if (!reference.startsWith('images/')) { url.value = reference; return }
    void readVisibleImage(reference, () => !cancelled, thumbnail).then(value => { if (!cancelled) url.value = value })
  }, { immediate: true })
  return url
}
