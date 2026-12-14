import { invoke as tauriInvoke, isTauri } from '@tauri-apps/api/core'

type Handler = { postMessage(value: string): Promise<string> }
function iosHandler() {
  return (window as Window & { webkit?: { messageHandlers?: { sweetHome?: Handler } } })
    .webkit?.messageHandlers?.sweetHome
}

export function hasNativeHost() {
  return isTauri() || !!iosHandler()
}

// Keep the desktop command names and structured {code,message} failures on both hosts.
export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isTauri()) return tauriInvoke<T>(command, args)
  const handler = iosHandler()
  if (!handler) throw new Error('请从家的菜单应用打开。')
  const response = JSON.parse(await handler.postMessage(JSON.stringify({ command, args })))
  if (response.error) throw response.error
  return response.data as T
}
