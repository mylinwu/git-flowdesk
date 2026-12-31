import { invoke } from '@tauri-apps/api/core'
export async function rpc<T = void>(
  op: string,
  repo = '',
  args: Record<string, unknown> = {},
  job = '',
): Promise<T> {
  return invoke<T>('request', { input: { op, repo, job, ...args } })
}
export function uid() {
  return crypto.randomUUID()
}
