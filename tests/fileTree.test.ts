import { describe, expect, it } from 'vitest'
import { fileMatches } from '../src/lib/search'
import { layoutOf, expandedRows, selectionIndex } from '../src/lib/fileTree'
import type { Change } from '../src/lib/types'

function file(path: string, options: Partial<Change> = {}): Change {
  return {
    path,
    status: 'M',
    work: 'M',
    stage: '',
    plus: 0,
    minus: 0,
    binary: false,
    sensitive: false,
    ...options,
  }
}
const paths = [
  'README.md',
  'src/lib/ui/field10.vue',
  'tests/unit/field.vue',
  'src/lib/ui/field2.vue',
  'src/api/request.ts',
  'src/index.ts',
]
const raw = paths.map((p) => file(p))
describe('改动文件树', () => {
  it('默认按目录优先、数字自然排序，压缩无文件的中间路径，不改动原始 Git 路径和顺序', () => {
    const layout = layoutOf(raw)
    expect(layout.tree).toBe(true)
    expect(layout.folders.map((d) => [d.label, d.depth, d.parent])).toEqual([
      ['src', 0, ''],
      ['api', 1, 'src'],
      ['lib/ui', 1, 'src'],
      ['tests/unit', 0, ''],
    ])
    expect(layout.files.map((f) => f.path)).toEqual([
      paths[4],
      paths[3],
      paths[1],
      paths[5],
      paths[2],
      paths[0],
    ])
    expect(layoutOf(raw, false).files.map((f) => f.path)).toEqual(paths)
    expect(layoutOf(raw, false).folders).toEqual([])
  })
  it('折叠父目录不会丢失子目录原有的状态或选择', () => {
    const layout = layoutOf(raw)
    const collapsed = new Set(['src/lib/ui', 'src'])
    expect(expandedRows(layout, collapsed).map((row) => row.path)).toEqual([
      'src',
      'tests/unit',
      paths[2],
      paths[0],
    ])
    collapsed.delete('src')
    expect(expandedRows(layout, collapsed).map((row) => row.path)).toEqual([
      'src',
      'src/api',
      paths[4],
      'src/lib/ui',
      paths[5],
      'tests/unit',
      paths[2],
      paths[0],
    ])
    const idx = selectionIndex(layout.files, [paths[2]])
    const all = idx.toggle(layout.folders[0])
    expect(new Set(all)).toEqual(new Set(paths.slice(1)))
    expect(selectionIndex(layout.files, all).toggle(layout.folders[0])).toEqual([paths[2]])
    expect(expandedRows(layoutOf(raw, false), collapsed).length).toBe(paths.length)
  })
  it('全选与目录只带上可自动选择的文件，三态计数包括特殊文件', () => {
    const layout = layoutOf([
      file('a/.env', { sensitive: true }),
      file('a/u', { status: 'U' }),
      file('a/partial', { stage: 'M' }),
      file('a/ok'),
      file('b/safe'),
      file('c/.env', { sensitive: true }),
    ])
    const [a, b, c] = layout.folders
    const idx = selectionIndex(layout.files, [])
    expect(idx.toggle(a)).toEqual(['a/ok'])
    expect(idx.range(c).disabled).toBe(true)
    const bulk = idx.toggle()
    expect(bulk).toEqual(['a/ok', 'b/safe'])
    const on = selectionIndex(layout.files, bulk)
    expect(on.range(a)).toMatchObject({
      partial: true,
      checked: false,
      skipped: 3,
      size: 4,
      count: 1,
      clear: true,
    })
    expect(on.range(b).checked).toBe(true)
    expect(on.toggle(a)).toEqual(['b/safe'])
    expect(on.toggle()).toEqual([])
    const manual = selectionIndex(layout.files, ['a/.env', 'c/.env'])
    expect(manual.toggle(a)).toEqual(['a/.env', 'c/.env', 'a/ok'])
    expect(manual.toggle(c)).toEqual(['a/.env'])
    expect(selectionIndex([], []).range()).toMatchObject({
      checked: false,
      partial: false,
      disabled: true,
    })
  })
  it('允许目录与删除的同名文件共存，区分大小写、特殊字符、近似前缀和重复文件名', () => {
    const fs = ['src2/中文 [1].ts', 'src', 'Src/X.ts', 'src/X.ts', '__proto__/constructor', 'src/a\\b']
    const layout = layoutOf(fs.map((p) => file(p)))
    const folder = layout.folders.find((d) => d.path === 'src')!
    expect(selectionIndex(layout.files, []).toggle(folder).sort()).toEqual(['src/X.ts', 'src/a\\b'])
    expect(
      expandedRows(layout, new Set(['src']))
        .filter((r) => r.kind === 'file')
        .map((r) => r.path)
        .sort(),
    ).toEqual([fs[0], fs[1], fs[2], fs[4]].sort())
  })
  it('快速定位支持 Windows 路径和多个关键词，完整文件名优先，不修改路径顺序', () => {
    const files = ['src/x.ts/a.ts', 'src/export/x.ts', 'lib/x.ts', '测试/导出 列.ts'].map((p) =>
      file(p),
    )
    expect(fileMatches(files, 'x.TS').map((f) => f.path)).toEqual([
      'src/export/x.ts',
      'lib/x.ts',
      'src/x.ts/a.ts',
    ])
    expect(fileMatches(files, 'src\\export x.ts')).toEqual([files[1]])
    expect(fileMatches(files, '列 测试')).toEqual([files[3]])
    expect(files[0].path).toBe('src/x.ts/a.ts')
  })
  it('大批文件的目录边界和选择互不串扰', () => {
    const fs = Array.from({ length: 4800 }, (_, i) => file('模块' + (i % 120) + '/sub/' + i + '.ts'))
    const tree = layoutOf(fs)
    const idx = selectionIndex(
      tree.files,
      fs.filter((_, i) => i % 2 === 0).map((f) => f.path),
    )
    expect(tree.folders.length).toBe(120)
    expect(idx.range().count).toBe(2400)
    tree.folders.forEach((f, i) => expect(idx.range(f).count).toBe(i % 2 ? 0 : 40))
    expect(expandedRows(tree, new Set(tree.folders.map((f) => f.path))).length).toBe(120)
  })
})
