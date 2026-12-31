import { computed, reactive, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { uid } from './api'
import { decide } from './taskPolicy'
import {
  branchFor,
  choose,
  current,
  desk,
  dialog,
  fail,
  foreign,
  locals,
  notify,
  panel,
  prefs,
  refresh,
  remotes,
  repo,
  resumeDraft,
  sync,
  trees,
  write,
} from './desk'
import { defaultTarget, local, pretty, protectedName, userError } from './format'
import type { Intent, JobState, MergeRequest, Mode, Outcome, Plan, Step, Sync, Restore } from './types'

function initial() {
  return {
    request: { sources: [], target: '', mode: 'local' } as MergeRequest,
    state: 'idle' as JobState,
    error: '',
    plan: undefined as Plan | undefined,
    outcome: undefined as Outcome | undefined,
    steps: [] as Step[],
    id: '',
    start: 0,
    finish: 0,
    opened: '',
    sourceKey: '',
    pending: undefined as { path: string; branch: string; stamp: string } | undefined,
    pull: undefined as Sync | undefined,
    restore: undefined as Restore | undefined,
    editedMode: false,
  }
}
export const flow = reactive(initial())
export const modes: { id: Mode; title: string; note: string }[] = [
  { id: 'local', title: '仅本地合并', note: '只更新本地目标分支，保留所有来源。' },
  { id: 'push', title: '合并并推送', note: '更新本地目标并正常推送至上游，拒绝强推。' },
  { id: 'pr', title: '发起 GitHub PR', note: '推送独立集成分支并发起审核，不改目标分支。' },
]
export const running = computed(() => flow.state === 'running')
export const editing = computed(() => ['draft', 'ready', 'planning', 'error'].includes(flow.state))
export const needsRemote = computed(
  () =>
    flow.request.mode !== 'local' &&
    !!flow.request.target &&
    remotes.value.length > 1 &&
    !branchFor(flow.request.target)?.branch?.upstream,
)
export const canStart = computed(
  () => !desk.busy && flow.state === 'ready' && !!flow.plan && !flow.plan.blocked.length,
)
export const lastStep = computed(() => flow.steps.at(-1))
export const route = computed(() =>
  flow.restore
    ? '搁置 ' + flow.restore.oid.slice(0, 8) + ' → ' + flow.restore.site.branch
    : flow.request.sources.map(pretty).join(' + ') + ' → ' + flow.request.target,
)
let timer: number | undefined,
  version = 0
export function resetFlow() {
  window.clearTimeout(timer)
  version++
  Object.assign(flow, initial())
}
watch(() => desk.epoch, resetFlow, { flush: 'sync' })
watch([() => prefs.value?.aiDisabled, () => prefs.value?.agentMode], () => {
  if (flow.state === 'ready' && !flow.pending) schedule(true)
})
function preferredMode(name: string): Mode {
  if (!repo.value) return 'local'
  return name.toLowerCase() === 'prod' ? repo.value.prefs.prodMode : repo.value.prefs.mode
}
export function startMerge(
  e = current.value,
  intent: Intent = 'request',
  target?: string,
  src?: string,
) {
  desk.context = undefined
  const s = desk.snap
  if (!s) return
  if (running.value || flow.state === 'review') {
    panel('merge')
    notify('已有合并任务，请先完成或结束它。')
    return
  }
  const t = e?.tree
  const back = t?.info?.back
  const defaultTo = defaultTarget(s, t)
  const asTarget = intent === 'into' || intent === 'base'
  const asTest = (intent === 'test' || intent === 'request') && back && t?.integrated && branchFor(back)
  let source =
    src || (asTarget ? (intent === 'base' ? s.primaryRef : '') : asTest ? local(back) : e?.ref || '')
  let to =
    target ||
    (asTarget
      ? e?.name
      : intent === 'back'
        ? back
        : intent === 'test'
          ? defaultTo
          : back && !t?.integrated
            ? back
            : defaultTo) ||
    ''
  if (
    intent === 'request' &&
    e?.type !== 'remote' &&
    ['prod', 'test', 'dev'].includes(e?.name.toLowerCase() || '')
  ) {
    source = ''
    to = e!.name
  }
  if (protectedName(to) || !branchFor(to)) to = ''
  if (source === local(to)) to = ''
  resetFlow()
  panel('merge')
  flow.sourceKey = e?.key || ''
  flow.request = { sources: source ? [source] : [], target: to, mode: preferredMode(to) }
  flow.state = 'draft'
  flow.opened = !source ? 'source' : !to ? 'target' : ''
  schedule()
}
export function updateTarget(name: string) {
  flow.request.target = name
  delete flow.request.untrackedRemote
  if (!flow.editedMode || name.toLowerCase() === 'prod') flow.request.mode = preferredMode(name)
  flow.opened = ''
  schedule()
}
export function updateMode(mode: Mode) {
  flow.request.mode = mode
  flow.editedMode = true
  flow.opened = ''
  schedule()
}
export function chooseUntrackedRemote(name: string) {
  if (!remotes.value.includes(name)) return
  flow.request.untrackedRemote = name
  schedule(true)
}
export function toggleSource(reference: string) {
  const list = flow.request.sources
  if (list.includes(reference)) flow.request.sources = list.filter((r) => r !== reference)
  else if (list.length >= 20) {
    notify('一次最多合并 20 个分支。')
    return
  } else list.push(reference)
  flow.opened = ''
  schedule()
}
export function moveSource(i: number, by: number) {
  const src = flow.request.sources
  if (i + by < 0 || i + by >= src.length) return
  const [ref] = src.splice(i, 1)
  src.splice(i + by, 0, ref)
  schedule()
}
export function reverse() {
  const req = flow.request
  if (
    req.sources.length !== 1 ||
    !req.sources[0].startsWith('refs/heads/') ||
    protectedName(pretty(req.sources[0])) ||
    !req.target
  )
    return
  const to = pretty(req.sources[0])
  req.sources = [local(req.target)]
  updateTarget(to)
}
export function schedule(quick = false) {
  const v = ++version
  clearTimeout(timer)
  flow.error = ''
  flow.plan = undefined
  flow.outcome = undefined
  flow.state = 'draft'
  flow.steps = []
  if (!needsRemote.value) delete flow.request.untrackedRemote
  else if (!flow.request.untrackedRemote) return
  if (!flow.request.sources.length || !flow.request.target) return
  flow.state = 'planning'
  const check = async () => {
    if (v !== version) return
    if (desk.busy) {
      timer = window.setTimeout(check, 200)
      return
    }
    try {
      const request = { ...flow.request, sources: [...flow.request.sources] }
      const p = await write<Plan>('预检合并', 'plan', { request })
      if (v !== version) return
      flow.plan = p
      flow.state = 'ready'
    } catch (e) {
      if (v === version) {
        flow.error = userError(e)
        flow.state = 'error'
      }
    }
  }
  timer = window.setTimeout(check, quick ? 10 : 290)
}
export function closeFlow() {
  if (!running.value) resetFlow()
  panel('inspect')
}
export async function watchProgress() {
  return listen<Omit<Step, 'time'>>('operation-progress', ({ payload }) => {
    if (payload.job !== flow.id) return
    flow.steps.push({ ...payload, time: new Date().toTimeString().slice(0, 8) })
    if (['write', 'done'].includes(payload.phase)) desk.cancelable = false
  })
}
export function pendingResolution() {
  const e = current.value,
    t = e?.tree,
    w = desk.working
  if (!e || !t || !w?.mergeHead || protectedName(e.name) || desk.busy || prefs.value?.aiDisabled) return
  if (running.value || flow.state === 'review') {
    panel('merge')
    return
  }
  resetFlow()
  panel('merge')
  flow.sourceKey = e.key
  flow.pending = { path: t.path, branch: t.branch, stamp: w.stamp }
  flow.request = { sources: [w.mergeHead.slice(0, 8)], target: t.branch, mode: 'local' }
  executeMerge()
}
export function viewPending() {
  const e = trees.value.find((e) => e.key === flow.sourceKey)
  if (e) choose(e, 'work')
  else panel('inspect')
}
export function startRecovery(action: { pull: Sync } | { restore: Restore }) {
  if (desk.busy) return
  if (flow.state === 'review' || running.value) {
    desk.dialog = ''
    panel('merge')
    notify('请先完成当前冲突处理。')
    return
  }
  const pull = 'pull' in action ? action.pull : undefined
  const restore = 'restore' in action ? action.restore : undefined
  const target = pull?.shelf?.site || restore?.site
  if (!target) return
  resetFlow()
  desk.dialog = ''
  panel('merge')
  flow.sourceKey = trees.value.find((e) => e.tree?.path === target.path)?.key || ''
  flow.request = {
    sources: pull ? ['refs/remotes/' + pull.remote + '/' + pull.dest] : [],
    target: target.branch,
    mode: 'local',
  }
  flow.pull = pull
  flow.restore = restore
  return executeMerge()
}
export async function executeMerge() {
  if (
    desk.busy ||
    (!flow.pull &&
      !flow.restore &&
      !flow.pending &&
      (!flow.plan || (!canStart.value && flow.state !== 'review')))
  )
    return
  const approved = flow.state === 'review' ? flow.outcome?.answers.map((a) => a.result) || [] : []
  const job = uid()
  flow.id = job
  flow.state = 'running'
  flow.start = Date.now()
  flow.finish = 0
  flow.error = ''
  flow.steps = []
  flow.opened = ''
  try {
    const out = flow.restore
      ? await write<Outcome>('恢复搁置', 'applyStash', { restore: flow.restore, approved }, true, job)
      : flow.pull
        ? await write<Outcome>('拉取与恢复', 'sync', { plan: flow.pull }, false, job)
        : flow.pending
          ? await write<Outcome>(
              '解决现有冲突',
              'resolvePending',
              { pending: flow.pending, approved },
              true,
              job,
            )
          : await write<Outcome>(
              '合并分支',
              'merge',
              { request: flow.plan!.request, stamp: flow.plan!.stamp, approved },
              true,
              job,
            )
    if (flow.restore && out.state === 'complete') resumeDraft(flow.restore)
    if (flow.restore && flow.request.mode === 'push' && out.state === 'complete') {
      out.message += ' 本地合并已完成，请单独推送。'
    }
    flow.outcome = out
    if (out.state === 'review' && out.restore) {
      // 拉取或分支合并已经结束。继续时只执行恢复，绝不再次合并或推送。
      flow.restore = out.restore
      flow.sourceKey = trees.value.find((e) => e.tree?.path === out.restore?.site.path)?.key || ''
    }
    flow.state = out.state
    if (desk.panel !== 'merge') notify(out.message, 'info', '查看进度', () => panel('merge'))
  } catch (e) {
    flow.error = userError(e)
    flow.state = 'error'
    if (desk.panel !== 'merge')
      notify(
        flow.restore ? '恢复已停止，搁置仍然保留。' : flow.pull ? '拉取已停止。' : '合并已停止。',
        'error',
        '查看原因',
        () => panel('merge'),
      )
  } finally {
    flow.finish = Date.now()
    await refresh(undefined, true)
  }
}
export async function viewResult() {
  const e = branchFor(flow.request.target)
  if (e) await choose(e, 'history', true, true)
  else panel('inspect')
}
export const followup = computed(() => {
  const s = desk.snap
  if (
    !s ||
    flow.pending ||
    flow.pull ||
    flow.restore ||
    flow.request.mode === 'pr' ||
    flow.state !== 'complete'
  )
    return
  const target = branchFor(flow.request.target)
  // 反转方向、换来源或批量合并后，打开面板的工作树未必仍是本次来源。
  const source = flow.request.sources.length === 1 ? flow.request.sources[0] : ''
  const origin = trees.value.find((t) => t.key === flow.sourceKey)
  const from = !source
    ? undefined
    : origin &&
        (origin.ref === source ||
          (origin.tree?.integrated &&
            origin.tree.info?.back &&
            local(origin.tree.info.back) === source))
      ? origin
      : trees.value.find((t) => t.ref === source)
  const t = from?.tree
  const syncing = flow.request.sources.includes(s.primaryRef)
  const dest = defaultTarget(s, syncing ? target?.tree : t)
  if (target && t?.info?.back === target.name && t.integrated && dest && target.name !== dest)
    return {
      title: '继续合入 ' + dest,
      run: () => {
        startMerge(target, 'merge', dest)
        if (from) flow.sourceKey = from.key
      },
    }
  if (
    target &&
    target.tree?.behindMaster === 0 &&
    syncing &&
    !['prod', 'dev', 'test'].includes(target.name.toLowerCase()) &&
    dest &&
    target.name !== dest
  )
    return { title: '合入 ' + dest, run: () => startMerge(target, 'test') }
  if (target?.branch?.ahead && flow.request.mode === 'local' && Object.keys(s.remotes).length)
    return { title: '推送 ' + target.name, run: () => sync('push', target) }
  if (from && t && !t.main && !t.count && target?.name === dest && decide(s, from).action === 'clean')
    return { title: '检查工作树清理条件', run: () => dialog('clean', from) }
})
export function mergeRemote(name: string, dest: string) {
  const target = locals.value.find((b) => b.name === name)
  const source = foreign.value.find((b) => b.name === dest)
  if (!target || !source) {
    fail('远程分支不可用，请重新 Fetch。')
    return
  }
  desk.dialog = ''
  startMerge(source, 'merge', name)
  updateMode('local')
}
export function currentPolicy() {
  if (prefs.value?.aiDisabled) return '此仓库已关闭 AI'
  return { auto: '自动处理全部文本冲突', low: '自动处理低风险冲突', review: '批量生成后集中确认' }[
    prefs.value?.agentMode || 'auto'
  ]
}
