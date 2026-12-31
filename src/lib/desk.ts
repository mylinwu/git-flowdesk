import { computed, reactive } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { rpc, uid } from './api'
import { layoutOf, autoSelectable } from './fileTree'
import { createCommitDrafts, draftKey as keyForDraft } from './commitDrafts'
import type {
  Agent,
  Boot,
  Change,
  Dialog,
  Entry,
  Panel,
  Patch,
  Repo,
  Revision,
  Restore,
  Site,
  Snapshot,
  Store,
  Work,
} from './types'
import { local, oidShort, pretty, protectedName, refEntry, treeEntry, userError } from './format'

type Place = { tab: 'history' | 'work'; oid: string; file: string; workFile: string }
const places = new Map<string, Place>()
const drafts = createCommitDrafts()
type Toast = {
  id: string
  message: string
  tone: 'error' | 'success' | 'info'
  link?: string
  go?: () => void
}
const errors = () => ({ history: '', work: '', files: '', patch: '' })
export const desk = reactive({
  ready: false,
  opening: false,
  refreshing: false,
  err: '',
  boot: undefined as Boot | undefined,
  snap: undefined as Snapshot | undefined,
  panel: 'inspect' as Panel,
  dialog: '' as Dialog,
  dialogArg: undefined as Entry | undefined,
  modalData: '',
  notifications: [] as Toast[],
  previous: [] as string[],
  forward: [] as string[],
  visited: [] as string[],
  id: '',
  key: '',
  tab: 'history' as Place['tab'],
  commits: [] as Revision[],
  revision: undefined as Revision | undefined,
  more: false,
  working: undefined as Work | undefined,
  files: [] as Change[],
  file: '',
  revealId: 0,
  patch: undefined as Patch | undefined,
  stageView: 'all' as 'all' | 'staged' | 'unstaged',
  pending: { history: false, work: false, files: false, patch: false },
  error: errors(),
  busy: '',
  job: '',
  generatingKey: '',
  cancelable: false,
  stopping: false,
  lastRead: 0,
  stashPath: '',
  stashOid: '',
  cliChecking: false,
  query: '',
  context: undefined as { entry: Entry; x: number; y: number } | undefined,
  focus: false,
  wide: false,
  split: localStorage.getItem('compare') !== 'inline',
  fileTree: localStorage.getItem('file-layout') !== 'list',
  lastSettings: 'repo' as 'repo' | 'agent' | 'remote',
  remote: '',
  nav: 0,
  epoch: 0,
})
export const repo = computed(() => desk.snap?.repo)
export const prefs = computed(() => repo.value?.prefs)
export const editor = computed(() => prefs.value?.editor || desk.boot?.editors?.[0] || '')
export const localRefs = computed(() => desk.snap?.branches.filter((b) => !b.remote) ?? [])
export const remotes = computed(() => Object.keys(desk.snap?.remotes || {}))
export const remoteRefs = computed(() => desk.snap?.branches.filter((b) => b.remote) ?? [])
export const trees = computed(() => desk.snap?.trees.map((t) => treeEntry(t, desk.snap!)) || [])
export const locals = computed(() => localRefs.value.map((b) => refEntry(b, desk.snap)))
export const foreign = computed(() => remoteRefs.value.map((b) => refEntry(b)))
export const entries = computed(() => [...trees.value, ...locals.value, ...foreign.value])
export const current = computed(() => entries.value.find((e) => e.key === desk.key))
export const visibleFiles = computed(() =>
  desk.tab === 'history' ? desk.files : (desk.working?.files ?? []),
)
export const currentFile = computed(() => visibleFiles.value.find((f) => f.path === desk.file))
export const currentAgent = computed(() =>
  desk.boot?.agents.find((a) => a.id === desk.boot?.store.agent.provider),
)
export const currentModel = computed(
  () => desk.boot?.store.agent.models[currentAgent.value?.id || ''] || currentAgent.value?.model || '',
)
export const working = computed(() => desk.tab === 'work')
export const hasChanges = computed(() => desk.working?.files.length ?? current.value?.tree?.count ?? 0)
export const visibleChanges = computed(() => desk.working?.files || [])
export const stageFiles = computed(() => visibleChanges.value.filter((f) => !!f.stage))
export const noBranch = computed(() => !desk.snap?.branches.length)
export const riskySelection = computed(() =>
  visibleChanges.value.some((f) => f.sensitive && selectedPaths.value.has(f.path)),
)
const draftKey = (branch = current.value?.name) =>
  keyForDraft(desk.id, current.value?.tree?.path, branch)
export function shelveDraft(site: Site, oid: string) {
  drafts.shelve(desk.id, site, oid)
}
export function resumeDraft(request: Restore) {
  drafts.resume(desk.id, request)
}
export function forgetShelvedDraft(oid: string) {
  drafts.forget(desk.id, oid)
}
export function carryDraft(branch: string) {
  drafts.move(draftKey(), draftKey(branch))
}
export const edits = computed(() => drafts.read(draftKey()))
export const generating = computed(
  () => desk.generatingKey === draftKey() && desk.busy === '生成提交说明',
)
export const selected = computed(() =>
  edits.value.stage ? stageFiles.value.map((f) => f.path) : edits.value.checked,
)
const selectedPaths = computed(() => new Set(selected.value))
export const invalidMessage = computed(
  () =>
    !!edits.value.text.trim() &&
    !/^[a-z][a-z-]*(\((?!\s*\))[^()\r\n]+\))?!?:  *\S/.test(edits.value.text.trim()),
)
export const pendingMerge = computed(() => working.value && !!desk.working?.mergeHead)
export const unresolved = computed(() => visibleChanges.value.filter((f) => f.status === 'U').length)
export const finishing = computed(() => pendingMerge.value && !unresolved.value)
export const reason = computed(() => {
  const t = current.value?.tree,
    w = desk.working
  if (!t || !w || desk.pending.work) return '正在读取工作区'
  if (t.branch !== w.branch) return '工作树分支已变更，请刷新。'
  if (w.busy && !finishing.value) return w.busy
  if (!t.branch) return '游离工作树不能直接提交。'
  if (!selected.value.length && !finishing.value) return '请先选择文件'
  if (visibleChanges.value.some((f) => f.status === 'U')) return '请先处理此目录中未结束的合并。'
  if (
    !edits.value.stage &&
    visibleChanges.value.some((f) => f.stage && f.work && selectedPaths.value.has(f.path))
  )
    return '包含部分暂存的文件。请改用仅暂存区，或取消勾选该文件。'
  return ''
})
export const fileLayout = computed(() =>
  layoutOf(
    pendingMerge.value && edits.value.stage ? stageFiles.value : visibleFiles.value,
    desk.fileTree,
  ),
)
export function setFileTree(tree: boolean) {
  desk.fileTree = tree
  localStorage.setItem('file-layout', tree ? 'tree' : 'list')
}
export const staleDraft = computed(() => !!edits.value.aiStamp && edits.value.aiStamp !== fingerprint())
export const commitBlock = computed(() => {
  if (protectedName(current.value?.name || '')) return '主干已保护，请在任务分支上提交。'
  if (reason.value) return reason.value
  if (staleDraft.value) return '改动或选区已变化，请重新生成或确认沿用原说明。'
  return ''
})
export function usePreviousDraft() {
  const target = edits.value
  const { text, aiStamp } = target
  target.text = target.previous
  target.aiStamp = target.previousStamp
  target.previous = text
  target.previousStamp = aiStamp
}
export function dismiss(id: string) {
  desk.notifications = desk.notifications.filter((n) => n.id !== id)
}
export function notify(message: string, tone: Toast['tone'] = 'info', link?: string, go?: () => void) {
  const id = uid()
  desk.notifications = [...desk.notifications.slice(-2), { id, message, tone, link, go }]
  window.setTimeout(() => dismiss(id), tone === 'error' ? 11500 : 5500)
}
export function fail(e: unknown) {
  notify(userError(e), 'error')
}
export async function write<T>(
  label: string,
  op: string,
  args: Record<string, unknown> = {},
  cancelable = false,
  id = uid(),
) {
  if (desk.busy) throw Error('「' + desk.busy + '」进行中，请稍后再试。')
  desk.busy = label
  desk.job = id
  desk.cancelable = cancelable
  desk.stopping = false
  try {
    return await rpc<T>(op, desk.id, args, id)
  } finally {
    if (desk.job === id) {
      desk.busy = ''
      desk.cancelable = false
      desk.job = ''
      desk.stopping = false
    }
  }
}
export async function stop() {
  if (!desk.cancelable || desk.stopping) return
  desk.stopping = true
  try {
    await rpc('cancel', '', {}, desk.job)
  } catch (e) {
    fail(e)
    desk.stopping = false
  }
}
export function dialog(name: Dialog, entry = current.value, arg = '') {
  desk.context = undefined
  desk.dialogArg = entry
  desk.modalData = arg
  desk.dialog = name
}
export function panel(name: Panel) {
  desk.panel = name
  if (desk.id && !desk.opening && (name === 'trees' || name === 'inspect'))
    localStorage.setItem('overview:' + desk.id, String(name === 'trees'))
  desk.context = undefined
  desk.focus = false
}
export function stashes(e = current.value, oid = '') {
  const active = e?.tree || trees.value.find((t) => t.ref === e?.ref)?.tree
  desk.stashPath = active?.path || ''
  desk.stashOid = oid
  panel('stashes')
}
export function settings(tab: typeof desk.lastSettings = 'repo') {
  desk.lastSettings = tab
  desk.dialog = ''
  panel('settings')
}
export async function copy(value: string, label = '已复制') {
  try {
    await navigator.clipboard.writeText(value)
    notify(label, 'success')
  } catch {
    fail('复制失败，请手动选择内容。')
  }
}
export async function reveal(e?: Entry) {
  if (e?.tree) await rpc('reveal', desk.id, { path: e.tree.path }).catch(fail)
}
export async function openEditor(e = current.value) {
  if (!e?.tree || e.tree.missing) return
  if (!editor.value) return reveal(e)
  await rpc('openEditor', desk.id, { path: e.tree.path, editor: editor.value }).catch(fail)
}
export async function launch(link: string) {
  await rpc('openLink', desk.id, { link }).catch(fail)
}
export function selectRemote(s: Snapshot) {
  const options = Object.keys(s.remotes)
  if (!options.includes(desk.remote))
    desk.remote = options.includes('origin') ? 'origin' : options[0] || ''
}
export async function boot() {
  try {
    desk.boot = await rpc<Boot>('boot')
    if (!desk.boot.git) throw Error('未找到 Git。请安装 Git for Windows 后重新打开。')
    if (desk.boot.startupError) desk.err = desk.boot.startupError
    else if (desk.boot.store.current) await switchTo(desk.boot.store.current, desk.boot.startupPath)
  } catch (e) {
    desk.err = userError(e)
  } finally {
    desk.ready = true
  }
}
export async function sample() {
  if (desk.busy || desk.opening || !desk.boot) return
  try {
    const s = await write<Repo>('创建练习仓库', 'sample')
    desk.boot.store.repos = [s, ...desk.boot.store.repos.filter((r) => r.id !== s.id)]
    await switchTo(s.id)
    notify('已创建本地练习仓库。这里的 Git 操作真实生效，远程也在本机。', 'success')
  } catch (e) {
    fail(e)
  }
}
export async function checkAgents() {
  if (desk.cliChecking || !desk.boot) return
  desk.cliChecking = true
  const before = desk.boot.store.agent
  try {
    const agents = await rpc<Agent[]>('agents', '', { check: true })
    if (before === desk.boot.store.agent) desk.boot.agents = agents
  } catch (e) {
    fail(e)
  } finally {
    desk.cliChecking = false
  }
}
export async function browse() {
  if (desk.opening || desk.busy) return
  try {
    const chosen = await open({ directory: true, multiple: false, title: '选择本地 Git 仓库或工作树' })
    if (chosen) await addRepo(chosen)
  } catch (e) {
    fail(e)
  }
}
export async function addRepo(path: string) {
  if (desk.busy || desk.opening || !desk.boot) return
  desk.opening = true
  try {
    const r = await rpc<Repo>('open', '', { path })
    desk.boot.store.repos = [r, ...desk.boot.store.repos.filter((t) => t.id !== r.id)]
    desk.opening = false
    await switchTo(r.id, path)
  } catch (e) {
    desk.opening = false
    fail(e)
  }
}
export async function forget(r: Repo) {
  if (desk.busy || !desk.boot || desk.opening) return
  try {
    desk.boot.store = await rpc<Store>('forget', r.id)
    if (r.id === desk.id || !desk.snap) await switchTo(desk.boot.store.current)
    notify('已从最近列表移除，仓库文件未改动。')
  } catch (e) {
    fail(e)
  }
}
let snapToken = 0,
  nav = 0,
  detailId = 0,
  patchId = 0,
  workId = 0
export async function switchTo(id: string, folder = '') {
  const treeKey = (s: Snapshot) => {
    const normalized = folder.replaceAll('\\', '/').replace(/\/$/, '').toLowerCase()
    const tree = [...s.trees]
      .sort((a, b) => b.path.length - a.path.length)
      .find(
        (t) => normalized === t.path.toLowerCase() || normalized.startsWith(t.path.toLowerCase() + '/'),
      )
    return tree ? 'tree:' + tree.path : ''
  }
  if (desk.busy || desk.opening || !desk.boot) return
  desk.dialog = ''
  desk.err = ''
  if (id === desk.id && desk.snap) {
    await refresh(treeKey(desk.snap) || undefined)
    if (folder) panel('inspect')
    return
  }
  remember()
  desk.opening = true
  desk.snap = undefined
  desk.id = id
  desk.key = ''
  desk.notifications = []
  desk.previous = []
  desk.forward = []
  desk.visited = []
  desk.query = ''
  desk.remote = ''
  desk.stashOid = ''
  desk.stashPath = ''
  desk.epoch++
  desk.boot.store.current = id
  panel('inspect')
  const token = ++snapToken
  desk.refreshing = false
  nav++
  detailId++
  patchId++
  workId++
  if (!id) {
    desk.opening = false
    return
  }
  try {
    const s = await rpc<Snapshot>('switch', id)
    const requested = treeKey(s)
    const preference = localStorage.getItem('overview:' + id)
    // 多工作树仓库首次从根目录进入先看任务。直接打开某个工作树时定位该任务。
    const root =
      !folder ||
      s.repo.root.toLowerCase() === folder.replaceAll('\\', '/').replace(/\/$/, '').toLowerCase()
    if (root && (preference === 'true' || (preference === null && s.trees.length > 1))) {
      panel('trees')
    }
    // 仓库快照就绪后即可刷新和切到其他任务，历史与差异各自按请求序号加载。
    // 若总览已可见却仍等待历史，第一次点击刷新会被 opening 判断丢弃。
    desk.opening = false
    await useSnapshot(s, requested || localStorage.getItem('active:' + id) || '')
  } catch (e) {
    if (token === snapToken) desk.err = userError(e)
  } finally {
    if (token === snapToken) desk.opening = false
  }
}
export async function refresh(key?: string, quiet = false) {
  if (!desk.id || desk.opening || (!key && desk.refreshing && quiet)) return
  const token = ++snapToken
  desk.refreshing = true
  try {
    const s = await rpc<Snapshot>('snapshot', desk.id)
    if (token !== snapToken) return
    await useSnapshot(s, key || desk.key, quiet)
  } catch (e) {
    if (token === snapToken && !quiet) fail(e)
  } finally {
    if (token === snapToken) desk.refreshing = false
  }
}
function preferred() {
  return (
    trees.value.find((e) => e.tree?.count && !e.tree.missing) ??
    trees.value.find((e) => !e.tree?.main && !e.tree?.missing) ??
    trees.value[0] ??
    locals.value[0] ??
    foreign.value[0]
  )
}
async function useSnapshot(s: Snapshot, key: string, quiet = false) {
  const prev = current.value
  desk.snap = s
  desk.lastRead = Date.now()
  if (desk.boot)
    desk.boot.store.repos = desk.boot.store.repos.map((r) => (r.id === s.repo.id ? s.repo : r))
  selectRemote(s)
  const next = entries.value.find((e) => e.key === key) || preferred()
  if (!next) return
  if (next.key === prev?.key && next.name === prev?.name && next.oid === prev?.oid) {
    if (desk.tab === 'work') await loadWork(!quiet)
    else if (!quiet && desk.error.history) await choose(next, 'history', false)
    return
  }
  if (prev?.key === next.key && next.name !== prev.name) places.delete(desk.id + next.key)
  await choose(next, undefined, false, prev?.key === next.key && prev?.oid !== next.oid)
}
function remember() {
  if (!desk.key) return
  const key = desk.id + desk.key
  const prev = places.get(key)
  places.set(key, {
    tab: desk.tab,
    oid: working.value ? prev?.oid || '' : desk.revision?.oid || '',
    file: working.value ? prev?.file || '' : desk.file,
    workFile: working.value ? desk.file : prev?.workFile || '',
  })
}
// 导航只还原窗口中的查看位置，不执行 checkout。历史随仓库隔离，不落盘。
export function travel(direction: 'previous' | 'forward') {
  const from = desk[direction],
    to = direction === 'previous' ? desk.forward : desk.previous
  while (from.length) {
    const key = from.pop()
    const next = entries.value.find((e) => e.key === key)
    if (!next || next.key === desk.key) continue
    if (desk.key) to.push(desk.key)
    return choose(next, undefined, true, false, true)
  }
}
export async function choose(
  e: Entry,
  tab?: Place['tab'],
  inspect = true,
  fromTop = false,
  navigating = false,
) {
  desk.context = undefined
  if (inspect) panel('inspect')
  const nextPlace = places.get(desk.id + e.key)
  if (desk.key === e.key && !tab && inspect && !desk.error.history && !desk.error.work) return
  if (inspect && desk.key && desk.key !== e.key && !navigating) {
    desk.previous = [...desk.previous.slice(-29), desk.key]
    desk.forward = []
  }
  if (inspect || !desk.visited.length)
    desk.visited = [e.key, ...desk.visited.filter((k) => k !== e.key)].slice(0, 16)
  remember()
  const before = desk.key === e.key ? places.get(desk.id + e.key) : nextPlace
  if (fromTop && before) {
    before.oid = ''
    before.file = ''
  }
  desk.key = e.key
  localStorage.setItem('active:' + desk.id, e.key)
  const token = ++nav
  workId++
  detailId++
  patchId++
  desk.tab = e.tree && !e.tree.missing ? tab || before?.tab || (e.oid ? 'history' : 'work') : 'history'
  desk.commits = []
  desk.more = false
  desk.revision = undefined
  desk.working = undefined
  desk.files = []
  desk.file = ''
  desk.patch = undefined
  desk.error = errors()
  desk.pending = { history: false, files: false, work: false, patch: false }
  desk.nav++
  if (desk.tab === 'work') {
    await loadWork(true, before?.workFile)
    return
  }
  if (!e.oid) return
  desk.pending.history = true
  try {
    const rows = await rpc<Revision[]>('history', desk.id, { oid: e.oid, skip: 0 })
    if (token !== nav) return
    desk.commits = rows
    desk.more = rows.length === 40
    desk.pending.history = false
    const row = (!fromTop && rows.find((r) => r.oid === before?.oid)) || rows[0]
    if (row) await revision(row, row.oid === before?.oid ? before.file : '')
  } catch (e) {
    if (token === nav) desk.error.history = userError(e)
  } finally {
    if (token === nav) desk.pending.history = false
  }
}
export async function loadMore() {
  if (desk.pending.history || !desk.more || !current.value?.oid) return
  const token = nav
  desk.pending.history = true
  try {
    const rows = await rpc<Revision[]>('history', desk.id, {
      oid: current.value.oid,
      skip: desk.commits.length,
    })
    if (token !== nav) return
    desk.commits.push(...rows)
    desk.more = rows.length === 40
  } catch (e) {
    fail(e)
  } finally {
    if (token === nav) desk.pending.history = false
  }
}
export async function revision(c: Revision, file = '', inspect = false) {
  if (inspect) panel('inspect')
  if (desk.tab !== 'history') return
  const token = ++detailId
  patchId++
  desk.pending.files = true
  desk.pending.patch = false
  desk.error.files = ''
  desk.error.patch = ''
  desk.revision = c
  desk.file = ''
  desk.files = []
  desk.patch = undefined
  try {
    const fs = await rpc<Change[]>('files', desk.id, { oid: c.oid })
    if (token !== detailId) return
    desk.files = fs
    desk.pending.files = false
    const f = fs.find((f) => f.path === file) || fileLayout.value.files[0]
    if (f) await viewFile(f.path, false)
  } catch (e) {
    if (token === detailId) desk.error.files = userError(e)
  } finally {
    if (token === detailId) desk.pending.files = false
  }
}
export function toggleFiles(names: string[]) {
  if (edits.value.stage) return
  edits.value.checked = names
  edits.value.dirty = true
}
export function toggleStage(value: boolean) {
  edits.value.stage = value
  const files = fileLayout.value.files
  const f = files.find((f) => f.path === desk.file) || files[0]
  if (f) viewFile(f.path, false)
}
export async function stageFile(file: Change, confirmedMixed = false) {
  const w = desk.working
  const t = current.value?.tree
  if (
    !w ||
    !t ||
    w.busy ||
    t.locked ||
    desk.busy ||
    desk.refreshing ||
    desk.pending.work ||
    t.branch !== w.branch ||
    !working.value ||
    !w.files.includes(file)
  )
    return
  if (file.stage && file.work && !confirmedMixed) return
  const staged = !file.stage
  const draft = edits.value
  try {
    await write(staged ? '暂存文件' : '取消暂存', 'setStage', {
      site: { path: t.path, branch: w.branch, stamp: w.stamp },
      path: file.path,
      staged,
    })
    if (staged && !draft.stage && !draft.text && (!draft.dirty || !draft.checked.length))
      draft.stage = true
    if (!staged && draft.stage && !w.files.some((f) => f.stage && f.path !== file.path)) {
      // 取消最后一项时，不能退回默认全选并意外提交整棵树。
      draft.checked = []
      draft.dirty = true
    }
  } catch (e) {
    fail(e)
  } finally {
    await refresh()
  }
}
export async function loadWork(force = true, previous = desk.file) {
  const entry = current.value,
    t = entry?.tree
  if (!t || desk.tab !== 'work' || t.missing) return
  const token = ++workId
  desk.pending.work = true
  desk.error.work = ''
  try {
    const w = await rpc<Work>('working', desk.id, { path: t.path })
    if (token !== workId) return
    if (w.branch !== t.branch) {
      desk.working = undefined
      desk.file = ''
      desk.patch = undefined
      desk.error.work = '分支已切换，请刷新。'
      return
    }
    if (!force && desk.working?.stamp === w.stamp && desk.working?.busy === w.busy) return
    desk.working = w
    t.count = w.files.length
    const ed = drafts.open(draftKey(), stageFiles.value.length > 0)
    const keep = ed.dirty || ed.text || ed.aiStamp ? new Set(ed.checked) : undefined
    ed.checked = w.files.filter((f) => (keep ? keep.has(f.path) : autoSelectable(f))).map((f) => f.path)
    if (!stageFiles.value.length) ed.stage = false
    if (w.mergeHead) {
      ed.stage = !unresolved.value
      if (ed.stage && !ed.text) ed.text = 'merge: 合入 ' + oidShort(w.mergeHead) + ' 到 ' + w.branch
    }
    const fs = fileLayout.value.files
    const f =
      fs.find((f) => f.path === previous) || (ed.stage ? fs.find((f) => !!f.stage) : undefined) || fs[0]
    desk.pending.work = false
    if (f) await viewFile(f.path, false)
    else {
      patchId++
      desk.patch = undefined
      desk.file = ''
      desk.pending.patch = false
      desk.error.patch = ''
    }
  } catch (e) {
    if (token === workId) desk.error.work = userError(e)
  } finally {
    if (token === workId) desk.pending.work = false
  }
}
export async function viewFile(path: string, inspect = true, stage?: typeof desk.stageView) {
  if (inspect) {
    panel('inspect')
    desk.revealId++
  }
  const token = ++patchId
  desk.stageView =
    stage ||
    (working.value && edits.value.stage && stageFiles.value.some((f) => f.path === path)
      ? 'staged'
      : 'all')
  desk.patch = undefined
  desk.pending.patch = true
  desk.error.patch = ''
  desk.file = path
  try {
    const p = await rpc<Patch>('patch', desk.id, {
      path: current.value?.tree?.path || '',
      oid: working.value ? desk.working?.oid || '' : desk.revision?.oid || '',
      file: path,
      stage: working.value ? desk.stageView : 'history',
    })
    if (token === patchId) desk.patch = p
  } catch (e) {
    if (token === patchId) desk.error.patch = userError(e)
  } finally {
    if (token === patchId) desk.pending.patch = false
  }
}
export function setDiffMode(split: boolean) {
  desk.split = split
  localStorage.setItem('compare', split ? 'split' : 'inline')
}
export function fileStep(d: number) {
  const list = fileLayout.value.files
  const i = list.findIndex((f) => f.path === desk.file)
  if (list[i + d]) viewFile(list[i + d].path)
}
function selection() {
  return {
    path: current.value!.tree!.path,
    branch: desk.working!.branch,
    stamp: desk.working!.stamp,
    files: [...selected.value],
    staged: edits.value.stage,
  }
}
export function fingerprint() {
  return (
    desk.working?.stamp + ' ' + JSON.stringify([...selected.value].sort()) + ' ' + edits.value.stage
  )
}
export async function generate() {
  if (
    desk.busy ||
    prefs.value?.aiDisabled ||
    reason.value ||
    riskySelection.value ||
    desk.tab !== 'work'
  )
    return
  const target = edits.value,
    sig = fingerprint(),
    was = target.text,
    wasStamp = target.aiStamp
  target.dirty = true
  desk.generatingKey = draftKey()
  try {
    const m = await write<string>('生成提交说明', 'draft', { selection: selection() }, true)
    if (target.text !== was) {
      target.previous = m
      target.previousStamp = sig
      notify('已保留手写内容，可用输入框旁的还原按钮查看 AI 草稿。')
      return
    }
    target.previous = was
    target.previousStamp = wasStamp
    target.text = m
    target.aiStamp = sig
    if (target !== edits.value) notify('提交说明已填入原工作树。', 'success')
  } catch (e) {
    fail(e)
  } finally {
    desk.generatingKey = ''
  }
}
export async function commit(alsoPush = edits.value.previewPush) {
  if (
    desk.busy ||
    commitBlock.value ||
    invalidMessage.value ||
    !edits.value.text.trim() ||
    desk.tab !== 'work'
  )
    return
  const key = draftKey(),
    epoch = desk.epoch,
    e = current.value!,
    sel = selection(),
    message = edits.value.text
  try {
    const oid = await write<string>('提交更改', 'commit', { selection: sel, message })
    drafts.remove(key)
    notify('已提交至 ' + sel.branch + ' · ' + oidShort(oid), 'success', '查看提交', () => {
      if (epoch !== desk.epoch) return
      const t = entries.value.find((v) => v.key === e.key && v.name === sel.branch)
      if (t) choose(t, 'history', true, true)
    })
    await refresh()
    if (epoch !== desk.epoch) return
    if (alsoPush) {
      const ref = locals.value.find((v) => v.name === sel.branch)
      if (ref) dialog('sync', ref, 'push')
    } else if (
      current.value?.key === e.key &&
      desk.tab === 'work' &&
      !hasChanges.value &&
      current.value
    )
      await choose(current.value, 'history', false, true)
  } catch (e) {
    fail(e)
    await refresh()
  }
}
export async function fetchNow(remote = desk.remote) {
  if (!remote) {
    settings('remote')
    return
  }
  try {
    await write('获取远程更新', 'fetch', { remote })
    notify('已更新 ' + remote + ' 的远程跟踪分支。', 'success')
    await refresh()
  } catch (e) {
    fail(e)
  }
}
export function sync(direction: 'push' | 'pull', e = current.value) {
  if (!e || desk.busy) return
  if (e.type === 'remote') {
    dialog('track', e)
    return
  }
  if (!remotes.value.length) {
    settings('remote')
    return
  }
  dialog('sync', e, direction)
}
export function branchLabel(e: Entry) {
  const t = e.tree
  if (e.type === 'remote') return '远程跟踪分支'
  if (e.type === 'local') return e.branch?.upstream ? '上游 ' + e.branch.upstream : '本地分支'
  if (!t) return ''
  return (
    t.info?.title ||
    (t.main
      ? '主工作树'
      : t.info?.base
        ? '基于 ' + pretty(t.info.base)
        : '工作树 · ' + t.path.split('/').pop())
  )
}
export function branchFor(name: string) {
  return locals.value.find((e) => e.ref === local(name))
}
