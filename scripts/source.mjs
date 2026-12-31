/**
 * 按 Git 清单检查路径和内容。常规交付要求工作区干净，本地预览也不会修改索引或历史。
 */
import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, lstatSync, realpathSync } from 'node:fs'
import { writeZip } from './archive.mjs'
import { join, resolve } from 'node:path'
import { paths } from './privacy.mjs'

const git = (...args) =>
  execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, windowsHide: true })
const version = JSON.parse(readFileSync('package.json', 'utf8')).version
if (!/^\d+\.\d+\.\d+$/.test(version)) throw Error('候选版版本号不合法')
const preview = process.argv.includes('--workspace')
if (!preview && git('status', '--porcelain=v1', '--untracked-files=normal').length) {
  throw Error('打包只使用已提交的源码。请先确认并处理未提交的文件。')
}
const known = [
  /^(?:\.gitignore|\.gitattributes|\.prettierrc|\.editorconfig|README\.md|CHANGELOG\.md|CONTRIBUTING\.md|SECURITY\.md|CODE_OF_CONDUCT\.md|THIRD_PARTY\.md|LICENSE(?:\.md|\.txt)?|NOTICE(?:\.md|\.txt)?|index\.html|package\.json|pnpm-lock\.yaml|tsconfig\.json|vite\.config\.ts|vitest\.config\.ts)$/,
  /^\.github\/(?:ISSUE_TEMPLATE\/[\w-]+\.yml|workflows\/verify\.yml|PULL_REQUEST_TEMPLATE\.md)$/,
  /^src\/[\w./-]+\.(?:ts|vue|css|svg)$/,
  /^src-tauri\/(?:build\.rs|Cargo\.(?:toml|lock)|tauri\.conf\.json|capabilities\/default\.json|src\/[\w/-]+\.rs|icons\/[\w@-]+\.(?:png|ico|icns))$/,
  /^(?:scripts|tests)\/[\w.-]+\.(?:mjs|test\.ts)$/,
  /^third-party\/[\w.-]+\.txt$/,
  /^docs\/(?:(?:技术设计|使用指南|快速开始|验证记录|架构与交互决策)\.md|实机导览\.html|screenshots\/[a-z-]+\.png)$/,
]
const ignored = /^docs\/(?:interaction\/|开源发布计划\.md$|原型索引\.md$|archive\/)/
const files = []
const root = realpathSync('.')
for (const name of git('ls-files', '--cached', '--others', '--exclude-standard', '-z')
  .split('\0')
  .filter(Boolean)) {
  if (ignored.test(name)) continue
  if (
    !known.some((re) => re.test(name)) ||
    name.split('/').includes('..') ||
    !lstatSync(name).isFile() ||
    realpathSync(name) !== resolve(root, name)
  )
    throw Error('请检查新增路径并决定是否公开 ' + name)
  if (!/\.(?:png|icns|ico)$/.test(name)) {
    const content = readFileSync(name, 'utf8')
    const local = paths.some((p) =>
      [p, p.replaceAll('\\', '/'), p.replaceAll('\\', '\\\\')].some((prefix) =>
        content.includes(prefix),
      ),
    )
    const secret =
      /(?:-----BEGIN (?:[A-Z ]+ )?PRIVATE KEY-----|(?:ghp_|github_pat_|sk-proj-|xox[bp]-)[\w-]{20,}|https?:\/\/[^\s/:]+:[^\s/@]+@|[A-Z]:[\\/]Users[\\/][^'"\\/\s]+[\\/]|[A-Z]:[\\/]Works[\\/])/i.test(
        content,
      )
    if (local || secret) throw Error('可能含有本地路径或凭据，请人工核查 ' + name)
  }
  files.push(name)
}
for (const required of [
  'README.md',
  'SECURITY.md',
  'CONTRIBUTING.md',
  '.github/workflows/verify.yml',
  'src-tauri/Cargo.lock',
  'pnpm-lock.yaml',
  'docs/实机导览.html',
]) {
  if (!files.includes(required)) throw Error('缺少必要文件 ' + required)
}
const notices = files.some((f) => /^LICENSE(?:\.md|\.txt)?$/.test(f))
if (!notices) console.warn('待负责人确定项目许可证。本地源码候选包不能作为已授权的开源版本发布。')
const dest = join('release', version)
mkdirSync(dest, { recursive: true })
const output = join(dest, 'FlowDesk-' + version + '-source.zip')
if (preview) console.warn('本地预览包含当前修改，未创建 Git 提交。')
writeZip(output, files.sort(), root, 'FlowDesk-' + version + '/')
console.log(
  '✓ 导出 ' + files.length + ' 个受控文件，不含 Git 历史、实验仓库、历史交互稿及本机产物。',
  output,
)
