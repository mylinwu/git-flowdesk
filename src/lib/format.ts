import type { Entry, Snapshot, Tree, Branch, Revision } from './types'
export const local = (name: string) => 'refs/heads/' + name
export const pretty = (ref: string) => ref.replace(/^refs\/(heads|remotes)\//, '')
export const oidShort = (s: string) => s?.slice(0, 8)
export const protectedName = (name: string) => ['master', 'main'].includes(name.toLowerCase())
export const leaf = (s: string) => s.split(/[\\/]/).pop() || s
export function shortDate(ts: number, full = false) {
  const d = new Date(ts * 1000)
  if (!ts) return '—'
  const p = (n: number) => String(n).padStart(2, '0')
  return (
    (full ? d.getFullYear() + '-' : '') +
    p(d.getMonth() + 1) +
    '-' +
    p(d.getDate()) +
    ' ' +
    p(d.getHours()) +
    ':' +
    p(d.getMinutes())
  )
}
export function total(fs: { plus: number; minus: number }[]) {
  return fs.reduce((acc, f) => ({ plus: acc.plus + f.plus, minus: acc.minus + f.minus }), {
    plus: 0,
    minus: 0,
  })
}
export function refEntry(b: Branch, s?: Snapshot): Entry {
  return {
    key: b.reference,
    name: b.name,
    ref: b.reference,
    oid: b.oid,
    branch: b,
    type: b.remote ? 'remote' : 'local',
    tree: b.remote ? undefined : s?.trees.find((t) => t.branch === b.name),
  }
}
export function treeEntry(t: Tree, s: Snapshot): Entry {
  const b = s.branches.find((b) => b.reference === local(t.branch))
  return {
    key: 'tree:' + t.path,
    name: t.branch || '游离 · ' + oidShort(t.oid),
    ref: b?.reference || '',
    oid: t.oid,
    branch: b,
    tree: t,
    type: 'tree',
  }
}
export function defaultTarget(s: Snapshot, t?: Tree) {
  const configured = t?.info?.target || s.repo.prefs.target
  // 记住的分支被移除时需要重新选择。不要悄悄把 dev 的任务改送到 test。
  return (
    (configured ? [configured] : ['test', 'dev']).find(
      (n) =>
        !protectedName(n) &&
        n.toLowerCase() !== 'prod' &&
        s.branches.some((b) => b.reference === local(n)),
    ) || ''
  )
}
export function stateOf(t: Tree) {
  if (t.missing || t.problem) return ['不可用', 'warn']
  if (t.locked) return ['已锁定', 'muted']
  if (t.unmerged) return ['有冲突', 'bad']
  if (t.operation) return [t.operation === 'MERGE_HEAD' ? '待合并提交' : '操作未完成', 'warn']
  if (t.sharingWarning) return ['检查依赖', 'warn']
  if (t.count) return [String(t.count), 'active']
  if (t.behindMaster) return ['待同步', 'warn']
  if (t.info?.base && t.info.baseOid === t.oid) return ['就绪', 'muted']
  if (t.info?.back && !t.integrated) return ['待合回', 'active']
  if (t.tested) return ['远程已合入', 'ok']
  if (t.localTest) return ['本地已合入', 'ok']
  if (t.info?.back && t.integrated) return ['已合回', 'ok']
  return ['', '']
}
export function committedLabel(c: Revision) {
  const matched = c.subject.match(/^([a-z]+)(?:\((.*?)\))?!?:\s*(.*)$/)
  return matched
    ? { type: matched[1], subject: matched[3] || c.subject, scope: matched[2] || '' }
    : { type: '', subject: c.subject, scope: '' }
}
export function userError(e: unknown) {
  const message = String(e)
    .replace(/^Error: /, '')
    .trim()
  if (message.includes('Author identity unknown'))
    return '尚未设置 Git 提交人。请先在仓库或 Git 全局配置姓名与邮箱。'
  if (message.includes('Authentication failed') || message.includes('terminal prompts disabled'))
    return 'Git 凭据不可用。请先使用 Git 凭据管理器登录远程仓库。'
  if (message.includes('not a git repository')) return '所选目录不是有效的 Git 工作树。'
  if (message.includes('dubious ownership')) return 'Git 不信任该仓库的所有者。请先确认目录归属。'
  return message
}
