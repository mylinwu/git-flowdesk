/** 对交付目录做离线一致性检查。校验值用于比对文件，不能代替代码签名。 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { strict as assert } from 'node:assert'
import { zipEntries } from './archive.mjs'
import { checkBinary } from './privacy.mjs'

const { version } = JSON.parse(readFileSync('package.json', 'utf8'))
assert.match(version, /^\d+\.\d+\.\d+$/)
assert.equal(JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version, version)
assert.equal(readFileSync('src-tauri/Cargo.toml', 'utf8').match(/^version = "(.+)"$/m)?.[1], version)
const base = join('release', version)
const read = (name) => readFileSync(join(base, name))
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
const name = 'FlowDesk-' + version
const source = name + '-source.zip'
const portable = name + '-win-x64.zip'
const setup = 'FlowDesk_' + version + '_x64-setup.exe'
const files = [
  'FlowDesk.exe',
  '快速开始.md',
  'FlowDesk-实机导览.html',
  'THIRD_PARTY_NOTICES.txt',
  'dependencies.json',
]
const sums = new Map([...files, setup, portable, source].map((f) => [f, hash(read(f))]))
const manifest = read('SHA256SUMS.txt').toString('utf8').trimEnd().split(/\r?\n/)
assert.deepEqual(
  manifest,
  [...sums].map(([file, sum]) => sum + '  ' + file),
  '交付目录校验失败',
)
for (const file of [...files, setup]) checkBinary(read(file))
const members = zipEntries(join(base, portable))
assert.deepEqual(members.map((m) => m.name).sort(), [...files].sort(), '免安装包文件名异常')
for (const member of members) assert.equal(member.hash, sums.get(member.name), member.name)
const entries = zipEntries(join(base, source))
const names = new Set()
for (const entry of entries) {
  assert.ok(entry.name.startsWith(name + '/'), '源码归档目录异常')
  const relative = entry.name.slice(name.length + 1)
  assert.ok(
    !/(^|\/)(?:\.git|\.lab|\.artifacts|\.env[^/]*|target|node_modules|release|dist|\.\.)(?:\/|$)|\\|:|^\/|^docs\/(?:interaction|archive)\/|\.(?:exe|msi|log|zip)$/i.test(
      relative,
    ),
    relative,
  )
  assert.ok(!names.has(relative), relative)
  names.add(relative)
  assert.equal(entry.hash, hash(readFileSync(relative)), '源码与打包工作区不一致 ' + relative)
}
for (const file of [
  'package.json',
  'pnpm-lock.yaml',
  'src-tauri/src/main.rs',
  'src-tauri/Cargo.lock',
  'README.md',
  'src/App.vue',
  'docs/实机导览.html',
  'SECURITY.md',
  '.github/workflows/verify.yml',
])
  assert.ok(names.has(file), file)
const tour = read('FlowDesk-实机导览.html').toString('utf8')
assert.ok(!tour.includes('screenshots/'))
assert.equal(tour.match(/data:image\/png;base64,/g)?.length, 10)
const components = JSON.parse(read('dependencies.json'))
const notices = read('THIRD_PARTY_NOTICES.txt').toString('utf8')
for (const dep of components) {
  assert.ok(dep.texts.length > 0 && notices.includes(dep.url))
  for (const id of dep.texts) assert.ok(notices.includes('SHA-256 ' + id))
}
console.log(
  '✓ 8 项校验值、免安装包全部文件、' +
    names.size +
    ' 个源码文件、离线导览和 ' +
    components.length +
    ' 项依赖声明匹配。',
)
