import type { Change, Entry } from './types'
import { local } from './format'

const normalize = (s: string) => s.toLocaleLowerCase().trim()

// 同一分支已经有工作树时只出现一次，始终进入能看更改的工作树。
export function destinations(entries: Entry[], recents: string[], current: string, query: string) {
  const term = normalize(query)
  const terms = term.split(/\s+/).filter(Boolean)
  const byRef = new Map(
    entries.filter((e) => e.tree?.branch && e.type === 'tree').map((e) => [local(e.tree!.branch), e]),
  )
  const rank = new Map(recents.map((key, i) => [key, i]))
  const matches = []
  for (const e of entries) {
    if (e.type === 'local' && byRef.has(e.ref)) continue
    const pos = rank.get(e.key) ?? rank.get(e.ref)
    if (
      !term &&
      (e.key === current ||
        (e.type === 'tree' && current === e.ref) ||
        (e.type !== 'tree' && pos === undefined))
    )
      continue
    const name = normalize(e.name)
    const title = normalize(e.tree?.info?.title || '')
    const text = [name, title, e.ref, e.oid, e.branch?.subject, e.tree?.path]
      .join(' ')
      .toLocaleLowerCase()
    if (!terms.every((part) => text.includes(part))) continue
    const exact = [name, title].some((v) => v === term && v)
    const prefix = term && [name, name.split('/').at(-1), title].some((v) => v?.startsWith(term))
    const priority = exact ? 0 : prefix ? 1 : name.includes(term) || title.includes(term) ? 2 : 3
    const score =
      priority * 1000 + (pos ?? 30) + (e.type === 'remote' ? 70 : e.type === 'local' ? 15 : 0)
    matches.push({ entry: e, score, recent: pos !== undefined })
  }
  return matches.sort((a, b) => a.score - b.score).slice(0, term ? 50 : 5)
}
// 已经加载的改动清单直接参与定位，避免筛选过程缩小或覆盖提交范围。
export function fileMatches(files: Change[], query: string) {
  const text = normalize(query).replaceAll('\\', '/')
  if (!text) return files.slice(0, 60)
  const words = text.split(/\s+/)
  const result = []
  for (const file of files) {
    const path = normalize(file.path)
    if (!words.every((word) => path.includes(word))) continue
    const name = path.slice(path.lastIndexOf('/') + 1)
    const rank =
      path === text ? 0 : name === text ? 1 : name.startsWith(text) ? 2 : name.includes(text) ? 3 : 4
    result.push({ file, rank })
  }
  return result
    .sort((a, b) => a.rank - b.rank)
    .slice(0, 60)
    .map((e) => e.file)
}
export function matchCommand(text: string, term: string) {
  const full = normalize(text)
  return normalize(term)
    .split(/\s+/)
    .every((v) => full.includes(v))
}
