// 在 Tauri 构建成功后整理 Windows 交付物，不安装、不上传、不覆盖其他版本。
import { createHash } from 'node:crypto'
import { writeZip } from './archive.mjs'
import { checkBinary } from './privacy.mjs'
import { readFileSync, copyFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const conf = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'))
const version = conf.version
if (!/^\d+\.\d+\.\d+(-[\w.-]+)?$/.test(version)) throw Error('版本号不合法。')
if (JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).version !== version)
  throw Error('版本不匹配。')
const src = join(root, 'src-tauri', 'target', 'release')
const dest = join(root, 'release', version)
const nsis = 'FlowDesk_' + version + '_x64-setup.exe'
const binaries = [
  ['FlowDesk.exe', join(src, 'flowdesk.exe')],
  [nsis, join(src, 'bundle', 'nsis', nsis)],
]
const hash = (path) => createHash('sha256').update(readFileSync(path)).digest('hex')
mkdirSync(dest, { recursive: true })
for (const [name, source] of binaries) {
  const m = readFileSync(source)
  checkBinary(m)
  if (m.subarray(0, 2).toString() !== 'MZ' || m.length < 1e6) throw Error('无效的程序文件 ' + name)
  const target = join(dest, name)
  copyFileSync(source, target)
  if (hash(source) !== hash(target)) throw Error('复制校验未通过 ' + name)
  console.log(name, (m.length / 1024 / 1024).toFixed(2), 'MiB')
}
const quick = join(root, 'docs', '快速开始.md')
if (existsSync(quick)) copyFileSync(quick, join(dest, '快速开始.md'))
const guide = join(root, 'docs', '实机导览.html')
if (existsSync(guide)) {
  const tour = readFileSync(guide, 'utf8').replace(
    /screenshots\/[a-z-]+\.png/g,
    (path) => 'data:image/png;base64,' + readFileSync(join(root, 'docs', path)).toString('base64'),
  )
  writeFileSync(join(dest, 'FlowDesk-实机导览.html'), tour)
}
const notices = ['THIRD_PARTY_NOTICES.txt', 'dependencies.json']
for (const file of notices)
  copyFileSync(join(root, '.artifacts', 'distribution', file), join(dest, file))
const portable = 'FlowDesk-' + version + '-win-x64.zip'
const source = 'FlowDesk-' + version + '-source.zip'
const contents = ['FlowDesk.exe', '快速开始.md', 'FlowDesk-实机导览.html', ...notices]
writeZip(join(dest, portable), contents)
writeFileSync(
  join(dest, 'SHA256SUMS.txt'),
  [...contents, nsis, portable, source]
    .map((name) => hash(join(dest, name)) + '  ' + name + '\n')
    .join(''),
)
console.log('已整理交付文件', dest)
