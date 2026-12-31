import { computed, shallowRef, watch } from 'vue'
import { branchFor, current, desk, foreign, locals, panel } from './desk'
import { defaultTarget, local, pretty, protectedName } from './format'
import type { Entry, Log, Panel, Plan, Snapshot } from './types'

type Context =
  | { kind: 'branches'; back: Panel; base: string; subject: string }
  | { kind: 'plan'; back: 'merge'; plan: Plan; file: string }
  | { kind: 'history'; back: 'records'; record: Log }

export const comparison = shallowRef<Context>()
export const compareRefs = computed(() => [...locals.value, ...foreign.value].filter((b) => b.oid))
watch(
  () => desk.epoch,
  () => {
    comparison.value = undefined
  },
  { flush: 'sync' },
)

// 优先比较真正的来源。没有来源时，选择对应本地分支、主干或上游。
export function referenceFor(entry: Entry, s: Snapshot) {
  const t = entry.tree
  const candidates = [
    t?.info?.back && local(t.info.back),
    t?.info?.base,
    t?.inferredBase,
    entry.type === 'remote' && local(entry.name.split('/').slice(1).join('/')),
    protectedName(entry.name) && entry.branch?.upstream && 'refs/remotes/' + entry.branch.upstream,
    s.primaryRef,
    entry.branch?.upstream && 'refs/remotes/' + entry.branch.upstream,
    local(defaultTarget(s, t)),
  ]
  const refs = new Set(s.branches.map((b) => b.reference))
  return candidates.find((r): r is string => !!r && r !== entry.ref && refs.has(r)) || ''
}
export function compareBranches(e = current.value, base?: string) {
  if (!e?.ref || !desk.snap) return
  const back = desk.panel === 'compare' ? comparison.value?.back || 'inspect' : desk.panel
  comparison.value = {
    kind: 'branches',
    back,
    base: base || referenceFor(e, desk.snap),
    subject: e.ref,
  }
  panel('compare')
}
export function comparePlan(plan: Plan, file = '') {
  comparison.value = { kind: 'plan', back: 'merge', plan, file }
  panel('compare')
}
export function compareRecord(record: Log) {
  comparison.value = { kind: 'history', back: 'records', record }
  panel('compare')
}
export function exitComparison() {
  panel(comparison.value?.back || 'inspect')
}
export function compareTarget(ref: string) {
  return ref.startsWith('refs/heads/') && !protectedName(pretty(ref))
    ? branchFor(pretty(ref))
    : undefined
}
