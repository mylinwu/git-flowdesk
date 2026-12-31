import { computed } from 'vue'
import { branchFor, choose, current, desk, dialog, reveal, sync, trees } from './desk'
import { protectedName } from './format'
import { decide, type TaskInfo } from './taskPolicy'
import { startMerge } from './merge'
import type { Entry } from './types'

export function describe(entry: Entry): TaskInfo {
  return decide(desk.snap!, entry)
}
export const nextAction = computed(() => {
  const e = current.value
  return desk.snap && e?.ref && e.oid ? describe(e) : undefined
})
export function next() {
  if (nextAction.value) proceed(nextAction.value)
}
export const taskList = computed(() =>
  trees.value.map(describe).sort((a, b) => {
    const order = { attention: 0, working: 1, ok: 2, normal: 3 }
    return order[a.tone] - order[b.tone]
  }),
)
export function proceed(t: TaskInfo) {
  const e = t.entry
  switch (t.action) {
    case 'track':
      dialog('track', e)
      break
    case 'inspect':
    case 'edit':
      dialog('tree', e)
      break
    case 'new':
      dialog('new', e, !e.tree && !protectedName(e.name) ? 'existing' : 'new')
      break
    case 'changes':
      choose(e, 'work')
      break
    case 'open':
      reveal(e)
      break
    case 'sync':
      startMerge(e, 'base')
      break
    case 'back':
      startMerge(e, 'back')
      break
    case 'test':
      startMerge(e, 'test')
      break
    case 'merge':
      startMerge(e, 'into')
      break
    case 'pull':
      sync('pull', e)
      break
    case 'pushTest':
      sync('push', branchFor(t.target))
      break
    case 'clean':
      dialog('clean', e)
      break
  }
}
