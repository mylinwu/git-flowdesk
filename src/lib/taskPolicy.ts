import { defaultTarget, local, pretty, protectedName } from './format'
import type { Entry, Snapshot } from './types'

// 仅基于快照给出建议。没有网络请求、仓库写入或窗口依赖，适用于总览、侧栏与快速操作。
export type Action =
  | 'track'
  | 'inspect'
  | 'open'
  | 'changes'
  | 'sync'
  | 'back'
  | 'test'
  | 'pushTest'
  | 'clean'
  | 'new'
  | 'pull'
  | 'merge'
  | 'edit'
export interface TaskInfo {
  status: string
  label: string
  action: Action
  tone: 'attention' | 'working' | 'ok' | 'normal'
  target: string
  entry: Entry
}
export function decide(s: Snapshot, entry: Entry): TaskInfo {
  const branch = (name: string) => s.branches.find((b) => b.reference === local(name))
  const tree = entry.tree,
    target = defaultTarget(s, tree)
  function task(
    status: string,
    label: string,
    action: Action,
    tone: TaskInfo['tone'] = 'normal',
  ): TaskInfo {
    return { status, label, action, tone, target, entry }
  }
  if (entry.type === 'remote') return task('远程分支', '创建本地跟踪分支', 'track')
  if (!tree) {
    if (entry.branch?.behind && !protectedName(entry.name))
      return task(entry.branch.ahead ? '已与上游分叉' : '落后上游', '预览拉取', 'pull', 'attention')
    if (protectedName(entry.name))
      return entry.branch?.behind
        ? task('落后上游', '预览拉取', 'pull', 'attention')
        : task('受保护', '从此新建工作树', 'new')
    if (['dev', 'test', 'prod'].includes(entry.name)) return task('集成分支', '合并到此分支', 'merge')
    if (entry.name.startsWith('wt/')) return task('没有关联工作树', '为此分支创建工作树', 'new')
    if (target && entry.name !== target && branch(target)?.oid !== entry.oid)
      return task('本地分支', '预检合入 ' + target, 'test', 'working')
    return task('本地分支', '为此分支创建工作树', 'new')
  }
  if (tree.missing || tree.problem) return task('目录异常', '查看详情', 'inspect', 'attention')
  if (tree.locked) return task('已锁定', '查看详情', 'inspect')
  if (!tree.branch) return task('游离 HEAD', '查看更改', 'changes', 'attention')
  if (tree.unmerged) return task('存在冲突', '处理冲突', 'changes', 'attention')
  if (tree.operation === 'MERGE_HEAD') return task('合并待完成', '查看合并提交', 'changes', 'attention')
  if (tree.operation) return task('Git 操作未结束', '查看更改', 'changes', 'attention')
  if (tree.count)
    return task(
      tree.count + ' 个更改',
      protectedName(tree.branch) ? '查看更改' : '查看并提交',
      'changes',
      'working',
    )
  if (entry.branch?.behind && !protectedName(entry.name))
    return task(
      entry.branch.ahead ? '已与上游分叉' : '落后上游 ' + entry.branch.behind + ' 个提交',
      '预览拉取',
      'pull',
      'attention',
    )
  if (tree.behindMaster && s.primaryRef && s.primaryRef !== entry.ref)
    return task(
      '落后主干 ' + tree.behindMaster + ' 个提交',
      '同步 ' + pretty(s.primaryRef),
      'sync',
      'attention',
    )
  if (protectedName(tree.branch))
    return entry.branch?.behind
      ? task('落后上游 ' + entry.branch.behind + ' 个提交', '预览拉取', 'pull', 'attention')
      : task('受保护', '新建工作树', 'new')
  if (['test', 'prod', 'dev'].includes(tree.branch.toLowerCase()))
    return task('集成分支', '选择来源', 'merge')
  if (tree.branch.startsWith('wt/') && !tree.info)
    return task('未指定去向', '关联任务分支', 'edit', 'attention')
  if (tree.info?.back && !branch(tree.info.back))
    return task('合回分支缺失', '重新指定去向', 'edit', 'attention')
  if (tree.info?.base && tree.info.baseOid === tree.oid)
    return task('尚无新提交', '打开工作目录', 'open')
  if (tree.info?.back && !tree.integrated)
    return task('待合回', '合回 ' + tree.info.back, 'back', 'working')
  if (tree.localTest && !tree.tested && target && Object.keys(s.remotes).length > 0) {
    const dest = branch(target)
    if (dest && (dest.ahead || !dest.upstream || dest.gone))
      return task('已合入本地 ' + target, '推送 ' + target, 'pushTest', 'working')
  }
  if ((tree.tested || tree.localTest) && target)
    return tree.main
      ? task((tree.tested ? '远程已包含 ' : '已合入本地 ') + target, '打开工作目录', 'open', 'ok')
      : task((tree.tested ? '远程已包含 ' : '已合入本地 ') + target, '检查清理', 'clean', 'ok')
  if (!target && (tree.info?.target || s.repo.prefs.target))
    return task('提测分支缺失', '重新指定去向', 'edit', 'attention')
  if (target && target !== tree.branch)
    return task(
      tree.info?.back && tree.integrated ? '已合回' : '待提测',
      (tree.info?.back && tree.integrated ? '继续合入 ' : '合入 ') + target,
      'test',
      'working',
    )
  return task('工作树干净', '打开目录', 'open')
}

export interface Milestone {
  label: string
  branch: string
  phase: 'done' | 'next' | 'later'
}

export function milestones(task: TaskInfo, hasRemote: boolean): Milestone[] {
  const { entry, action, target } = task
  const tree = entry.tree
  if (
    !tree?.branch ||
    protectedName(tree.branch) ||
    ['dev', 'test', 'prod'].includes(tree.branch.toLowerCase()) ||
    ['inspect', 'edit'].includes(action) ||
    !entry.oid
  )
    return []
  const steps: { label: string; branch: string; action: Action }[] = []
  steps.push({
    label: tree.unmerged ? '解决冲突' : tree.operation ? '完成合并' : '提交',
    branch: entry.name,
    action: 'changes',
  })
  if (action === 'sync') steps.push({ label: '同步主干', branch: '', action: 'sync' })
  if (action === 'pull')
    steps.push({ label: '同步上游', branch: entry.branch?.upstream || '', action: 'pull' })
  if (tree.info?.back) steps.push({ label: '合回', branch: tree.info.back, action: 'back' })
  if (target && target !== entry.name) {
    steps.push({ label: '提测', branch: target, action: 'test' })
    if (hasRemote) steps.push({ label: '推送', branch: target, action: 'pushTest' })
  }
  if (!tree.main && (target || tree.info?.back))
    steps.push({ label: '清理', branch: '', action: 'clean' })
  // 主工作树永不推荐清理。没有新提交时，仍从开发阶段开始。
  const next =
    action === 'open'
      ? task.tone === 'ok'
        ? steps.length
        : 0
      : steps.findIndex((step) => step.action === action)
  if (next < 0 || steps.length < 2) return []
  return steps.map(({ label, branch }, i) => ({
    label,
    branch,
    phase: i < next ? 'done' : i === next ? 'next' : 'later',
  }))
}
