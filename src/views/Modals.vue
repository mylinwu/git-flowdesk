<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import {
  X,
  FolderGit2,
  Check,
  FolderOpen,
  Plus,
  GitBranch,
  Trash2,
  LoaderCircle,
  TriangleAlert,
  ShieldCheck,
  ChevronRight,
  Network,
  ArrowRight,
  ArrowUpFromLine,
  ArrowDownToLine,
  Cloud,
  CircleHelp,
  Link2,
  FlaskConical,
  Copy,
} from '@lucide/vue'
import {
  desk,
  repo,
  prefs,
  remotes,
  locals,
  foreign,
  trees,
  refresh,
  dialog,
  choose,
  write,
  notify,
  browse,
  sample,
  switchTo,
  forget,
  copy,
  reveal,
  openEditor,
  editor,
  carryDraft,
  stop,
} from '../lib/desk'
import {
  defaultTarget,
  pretty,
  local,
  protectedName,
  userError,
  oidShort,
  shortDate,
} from '../lib/format'
import { rpc } from '../lib/api'
import { diagnostic } from '../lib/diagnostic'
import { mergeRemote, startMerge, startRecovery } from '../lib/merge'
import ShelveNotice from '../components/ShelveNotice.vue'
import type { Check as Removal, Sync } from '../lib/types'

const name = desk.dialog,
  entry = desk.dialogArg,
  t = entry?.tree,
  arg = desk.modalData
const title = {
  repos: '打开仓库',
  new: '新建工作树',
  carry: '带改动新建分支',
  tree: '工作树详情',
  clean: '清理工作树',
  track: '创建本地跟踪分支',
  sync: arg === 'pull' ? 'Pull 快进拉取' : 'Push 推送分支',
  remote: arg ? '修改远程地址' : '添加远程仓库',
  init: '开始第一个任务',
  exit: '操作仍在进行',
  help: '快捷键与操作',
  recover: '保留操作前版本',
  '': '',
}[name]
const input = ref<HTMLInputElement>()
const modal = ref<HTMLDialogElement>()
const err = ref(''),
  loading = ref(false),
  busy = ref(false)
const mode = ref(
  name === 'init' ? 'new' : arg === 'existing' ? 'existing' : arg === 'temp' ? 'temp' : 'new',
)
const canTask = (s: string) => !protectedName(s) && !['prod', 'test', 'dev'].includes(s)
const tasks = computed(() => locals.value.filter((e) => canTask(e.name)))
const writable = computed(() => locals.value.filter((e) => !protectedName(e.name)))
const direct = computed(() => writable.value.filter((e) => !e.tree))
const refs = computed(() => [...locals.value, ...foreign.value])
const currentBranch = ref(entry?.name || '')
const defaultBase = desk.snap?.primaryRef || local(desk.snap?.defaultRef || 'master')
const initialBase = arg === 'new' && entry?.ref ? entry.ref : defaultBase
const base = ref(name === 'tree' ? t?.info?.base || t?.inferredBase || '' : initialBase)
const returnTo = ref(t?.info?.back || '')
const target = ref(name === 'tree' ? t?.info?.target || '' : desk.snap ? defaultTarget(desk.snap) : '')
const share = ref(name === 'tree' ? !!t?.info?.shared : prefs.value?.share !== false)
const label = ref(name === 'tree' ? t?.info?.title || '' : '')
const branch = ref(
  name === 'track'
    ? entry?.name.split('/').slice(1).join('/') || ''
    : name === 'init'
      ? 'feature/start'
      : 'feature/',
)
const remote = ref(arg || (!remotes.value.length ? 'origin' : ''))
const initial = (arg && desk.snap?.remotes[arg]) || ''
const [prior, after] = arg.split('..')
const recoverBranch = ref('rescue/' + oidShort(prior) + '-' + Date.now().toString(36).slice(-5))
const url = ref(initial)
const check = ref<Removal>()
const plan = ref<Sync>()
const mustChooseRemote = name === 'sync' && remotes.value.length > 1 && !entry?.branch?.upstream
const untrackedRemote = ref('')
const unsafe = computed(
  () =>
    !!err.value ||
    (name === 'clean' && (!check.value || check.value.blocks.length > 0)) ||
    (name === 'sync' && (!plan.value || !!plan.value.blocked)),
)
const correctBranch = computed(() =>
  mode.value === 'existing'
    ? !!direct.value.find((e) => e.name === currentBranch.value)
    : !!branch.value &&
      !branch.value.endsWith('/') &&
      (name !== 'new' ||
        (mode.value === 'temp' ? tasks.value : refs.value).some((e) => e.ref === base.value)),
)
const disabled = computed(() => {
  if (loading.value || busy.value || desk.busy) return true
  if (name === 'sync' || name === 'clean') return unsafe.value
  if (name === 'recover')
    return !recoverBranch.value.startsWith('rescue/') || !recoverBranch.value.slice(7)
  if (name === 'remote')
    return !remote.value.trim() || !url.value.trim() || url.value.trim() === initial
  if (['new', 'track', 'init', 'carry'].includes(name)) return !correctBranch.value
  return false
})
const submitLabel = computed(
  () =>
    ({
      new: '创建工作树',
      carry: '创建并切换',
      init: '初始化并创建工作树',
      clean: '移除工作树',
      tree: '保存关联',
      track: '创建跟踪分支',
      remote: '保存远程地址',
      recover: '创建恢复分支',
      sync: arg === 'push' ? '确认推送' : plan.value?.shelf ? '搁置并拉取' : '确认快进拉取',
    })[name as 'new'] || '确定',
)
const hint = computed(() => {
  if (name === 'carry')
    return (
      '在当前目录创建并切换到新分支。保留全部 ' +
      t?.count +
      ' 个文件的改动和暂存状态。原版本 ' +
      oidShort(t?.oid || '') +
      ' 保持不变，不会自动提交或推送。'
    )
  if (name === 'track') return '跟踪 ' + entry?.name + '，不会切换当前工作树。'
  if (name === 'init')
    return '创建一次空提交并在独立目录开始任务，不会提交当前目录中的文件或推送到远端。'
  if (mode.value === 'existing') return '提交直接保存在所选分支，不需要再合回。'
  if (mode.value === 'temp')
    return '临时分支开发完成后，先合回 ' + pretty(base.value) + '，再推进提测。'
  return '基于所选分支创建任务，提交直接保存在新分支。'
})
const remoteName = computed(() => plan.value?.remote + '/' + plan.value?.dest)
function stopAndClose() {
  stop()
  close()
}
function mergeBack() {
  close()
  startMerge(entry, 'back')
}
function close() {
  if (!busy.value) desk.dialog = ''
}
function setPrefix(prefix: string) {
  branch.value = prefix + '/' + branch.value.replace(/^(feature|fix|wt)\//, '')
  input.value?.focus()
}
function kind(k: string) {
  const previous = mode.value
  mode.value = k
  if (k === 'existing') {
    if (!direct.value.some((e) => e.name === currentBranch.value))
      currentBranch.value = direct.value[0]?.name || ''
    return
  }
  if (k === 'temp') {
    const parent = t?.info?.back || entry?.name
    base.value =
      tasks.value.find((e) => e.name === parent)?.ref ||
      tasks.value.find((e) => !e.name.startsWith('wt/'))?.ref ||
      tasks.value[0]?.ref ||
      ''
    branch.value = branch.value.replace(/^(feature|fix)\//, 'wt/')
  } else {
    if (!base.value || previous === 'temp') base.value = initialBase
    branch.value = branch.value.replace(/^wt\//, 'feature/')
  }
}
async function inspect() {
  if (loading.value) return
  plan.value = undefined
  check.value = undefined
  if (mustChooseRemote && !untrackedRemote.value) return
  loading.value = true
  err.value = ''
  try {
    if (name === 'clean' && t) check.value = await rpc<Removal>('inspect', desk.id, { path: t.path })
    if (name === 'sync' && entry)
      plan.value = await write<Sync>('检查上游', 'syncPlan', {
        name: entry.name,
        direction: arg,
        untrackedRemote: untrackedRemote.value,
      })
  } catch (e) {
    err.value = userError(e)
  } finally {
    loading.value = false
  }
}
onMounted(() => {
  modal.value?.showModal()
  if (name === 'sync' || name === 'clean') inspect()
  if (name === 'new' || name === 'carry') {
    kind(mode.value)
    if (mode.value !== 'existing') input.value?.focus()
  }
})
async function save() {
  if (disabled.value || !repo.value) return
  busy.value = true
  err.value = ''
  let note = '',
    key = '',
    warning = ''
  try {
    if (name === 'carry' && t && desk.working) {
      const next = branch.value
      await write('带改动新建分支', 'carry', {
        path: t.path,
        original: t.branch,
        stamp: desk.working.stamp,
        branch: next,
      })
      carryDraft(next)
      key = 'tree:' + t.path
      note = '已保留改动，当前目录切换到 ' + next
    } else if (name === 'new' || name === 'init') {
      let dest = mode.value === 'existing' ? currentBranch.value : branch.value
      if (name === 'init') {
        await write('初始化任务分支', 'initTask', { branch: dest })
        mode.value = 'existing'
        currentBranch.value = dest
      }
      const o = await write<{ path: string; branch: string; notice: string }>('创建工作树', 'newTree', {
        create: {
          kind: mode.value,
          base: base.value,
          branch: dest,
          title: label.value,
          share: name === 'new' && share.value,
          target: target.value,
        },
      })
      note = '已创建 ' + o.branch
      key = 'tree:' + o.path
      warning = o.notice
    } else if (name === 'tree' && t) {
      await write('保存工作树关联', 'bind', {
        path: t.path,
        branch: t.branch,
        base: base.value,
        back: returnTo.value,
        title: label.value,
        target: target.value,
        expectedShared: t.info?.shared || '',
        share: share.value,
      })
      note = '已保存工作树关联'
    } else if (name === 'clean' && t && check.value) {
      await write('清理工作树', 'clean', { path: t.path, expected: check.value.head })
      note = '已移除工作树，保留 ' + t.branch + ' 分支。'
      if (desk.key === entry?.key) key = local(t.branch)
    } else if (name === 'sync' && plan.value) {
      if (arg === 'pull' && plan.value.shelf) {
        await startRecovery({ pull: plan.value })
        return
      }
      await write(arg === 'push' ? '推送分支' : '拉取分支', 'sync', { plan: plan.value })
      note = arg === 'push' ? '已推送至 ' + remoteName.value : '已快进更新 ' + plan.value.branch
    } else if (name === 'track' && entry) {
      await write('创建跟踪分支', 'track', { reference: entry.ref, name: branch.value })
      note = '已创建并跟踪 ' + entry.name
      key = local(branch.value)
    } else if (name === 'recover') {
      await write('创建恢复分支', 'recover', { from: prior, to: after, name: recoverBranch.value })
      note = '操作前版本已保留至 ' + recoverBranch.value
      key = local(recoverBranch.value)
    } else if (name === 'remote') {
      await write('保存远程地址', 'setRemote', {
        remote: remote.value,
        url: url.value.trim(),
        old: initial,
      })
      note = '远程地址已保存。请 Fetch 获取最新分支。'
      desk.remote = remote.value
    } else return
    desk.dialog = ''
    const created = key.startsWith('tree:')
    if (key) desk.query = ''
    const savedRepo = desk.id
    if (warning) notify('工作树已创建，未共享依赖。' + warning)
    await refresh(key || undefined)
    if (name === 'carry') {
      const moved = trees.value.find((v) => v.key === key)
      if (moved) await choose(moved, 'work')
    }
    notify(
      note,
      'success',
      created ? (editor.value ? '打开 ' + editor.value : '打开目录') : undefined,
      () => {
        const e = trees.value.find((item) => item.key === key)
        if (e && savedRepo === desk.id) openEditor(e)
      },
    )
  } catch (e) {
    err.value = userError(e)
    if (['init', 'sync', 'clean', 'carry'].includes(name)) await refresh()
  } finally {
    busy.value = false
  }
}
async function diverge() {
  if (!plan.value) return
  await refresh()
  mergeRemote(plan.value.branch, remoteName.value)
}
async function showWork() {
  close()
  if (entry) await choose(entry, 'work')
}
const summary = computed(() => (desk.boot && desk.snap ? diagnostic(desk.boot, desk.snap) : ''))
const shortcuts = [
  ['快速前往任务、分支或改动文件', 'Ctrl P'],
  ['查找操作', 'Ctrl Shift P'],
  ['后退或前进', 'Alt ← / →'],
  ['搜索分支与工作树', 'Ctrl K'],
  ['打开仓库', 'Ctrl O'],
  ['工作树总览', 'Ctrl Alt W'],
  ['创建工作树', 'Ctrl N'],
  ['在编辑器中打开当前工作树', 'Ctrl E'],
  ['合并预检', 'Ctrl M'],
  ['比较分支', 'Ctrl Shift D'],
  ['搁置与恢复', 'Ctrl Shift S'],
  ['生成提交说明', 'Ctrl Shift G'],
  ['提交当前选择', 'Ctrl Enter'],
  ['上一个 / 下一个文件', 'Alt ↑ / ↓'],
  ['刷新本地状态', 'F5'],
  ['收起侧边栏', 'Ctrl B'],
  ['仓库设置', 'Ctrl ,'],
  ['关闭浮层或返回详情', 'Esc'],
]
</script>
<template>
  <dialog
    ref="modal"
    class="modal"
    :class="{ 'wide-modal': name === 'sync' || name === 'tree' }"
    @cancel.prevent="close"
    @click.self="close"
  >
    <form class="modal-inner" @submit.prevent="save">
      <header class="row">
        <h2>{{ title }}</h2>
        <div class="spacer"></div>
        <button type="button" class="icon-btn" aria-label="关闭" :disabled="busy" @click="close">
          <X />
        </button>
      </header>
      <div class="modal-body scroll">
        <template v-if="name === 'repos'">
          <button
            type="button"
            class="secondary full"
            :disabled="!!desk.busy || desk.opening"
            @click="browse"
          >
            <FolderOpen />打开本地仓库或工作树<kbd>Ctrl O</kbd>
          </button>
          <button
            type="button"
            class="text-btn full"
            style="margin-top: 8px"
            data-id="create-sample"
            :disabled="!!desk.busy || desk.opening"
            @click="sample"
          >
            <LoaderCircle v-if="desk.busy === '创建练习仓库'" class="spin" /><FlaskConical v-else />
            {{ desk.busy === '创建练习仓库' ? '正在创建本地练习仓库' : '新建一份示例仓库' }}
          </button>
          <div class="form-label"><b>最近打开</b></div>
          <div v-for="r in desk.boot?.store.repos" :key="r.id" class="recent-row row">
            <button
              type="button"
              :disabled="!!desk.busy"
              @click="switchTo(r.id)"
              class="row"
              :title="r.root"
            >
              <FolderGit2 />
              <div>
                <b>{{ r.name }}</b><small class="truncate">{{ r.root }}</small>
              </div>
              <Check v-if="r.id === desk.id" />
            </button>
            <button
              type="button"
              class="icon-btn"
              title="从最近列表移除，保留仓库、设置和工作树关联"
              data-id="forget"
              :disabled="!!desk.busy"
              @click="forget(r)"
            >
              <X />
            </button>
          </div>
        </template>
        <template v-if="name === 'new' || name === 'init' || name === 'track' || name === 'carry'">
          <div class="entity-box" v-if="name === 'carry' && t">
            <div class="row">
              <GitBranch /><b>{{ t.branch || '游离 HEAD' }}</b
              ><ArrowRight /><b class="truncate">{{ branch || '新分支' }}</b>
            </div>
            <p class="break selectable">{{ t.path }}</p>
          </div>
          <div class="segments modal-modes" v-if="name === 'new'">
            <button type="button" data-kind="new" :class="{ on: mode === 'new' }" @click="kind('new')">
              新任务分支
            </button>
            <button
              type="button"
              data-kind="existing"
              :class="{ on: mode === 'existing' }"
              @click="kind('existing')"
            >
              已有分支
            </button>
            <button
              type="button"
              data-kind="temp"
              :class="{ on: mode === 'temp' }"
              @click="kind('temp')"
            >
              临时分支合回
            </button>
          </div>
          <p class="help" :class="{ topless: name !== 'new' }">{{ hint }}</p>
          <template v-if="mode === 'existing'">
            <label class="field"
              >选择未被占用的分支<select class="select" data-id="existing" v-model="currentBranch">
                <option v-for="e in direct" :key="e.name">{{ e.name }}</option>
              </select></label
            >
            <p class="warn" v-if="!direct.length">暂无未被占用的本地任务分支。</p>
          </template>
          <template v-else>
            <label class="field" v-if="name === 'new'"
              >{{ mode === 'temp' ? '来源与合回分支' : '基于分支'
              }}<select data-id="base" class="select" v-model="base">
                <option v-for="e in mode === 'temp' ? tasks : refs" :value="e.ref" :key="e.ref">
                  {{ e.name }}
                </option>
              </select></label
            >
            <p v-if="mode === 'temp' && !tasks.length" class="warn">请先新建一条本地任务分支。</p>
            <div class="field">
              <div class="row">
                <label for="new-branch">{{ name === 'track' ? '本地分支名' : '新分支名' }}</label>
                <span class="spacer"></span>
                <div
                  class="prefix-buttons"
                  v-if="(name === 'new' || name === 'carry') && mode === 'new'"
                >
                  <button
                    type="button"
                    :class="{ active: branch.startsWith('feature/') }"
                    @click="setPrefix('feature')"
                  >
                    功能
                  </button>
                  <button
                    type="button"
                    :class="{ active: branch.startsWith('fix/') }"
                    @click="setPrefix('fix')"
                  >
                    修复
                  </button>
                </div>
              </div>
              <input
                id="new-branch"
                ref="input"
                class="input"
                data-id="branch"
                v-model.trim="branch"
                placeholder="feature/order-export"
                spellcheck="false"
                autocomplete="off"
                required
              />
            </div>
          </template>
          <label class="field" v-if="name === 'new'"
            >任务名称 <small>可选</small
            ><input
              class="input"
              data-id="title"
              v-model="label"
              maxlength="100"
              placeholder="例如，导出订单时保留列顺序"
          /></label>
        </template>
        <template v-if="name === 'tree' && t">
          <div class="entity-box">
            <b class="row"
              ><Network />{{ t.branch || '游离工作树' }} <code>{{ oidShort(t.oid) }}</code></b
            >
            <div class="row">
              <p class="selectable break">{{ t.path }}</p>
              <span class="spacer"></span
              ><button type="button" class="icon-btn sm" title="复制目录" @click="copy(t.path)">
                <Copy /></button
              ><button type="button" title="打开目录" class="icon-btn sm" @click="reveal(entry)">
                <FolderOpen />
              </button>
            </div>
          </div>
          <div class="notice" v-if="t.info?.shared">
            <Link2 /><span class="break">共享 node_modules<br />{{ t.info.shared }}</span>
          </div>
          <div class="notice caution" v-if="t.sharingWarning">
            <TriangleAlert /><span>{{ t.sharingWarning }}</span>
          </div>
          <p class="help" v-if="t.inferredBase">
            从本机 Git 的创建记录识别出 {{ pretty(t.inferredBase) }}。保存后固定为此工作树的基线。
          </p>
          <p class="help" v-else-if="!t.info?.base && !t.main">
            Git 无法可靠记录从哪条分支创建。可在这里补充关联，只保存到本机。
          </p>
          <template v-if="t.branch && !t.missing">
            <label class="field"
              >任务名称<input
                class="input"
                data-id="title"
                v-model="label"
                maxlength="100"
                placeholder="可选，帮助识别任务和生成提交说明"
            /></label>
            <div class="field-pair">
              <label class="field"
                >创建基线<select class="select" data-id="base" v-model="base">
                  <option value="">未知</option>
                  <option
                    v-for="e in refs.filter((e) => e.name !== t?.branch)"
                    :key="e.ref"
                    :value="e.ref"
                  >
                    {{ e.name }}
                  </option>
                </select></label
              >
              <label class="field"
                >完成后合回<select class="select" data-id="back" v-model="returnTo">
                  <option value="">直接开发，无需合回</option>
                  <option v-for="e in tasks.filter((e) => e.name !== t?.branch)" :key="e.name">
                    {{ e.name }}
                  </option>
                </select></label
              >
            </div>
            <p class="help" v-if="t.info?.baseOid">
              创建版本 {{ oidShort(t.info.baseOid) }} · {{ t.info.created }}
            </p>
          </template>
        </template>
        <template v-if="name === 'new' || (name === 'tree' && t?.branch && !t.missing)">
          <label class="field"
            >提测目标<select class="select" data-id="test-target" v-model="target">
              <option value="">
                跟随仓库设置{{
                  desk.snap && defaultTarget(desk.snap) ? ' · ' + defaultTarget(desk.snap) : ''
                }}
              </option>
              <option
                v-if="target && !writable.some((e) => e.name === target)"
                :value="target"
                disabled
              >
                {{ target }} 已缺失，请重选
              </option>
              <option v-for="e in writable.filter((e) => e.name !== 'prod')" :key="e.name">
                {{ e.name }}
              </option>
            </select></label
          >
          <label
            class="checkbox-text"
            v-if="name === 'new' || (name === 'tree' && t && !t.main && !t.locked)"
            ><input type="checkbox" v-model="share" data-id="share" />共享主工作树的 node_modules</label
          >
          <p class="help" v-if="name === 'tree' && t?.info?.shared && !share">
            保存时只移除已登记的链接，主工作树的依赖目录保持不变。
          </p>
          <p class="help" v-else-if="name === 'new' || (name === 'tree' && t && !t.main && share)">
            {{
              share
                ? '仅在依赖清单与锁文件一致时建立链接。请勿在共享目录执行安装。'
                : '不创建依赖链接。'
            }}不会自动安装依赖。
          </p>
        </template>
        <template v-if="name === 'clean' && t">
          <div class="entity-box">
            <b class="row"><Network />{{ t.branch }}</b>
            <p class="selectable break">{{ t.path }}</p>
          </div>
          <div v-if="loading" class="state-line">
            <LoaderCircle class="spin" />检查提交去向、本地文件和依赖链接
          </div>
          <template v-else-if="check">
            <div class="notice error" v-for="block in check.blocks" :key="block">
              <TriangleAlert /><span>{{ block }}</span>
            </div>
            <div class="notice safe" v-if="!check.blocks.length">
              <ShieldCheck /><span
                >所有检查已通过。{{ check.preserved }} 包含 {{ oidShort(check.head) }}。</span
              >
            </div>
            <p v-if="check.shared" class="help">移除前会先断开共享链接，源 node_modules 保留不动。</p>
            <p class="help">仅移除此工作目录。保留本地分支、提交历史和远程分支。</p>
          </template>
        </template>
        <template v-if="name === 'sync'">
          <label v-if="mustChooseRemote" class="form-label">
            <b>{{ entry?.name }} 尚未跟踪上游</b>
            <select
              class="select"
              data-id="sync-remote"
              :disabled="loading || busy"
              @change="inspect"
              v-model="untrackedRemote"
            >
              <option value="" disabled>选择本次使用的远程仓库</option>
              <option v-for="r in remotes" :key="r" :value="r">
                {{ r }} · {{ desk.snap?.remotes[r] }}
              </option>
            </select>
          </label>
          <div v-if="loading" class="state-line">
            <LoaderCircle class="spin" />正在读取上游并核对提交范围
          </div>
          <template v-else-if="plan">
            <div class="entity-box">
              <div class="row flow-line">
                <template v-if="arg === 'push'"
                  ><GitBranch /><b>{{ plan.branch }}</b
                  ><ArrowRight /><Cloud /><b>{{ remoteName }}</b></template
                ><template v-else
                  ><Cloud /><b>{{ remoteName }}</b
                  ><ArrowRight /><GitBranch /><b>{{ plan.branch }}</b></template
                >
              </div>
              <p class="break selectable">{{ plan.address }}</p>
            </div>
            <div
              class="notice"
              :class="plan.blocked && !plan.blocked.startsWith('已经同步') ? 'caution' : 'safe'"
            >
              <ShieldCheck /><span>{{
                plan.blocked ||
                (arg === 'pull'
                  ? '仅快进拉取，不会覆盖本地提交。'
                  : !plan.tip
                    ? '将新建远程分支并推送以下提交。'
                    : '将推送以下本地提交，不会强制覆盖。')
              }}</span>
            </div>
            <ShelveNotice v-if="plan.shelf" :preview="plan.shelf" />
            <h3 class="section-title">本地领先 {{ plan.ahead }} · 落后 {{ plan.behind }}</h3>
            <div class="mini-commit row" v-for="c in plan.commits" :key="c.oid">
              <code>{{ oidShort(c.oid) }}</code><b class="truncate" :title="c.subject">{{
                c.subject
              }}</b
              ><span class="spacer"></span><small>{{ c.author }} · {{ shortDate(c.ts) }}</small>
            </div>
            <p class="help" v-if="plan.commits.length === 40">仅列出最近 40 个提交</p>
          </template>
        </template>
        <template v-if="name === 'recover'">
          <div class="entity-box">
            <div class="row">
              <GitBranch /><b>操作前 {{ oidShort(prior) }}</b
              ><ArrowRight /><span>操作后 {{ oidShort(after) }}</span>
            </div>
          </div>
          <label class="field"
            >恢复分支名<input class="input" v-model.trim="recoverBranch" spellcheck="false" required
          /></label>
          <p class="help">
            在 {{ oidShort(prior) }} 创建独立的本地分支。保留现有分支、工作区和远程历史。
          </p>
        </template>
        <template v-if="name === 'remote'">
          <label class="field"
            >远程名称<input
              class="input"
              autocomplete="off"
              v-model.trim="remote"
              placeholder="origin"
              :disabled="!!arg"
          /></label>
          <label class="field"
            >仓库地址<input
              class="input"
              autocomplete="off"
              data-id="url"
              v-model.trim="url"
              placeholder="https://github.com/team/repo.git"
          /></label>
          <p class="help">支持 HTTPS 和 SSH。请使用系统凭据管理器，地址中不要填写令牌。</p>
          <div v-if="arg" class="notice caution">
            <TriangleAlert /><span>修改会影响该远程的后续获取、拉取和推送。请确认仓库归属。</span>
          </div>
        </template>
        <template v-if="name === 'help'">
          <details class="diagnostic" v-if="summary" :open="arg === 'diagnostic'">
            <summary>诊断摘要 · FlowDesk {{ desk.boot?.version }}</summary>
            <pre class="selectable" data-id="diagnostic">{{ summary }}</pre>
            <div class="row">
              <span class="help">不含仓库名、路径、提交内容或日志。</span><span class="spacer"></span>
              <button
                type="button"
                class="link-btn"
                data-id="copy-diagnostic"
                @click="copy(summary, '已复制诊断摘要')"
              >
                <Copy />复制摘要
              </button>
            </div>
          </details>
          <div class="shortcut row" v-for="s in shortcuts" :key="s[1]">
            <span>{{ s[0] }}</span><span class="spacer"></span><kbd>{{ s[1] }}</kbd>
          </div>
          <div class="notice">
            <CircleHelp /><span
              >点选只预览，不切分支。拖动到目标可直接预检，右键提供更多操作。双击列分隔线可恢复默认宽度。</span
            >
          </div>
        </template>
        <template v-if="name === 'exit'">
          <p>
            {{
              desk.busy || desk.opening
                ? '请等待当前操作完成，防止工作树和分支停留在中间状态。'
                : '操作已完成，可以关闭窗口。'
            }}
          </p>
          <button class="secondary" v-if="desk.cancelable" type="button" @click="stopAndClose">
            停止当前操作
          </button>
        </template>
        <div v-if="err" class="notice error">
          <TriangleAlert /><span>{{ err }}</span>
        </div>
      </div>
      <footer v-if="!['repos', 'exit', 'help'].includes(name)" class="row">
        <button
          v-if="name === 'tree' && t && !t.main && !t.missing"
          type="button"
          class="text-btn danger-text"
          @click="dialog('clean', entry)"
        >
          <Trash2 />清理
        </button>
        <button
          v-if="name === 'clean' && check?.blocks.length && t?.count"
          type="button"
          class="text-btn"
          @click="showWork"
        >
          查看更改
        </button>
        <button
          v-if="name === 'clean' && check?.blocks.length && t?.info?.back && !t.integrated"
          type="button"
          class="text-btn"
          @click="mergeBack"
        >
          合回来源
        </button>
        <span class="spacer"></span>
        <button type="button" :disabled="busy" class="secondary" @click="close">
          {{ plan?.blocked || check?.blocks.length ? '关闭' : '取消' }}
        </button>
        <button
          type="button"
          v-if="err && ['clean', 'sync'].includes(name)"
          class="secondary"
          @click="inspect"
        >
          重新预检
        </button>
        <button
          type="button"
          v-else-if="plan?.blocked && plan.behind > 0 && plan.ahead > 0 && !protectedName(plan.branch)"
          class="primary"
          @click="diverge"
        >
          预检分支合并<ChevronRight />
        </button>
        <button
          type="button"
          class="primary"
          v-else-if="plan?.blocked && arg === 'push' && plan.behind > 0"
          @click="dialog('sync', entry, 'pull')"
        >
          预览拉取
        </button>
        <button
          v-else-if="
            !plan?.blocked && !check?.blocks.length && !(name === 'tree' && (!t?.branch || t.missing))
          "
          type="submit"
          data-id="confirm"
          :class="name === 'clean' ? 'danger-btn' : 'primary'"
          :disabled="disabled"
        >
          <LoaderCircle class="spin" v-if="busy" /><Trash2
            v-else-if="name === 'clean'"
          /><ArrowUpFromLine v-else-if="name === 'sync' && arg === 'push'" /><ArrowDownToLine
            v-else-if="name === 'sync'"
          /><Plus v-else-if="name === 'new'" />{{ submitLabel }}
        </button>
      </footer>
    </form>
  </dialog>
</template>
