import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Branch, Change, Snapshot, Tree, Work } from '../src/lib/types'
import { defaultTarget, local, protectedName, refEntry, stateOf, treeEntry } from '../src/lib/format'
import {
  branchFor,
  choose,
  commit,
  travel,
  usePreviousDraft,
  entries,
  commitBlock,
  desk,
  edits,
  generate,
  invalidMessage,
  loadWork,
  resumeDraft,
  shelveDraft,
  riskySelection,
  selected,
  toggleFiles,
} from '../src/lib/desk'
import { describe as describeTask, nextAction, taskList } from '../src/lib/tasks'
import { milestones } from '../src/lib/taskPolicy'
import { destinations, matchCommand } from '../src/lib/search'
import { referenceFor, compareTarget } from '../src/lib/comparison'
import {
  flow,
  moveSource,
  resetFlow,
  reverse,
  startMerge,
  toggleSource,
  updateMode,
  updateTarget,
  chooseUntrackedRemote,
} from '../src/lib/merge'

const mock = vi.hoisted(() => {
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: vi.fn() })
  vi.stubGlobal('window', { clearTimeout, setTimeout: () => 1 })
  return { rpc: vi.fn() }
})
vi.mock('../src/lib/api', () => ({ rpc: mock.rpc, uid: () => 'example' }))

function branch(name: string, remote = false): Branch {
  return {
    name,
    reference: remote ? 'refs/remotes/' + name : local(name),
    oid: name.padEnd(40, '0'),
    remote,
    upstream: '',
    ahead: 0,
    behind: 0,
    gone: false,
    subject: '',
    ts: 100,
  }
}
function fixture(): Snapshot {
  const branches = ['master', 'test', 'dev', 'prod', 'feature/export', 'wt/export', 'fix/login'].map(
    (n) => branch(n),
  )
  branches.push(branch('origin/master', true))
  const tree: Tree = {
    branch: 'wt/export',
    path: '/tasks/export',
    oid: branches[5].oid,
    main: false,
    missing: false,
    locked: false,
    problem: '',
    count: 0,
    unmerged: false,
    behindMaster: 0,
    inferredBase: '',
    integrated: false,
    tested: false,
    localTest: false,
    info: {
      title: '订单导出',
      path: '/tasks/export',
      branch: 'wt/export',
      base: local('feature/export'),
      baseOid: branches[4].oid,
      back: 'feature/export',
      target: 'dev',
      shared: '',
      created: '',
    },
  }
  return {
    branches,
    trees: [tree],
    primaryRef: local('master'),
    defaultRef: 'master',
    remotes: { origin: 'https://git.example.invalid/a' },
    orphanJobs: [],
    repo: {
      id: 'demo',
      name: 'demo',
      root: '/repo',
      common: '/repo/.git',
      works: [tree.info!],
      records: [],
      lastFetch: '',
      prefs: {
        target: 'test',
        mode: 'local',
        editor: '',
        prodMode: 'pr',
        agentMode: 'auto',
        prompt: '',
        share: true,
        refresh: true,
      },
    },
  }
}
let index = 0
let s: Snapshot, t: Tree
function entry() {
  return treeEntry(t, s)
}
beforeEach(() => {
  mock.rpc.mockReset()
  resetFlow()
  desk.epoch++
  desk.id = 'lab' + ++index
  desk.snap = fixture()
  s = desk.snap
  t = s.trees[0]
  desk.key = entry().key
  desk.busy = ''
  desk.dialog = ''
  desk.working = undefined
  desk.panel = 'inspect'
  desk.previous = []
  desk.forward = []
  desk.visited = []
})
describe('不移动 HEAD 的导航', () => {
  it('快速前往合并同名分支和工作树，支持按中文标题、多个词以及路径搜索', () => {
    const find = (q: string) => destinations(entries.value, [], desk.key, q).map((x) => x.entry)
    expect(find('wt/export')).toHaveLength(1)
    expect(find('wt/export')[0].type).toBe('tree')
    expect(find('订单 EXPORT')[0].name).toBe(t.branch)
    expect(find('/tasks/')[0].name).toBe(t.branch)
    expect(find('origin/master')[0].type).toBe('remote')
    expect(matchCommand('分支比较 diff', '比较 DIF')).toBe(true)
  })
  it('任务默认与合回分支比较，主干和远程不能作为合并写入目标', () => {
    expect(referenceFor(entry(), s)).toBe(local('feature/export'))
    expect(compareTarget(local('master'))).toBeUndefined()
    expect(compareTarget('refs/remotes/origin/master')).toBeUndefined()
    expect(compareTarget(local('test'))?.name).toBe('test')
    expect(referenceFor(refEntry(s.branches.at(-1)!), s)).toBe(local('master'))
  })
  it('后退和前进恢复文件选择及草稿，新的查看路径舍弃旧的前进历史', async () => {
    const w = work(change('a.ts'), change('b.ts'))
    mock.rpc.mockImplementation(async (op: string) =>
      op === 'working' ? w : op === 'history' ? [] : { content: '' },
    )
    await choose(entry(), 'work')
    edits.value.text = 'feat: 保留选择'
    toggleFiles(['a.ts'])
    await choose(branchFor('test')!)
    await travel('previous')
    expect(desk.tab).toBe('work')
    expect(edits.value.text).toBe('feat: 保留选择')
    expect(selected.value).toEqual(['a.ts'])
    await travel('forward')
    expect(desk.key).toBe(local('test'))
    await travel('previous')
    await choose(branchFor('master')!)
    expect(desk.forward).toEqual([])
    expect(mock.rpc.mock.calls.every((c) => ['history', 'working', 'patch'].includes(c[0]))).toBe(true)
  })
})

describe('任务状态及下一步', () => {
  it('路线只标出一个下一步，合回、提测、推送和清理逐步推进', () => {
    const path = () => milestones(describeTask(entry()), true)
    expect(path().map((s) => s.label)).toEqual(['提交', '合回', '提测', '推送', '清理'])
    expect(path().map((s) => s.phase)).toEqual(['done', 'next', 'later', 'later', 'later'])
    t.integrated = true
    expect(path().find((s) => s.phase === 'next')?.branch).toBe('dev')
    t.operation = 'MERGE_HEAD'
    expect(describeTask(entry()).action).toBe('changes')
    expect(stateOf(t)[0]).toBe('待合并提交')
    t.operation = ''
    t.count = 2
    expect(path().find((s) => s.phase === 'next')?.label).toBe('提交')
  })
  it('落后已知上游时不建议把旧代码提测', () => {
    entry().branch!.behind = 1
    expect(describeTask(entry()).action).toBe('pull')
    entry().branch!.ahead = 2
    expect(describeTask(entry()).status).toContain('分叉')
    t.count = 2
    expect(describeTask(entry()).action).toBe('changes')
  })
  it('本地提测目标未跟踪上游时，先预览推送，主工作树已提测时不重复推荐合并', () => {
    t.localTest = true
    t.integrated = true
    expect(describeTask(entry()).action).toBe('pushTest')
    t.main = true
    t.tested = true
    expect(describeTask(entry()).action).toBe('open')
    t.main = false
    t.info = undefined
    t.branch = 'prod'
    expect(describeTask(entry()).action).toBe('merge')
  })
  it('明确选择的任务目标优先，缺失时不悄悄改道', () => {
    expect(defaultTarget(s, t)).toBe('dev')
    expect(defaultTarget(s)).toBe('test')
    s.branches = s.branches.filter((b) => b.name !== 'dev')
    expect(defaultTarget(s, t)).toBe('')
    t.integrated = true
    expect(describeTask(entry()).action).toBe('edit')
    t.info!.target = 'prod'
    expect(defaultTarget(s, t)).toBe('')
  })
  it('主干名不区分大小写，远程同名分支仍须创建跟踪', () => {
    expect(protectedName('MaIn')).toBe(true)
    expect(describeTask(branchFor('master')!).action).toBe('new')
    expect(describeTask(refEntry(s.branches.at(-1)!)).action).toBe('track')
    expect(describeTask(branchFor('prod')!).action).toBe('merge')
  })
  it('有改动时任务总览和提交面板都先处理改动，不提示合并过时提交', () => {
    t.count = 2
    expect(nextAction.value?.action).toBe('changes')
    expect(taskList.value[0].action).toEqual(nextAction.value?.action)
    t.unmerged = true
    expect(stateOf(t)[0]).toBe('有冲突')
    expect(nextAction.value?.tone).toBe('attention')
    t.locked = true
    expect(nextAction.value?.action).toBe('inspect')
  })
  it('任务先合回，再由任务分支提测，最后才建议清理', () => {
    expect(nextAction.value?.action).toBe('back')
    t.integrated = true
    expect(nextAction.value?.action).toBe('test')
    t.localTest = true
    branchFor('dev')!.branch!.ahead = 1
    expect(nextAction.value?.action).toBe('pushTest')
    t.tested = true
    expect(nextAction.value?.action).toBe('clean')
    t.main = true
    expect(nextAction.value?.action).not.toBe('clean')
  })
  it('临时分支缺少关联时不越过源头直接提测', () => {
    t.info = undefined
    expect(nextAction.value?.action).toBe('edit')
    t.behindMaster = 1
    expect(nextAction.value?.action).toBe('sync')
  })
})
describe('合并预览', () => {
  it('只有一个上游时保持原交互，无上游的多远程分支等待明确选择，换目标后失效', () => {
    s.remotes.qa = 'https://example.invalid/qa'
    startMerge(entry(), 'back')
    updateMode('push')
    expect(flow.state).toBe('draft')
    chooseUntrackedRemote('missing')
    expect(flow.state).toBe('draft')
    chooseUntrackedRemote('qa')
    expect(flow.request.untrackedRemote).toBe('qa')
    expect(flow.state).toBe('planning')
    updateTarget('test')
    expect(flow.state).toBe('draft')
    expect(flow.request.untrackedRemote).toBeUndefined()
    branchFor('test')!.branch!.upstream = 'origin/test'
    updateTarget('test')
    expect(flow.state).toBe('planning')
  })
  it('集成分支从请求入口打开时固定为目标，保留显式拖放方向', () => {
    for (const name of ['prod', 'test', 'dev']) {
      startMerge(branchFor(name))
      expect(flow.request.target).toBe(name)
      expect(flow.request.sources).toEqual([])
      expect(flow.opened).toBe('source')
    }
    startMerge(branchFor('dev'), 'merge', 'test')
    expect(flow.request.sources).toEqual([local('dev')])
    expect(flow.request.target).toBe('test')
  })
  it('合回后沿用原提测目标并选择正确来源', () => {
    startMerge(entry())
    expect(flow.request).toEqual({
      sources: [local('wt/export')],
      target: 'feature/export',
      mode: 'local',
    })
    t.integrated = true
    startMerge(entry())
    expect(flow.request).toEqual({ sources: [local('feature/export')], target: 'dev', mode: 'local' })
  })
  it('选择生产分支使用独立偏好，保持来源顺序，目标变化清空旧预检', () => {
    startMerge(branchFor('feature/export'))
    updateMode('push')
    flow.state = 'ready'
    updateTarget('prod')
    expect(flow.request.mode).toBe('pr')
    expect(flow.state).toBe('planning')
    toggleSource(local('fix/login'))
    moveSource(1, -1)
    expect(flow.request.sources).toEqual([local('fix/login'), local('feature/export')])
    toggleSource(local('feature/export'))
    expect(flow.request.sources).toEqual([local('fix/login')])
  })
  it('保护主干不能反转为合并目标，目标可用时可交换方向', () => {
    startMerge(branchFor('fix/login'), 'base')
    reverse()
    expect(flow.request.target).toBe('fix/login')
    startMerge(branchFor('feature/export'), 'merge', 'test')
    reverse()
    expect(flow.request).toEqual({ sources: [local('test')], target: 'feature/export', mode: 'local' })
    startMerge(branchFor('feature/export'), 'merge', 'master')
    expect(flow.request.target).toBe('')
  })
  it('后台运行和等待确认时，新的点击不会替换合并任务', () => {
    startMerge(entry())
    for (const stage of ['running', 'review'] as const) {
      flow.state = stage
      startMerge(branchFor('dev'))
      expect(flow.request.target).toBe('feature/export')
      expect(flow.state).toBe(stage)
    }
  })
})
function change(path: string, props: Partial<Change> = {}): Change {
  return {
    path,
    stage: '',
    work: 'M',
    sensitive: false,
    status: 'M',
    plus: 0,
    minus: 0,
    binary: false,
    ...props,
  }
}
function work(...files: Change[]): Work {
  return { branch: t.branch, oid: t.oid, files, stamp: 'demo' + files.length, mergeHead: '', busy: '' }
}
function serve(w: Work) {
  mock.rpc.mockImplementation(async (op: string) =>
    op === 'working'
      ? w
      : op === 'draft'
        ? 'feat: 导出数据'
        : { content: '', binary: false, truncated: false },
  )
}
describe('选区和提交说明', () => {
  it('保留的搁置多次取回后仍有最初的说明与选区', async () => {
    serve(work(change('one'), change('two')))
    await choose(entry(), 'work')
    const site = { path: t.path, branch: t.branch, stamp: 'v1' }
    edits.value.text = 'feat: 最初的草稿'
    toggleFiles(['one'])
    shelveDraft(site, 'first')
    resumeDraft({ site, oid: 'first', remove: false })
    edits.value.text = 'fix: 切换到另一件事'
    toggleFiles(['two'])
    shelveDraft(site, 'second')
    resumeDraft({ site, oid: 'first', remove: true })
    expect(edits.value.text).toBe('feat: 最初的草稿')
    expect(selected.value).toEqual(['one'])
    resumeDraft({ site, oid: 'second', remove: true })
    expect(edits.value.text).toBe('feat: 最初的草稿')
  })
  it('跨仓库出现相同的搁置 ID 时，提交说明和选区仍属于各自的仓库', async () => {
    const repo = desk.id
    const site = { path: t.path, branch: t.branch, stamp: 'v2' }
    serve(work(change('one')))
    await choose(entry(), 'work')
    edits.value.text = 'feat: 第一份草稿'
    shelveDraft(site, 'same')
    desk.id = repo + '-another'
    await loadWork()
    edits.value.text = 'fix: 第二份草稿'
    shelveDraft(site, 'same')
    resumeDraft({ site, oid: 'same', remove: true })
    expect(edits.value.text).toBe('fix: 第二份草稿')
    desk.id = repo
    resumeDraft({ site, oid: 'same', remove: true })
    expect(edits.value.text).toBe('feat: 第一份草稿')
  })
  it('选区变化时快捷提交也会被拦住，切回上次 AI 草稿会恢复它原来的范围', async () => {
    serve(work(change('one'), change('two')))
    await choose(entry(), 'work')
    await generate()
    toggleFiles(['one'])
    expect(commitBlock.value).toContain('选区')
    await commit()
    expect(mock.rpc.mock.calls.some((c) => c[0] === 'commit')).toBe(false)
    await generate()
    expect(commitBlock.value).toBe('')
    usePreviousDraft()
    expect(commitBlock.value).toContain('选区')
    toggleFiles(['one', 'two'])
    expect(commitBlock.value).toBe('')
  })
  it('避开敏感文件，生成只发选中路径，新增文件不会混入现有说明', async () => {
    const w = work(change('export.ts'), change('.env', { sensitive: true }))
    serve(w)
    await choose(entry(), 'work')
    expect(selected.value).toEqual(['export.ts'])
    await generate()
    expect(edits.value.text).toBe('feat: 导出数据')
    expect(mock.rpc.mock.calls.find((call) => call[0] === 'draft')?.[2].selection.files).toEqual([
      'export.ts',
    ])
    expect(desk.dialog).toBe('')
    serve(work(...w.files, change('extra.ts')))
    await loadWork()
    expect(selected.value).toEqual(['export.ts'])
    toggleFiles(['.env'])
    expect(riskySelection.value).toBe(true)
    await generate()
    expect(mock.rpc.mock.calls.filter((call) => call[0] === 'draft')).toHaveLength(1)
  })
  it('部分暂存文件优先提交暂存版本，完整文件模式禁止覆盖', async () => {
    serve(work(change('one', { stage: 'M', work: 'M' }), change('two')))
    await choose(entry(), 'work')
    expect(edits.value.stage).toBe(true)
    expect(selected.value).toEqual(['one'])
    edits.value.stage = false
    toggleFiles(['one'])
    expect(commitBlock.value).toContain('部分暂存')
    toggleFiles(['two'])
    expect(commitBlock.value).toBe('')
  })
  it('支持标准 type(scope)! 与正文，拒绝空作用域和没有摘要的内容', async () => {
    serve(work(change('src/a.ts')))
    await choose(entry(), 'work')
    for (const msg of [
      'feat: 新增导出',
      'refactor(order)!: 重命名字段\n\n导出兼容新接口',
      'build(ci): 更新依赖',
    ]) {
      edits.value.text = msg
      expect(invalidMessage.value).toBe(false)
    }
    for (const msg of ['改好了', 'fix: ', 'fix(  ): 变更', 'fix(): 改动', 'feat(scope):bad']) {
      edits.value.text = msg
      expect(invalidMessage.value).toBe(true)
    }
  })
  it('生成期间手工输入的说明优先保留，AI 草稿可以交换', async () => {
    serve(work(change('src/a.ts')))
    await choose(entry(), 'work')
    const draft = generate()
    edits.value.text = 'fix: 自己输入的说明'
    await draft
    expect(edits.value.text).toBe('fix: 自己输入的说明')
    expect(edits.value.previous).toBe('feat: 导出数据')
  })
})
