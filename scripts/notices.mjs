/** 从实际安装的前端生产依赖与 Cargo 的 Windows 解析结果提取署名。所有输出只能带包名和公开来源。 */
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs'
import { resolve, join, dirname } from 'node:path'
import { createHash } from 'node:crypto'
import { checkBinary } from './privacy.mjs'

const read = (path) => readFileSync(path, 'utf8').replace(/\r\n?/g, '\n').trim()
const out = resolve('.artifacts/distribution')
mkdirSync(out, { recursive: true })
const pnpm = process.env.npm_execpath
if (!pnpm || !pnpm.toLowerCase().includes('pnpm')) throw Error('请使用 pnpm notices')
function run(bin, args) {
  return JSON.parse(
    execFileSync(bin, args, { maxBuffer: 128 * 1024 * 1024, encoding: 'utf8', windowsHide: true }),
  )
}
const web = run(process.execPath, [pnpm, 'licenses', 'list', '--prod', '--json'])
const rust = run('cargo', [
  'metadata',
  '--locked',
  '--manifest-path',
  'src-tauri/Cargo.toml',
  '--filter-platform',
  'x86_64-pc-windows-msvc',
  '--format-version',
  '1',
])
const sources = new Map()
const records = []
const texts = new Map()
const shippedLicenses = {
  'alloc-stdlib@0.3.0': 'alloc-stdlib.BSD-3-Clause.txt',
  'tauri-plugin@2.8.1': 'tauri-plugin.MIT.txt',
  'webview2-com@0.39.1': 'webview2-rs.MIT.txt',
  'webview2-com-macros@0.8.1': 'webview2-rs.MIT.txt',
  'webview2-com-sys@0.39.1': 'webview2-rs.MIT.txt',
}
function exact(packageId, license, dir) {
  const candidates = readdirSync(dir, { withFileTypes: true })
    .filter(
      (e) =>
        e.isFile() && /^(licen[cs]e|ofl|unlicense|notice|copying|copyright)([._-]|$)/i.test(e.name),
    )
    .map((e) => join(dir, e.name))
    .sort()
  if (shippedLicenses[packageId] && !candidates.length)
    candidates.push(resolve('third-party', shippedLicenses[packageId]))
  if (packageId === 'selectors@0.41.0' && license === 'MPL-2.0' && !candidates.length) {
    const path = join(
      dirname(rust.packages.find((p) => p.name === 'cssparser').manifest_path),
      'LICENSE',
    )
    if (!read(path).includes('Mozilla Public License Version 2.0')) throw Error('请核查 MPL-2.0 正文')
    candidates.push(path)
  }
  return candidates.map(read).filter(Boolean)
}
function add(ecosystem, name, version, license, folder) {
  const key = name + '@' + version
  const id = ecosystem + ':' + key
  if (sources.has(id)) return
  const url =
    ecosystem === 'npm'
      ? 'https://www.npmjs.com/package/' + name + '/v/' + version
      : 'https://crates.io/crates/' + name + '/' + version
  const entry = { ecosystem, name, version, license: license || '待核对', url, texts: [] }
  sources.set(id, entry)
  for (const text of exact(key, license, folder)) {
    const hash = createHash('sha256').update(text).digest('hex')
    entry.texts.push(hash)
    if (!texts.has(hash)) texts.set(hash, { text, packages: [] })
    texts.get(hash).packages.push(id)
  }
  records.push(entry)
}
for (const group of Object.values(web)) {
  for (const p of group) {
    for (const dir of p.paths) {
      const pkg = JSON.parse(read(join(dir, 'package.json')))
      add('npm', pkg.name, pkg.version, p.license, dir)
    }
  }
}
for (const p of rust.packages.filter((p) => !!p.source)) {
  if (p.source !== 'registry+https://github.com/rust-lang/crates.io-index')
    throw Error('请为新增的非注册表依赖登记来源')
  add('cargo', p.name, p.version, p.license, dirname(p.manifest_path))
}
const compare = (a, b) => (a === b ? 0 : a < b ? -1 : 1)
records.sort((a, b) =>
  compare(a.ecosystem + '/' + a.name + '@' + a.version, b.ecosystem + '/' + b.name + '@' + b.version),
)
const missing = records.filter((t) => !t.texts.length || t.license === '待核对')
const ns = records.filter((t) => t.ecosystem === 'npm').length
if (!ns || !records.length) throw Error('依赖清单不完整')
const title = 'FlowDesk · 第三方组件、许可与来源'
let notes = [
  title,
  '',
  '本清单包括前端生产依赖与 Windows x64 的 Rust 依赖，可能包含仅在构建时使用的包。',
  '下列链接提供各版本对应的上游源码。组件适用各自的许可，未对 MPL 组件源码做本地修改。',
  '',
  ...records.map(
    (t) => t.ecosystem + ':' + t.name + '@' + t.version + ' · ' + t.license + '\n' + t.url,
  ),
  '',
].join('\n')
for (const [hash, entry] of [...texts].sort(([a], [b]) => compare(a, b))) {
  notes +=
    '\n' +
    '='.repeat(72) +
    '\n' +
    entry.packages.sort().join(', ') +
    '\nSHA-256 ' +
    hash +
    '\n\n' +
    entry.text +
    '\n'
}
const files = {
  'THIRD_PARTY_NOTICES.txt': notes,
  'dependencies.json': JSON.stringify(records, null, 2) + '\n',
}
for (const [file, content] of Object.entries(files)) {
  checkBinary(Buffer.from(content))
  writeFileSync(join(out, file), content, 'utf8')
}
console.log(
  '已核对 ' +
    ns +
    ' 项 npm 依赖、' +
    (records.length - ns) +
    ' 项 Cargo 依赖，归集 ' +
    texts.size +
    ' 份不同的声明。',
)
if (missing.length) {
  throw Error('尚需补充许可文件或标识 ' + missing.map((t) => t.name + '@' + t.version).join(', '))
}
