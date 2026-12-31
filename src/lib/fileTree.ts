import type { Change } from './types'

interface PathRow {
  path: string
  depth: number
  parent: string
}
export interface FolderRow extends PathRow {
  kind: 'folder'
  label: string
  start: number
  end: number
  after: number
}
interface FileRow extends PathRow {
  kind: 'file'
  file: Change
}
export type TreeRow = FolderRow | FileRow
export type FileLayout = { tree: boolean; rows: TreeRow[]; files: Change[]; folders: FolderRow[] }
interface Dir {
  name: string
  path: string
  subdirs: Map<string, Dir>
  files: Change[]
}
function directory(name: string, path: string): Dir {
  return { name, path, subdirs: new Map(), files: [] }
}
const order = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' })
const leafRow = (file: Change, parent = '', depth = 0): FileRow => ({
  kind: 'file',
  path: file.path,
  file,
  parent,
  depth,
})

// 文件和同名目录可同时出现在一次文件转目录的差异中。路径只按 Git 的 / 分隔，绝不修改原始路径。
export function layoutOf(input: Change[], tree = true): FileLayout {
  if (!tree) return { tree, rows: input.map((f) => leafRow(f)), files: input, folders: [] }
  const root = directory('', '')
  for (const file of input) {
    let parent = root
    const pieces = file.path.split('/')
    for (const name of pieces.slice(0, -1)) {
      let child = parent.subdirs.get(name)
      if (!child) {
        child = directory(name, parent.path ? parent.path + '/' + name : name)
        parent.subdirs.set(name, child)
      }
      parent = child
    }
    parent.files.push(file)
  }
  const rows: TreeRow[] = [],
    files: Change[] = [],
    folders: FolderRow[] = []
  function visit(dir: Dir, depth: number) {
    const dirs = [...dir.subdirs.values()].sort((a, b) => order.compare(a.name, b.name))
    for (let child of dirs) {
      // 只有一个子目录且本层没有文件时，像编辑器一样合成 src/order 一行。
      let label = child.name
      while (!child.files.length && child.subdirs.size === 1) {
        child = child.subdirs.values().next().value!
        label += '/' + child.name
      }
      const folder: FolderRow = {
        kind: 'folder',
        path: child.path,
        label,
        depth,
        parent: dir.path,
        start: files.length,
        end: 0,
        after: 0,
      }
      rows.push(folder)
      folders.push(folder)
      visit(child, depth + 1)
      folder.end = files.length
      folder.after = rows.length
    }
    for (const f of dir.files.sort((a, b) => order.compare(a.path, b.path))) {
      rows.push(leafRow(f, dir.path, depth))
      files.push(f)
    }
  }
  visit(root, 0)
  return { tree, rows, files, folders }
}

export function expandedRows(layout: FileLayout, folded: ReadonlySet<string>) {
  if (!folded.size || !layout.tree) return layout.rows
  const rows: TreeRow[] = []
  for (let i = 0; i < layout.rows.length;) {
    const row = layout.rows[i]
    rows.push(row)
    i = row.kind === 'folder' && folded.has(row.path) ? row.after : i + 1
  }
  return rows
}

export function autoSelectable(f: Change) {
  return !f.sensitive && f.status !== 'U' && !(f.stage && f.work)
}

// 按树中连续的文件区间计算选择数。收起目录只改变可见性，不改变提交范围。
export function selectionIndex(files: Change[], selected: readonly string[]) {
  const chosen = new Set(selected)
  const counts = [0],
    eligible = [0],
    pending = [0]
  files.forEach((file, i) => {
    const auto = autoSelectable(file),
      on = chosen.has(file.path)
    counts.push(counts[i] + Number(on))
    eligible.push(eligible[i] + Number(auto))
    pending.push(pending[i] + Number(auto && !on))
  })
  function range(folder?: FolderRow) {
    const from = folder?.start ?? 0,
      to = folder?.end ?? files.length
    const size = to - from,
      count = counts[to] - counts[from]
    const allowed = eligible[to] - eligible[from]
    return {
      count,
      size,
      skipped: size - allowed,
      checked: size > 0 && count === size,
      partial: count > 0 && count < size,
      clear: pending[to] === pending[from],
      disabled: !allowed && !count,
    }
  }
  function toggle(folder?: FolderRow) {
    const result = new Set(chosen)
    const clear = range(folder).clear
    for (let i = folder?.start ?? 0; i < (folder?.end ?? files.length); i++) {
      const f = files[i]
      if (clear) result.delete(f.path)
      else if (autoSelectable(f)) result.add(f.path)
    }
    return [...result]
  }
  return { range, toggle, chosen }
}
