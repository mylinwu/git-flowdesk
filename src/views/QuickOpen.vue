<script setup lang="ts">
import { computed, nextTick, ref, watch, type Component } from 'vue'
import {
  Search,
  ArrowRight,
  Cloud,
  Network,
  GitBranch,
  SquareCode,
  ArrowUpFromLine,
  ArrowDownToLine,
  GitCompare,
  GitMerge,
  Files,
  FolderOpen,
  FolderGit2,
  History,
  Settings2,
  CornerDownLeft,
  Keyboard,
  Plus,
  Sparkles,
  FileDiff,
  Archive,
} from '@lucide/vue'
import {
  desk,
  current,
  entries,
  editor,
  panel,
  choose,
  dialog,
  noBranch,
  settings,
  stashes,
  sync,
  reveal,
  openEditor,
  remotes,
  repo,
  fileLayout,
  viewFile,
  working,
} from '../lib/desk'
import { protectedName, stateOf } from '../lib/format'
import { compareBranches } from '../lib/comparison'
import { startMerge, flow, running } from '../lib/merge'
import { nextAction, proceed } from '../lib/tasks'
import { destinations, matchCommand, fileMatches } from '../lib/search'

type Item = {
  key: string
  icon: Component
  label: string
  extra?: string
  hint?: string
  action: () => unknown
  group: string
  terms?: string
}
const win = ref<HTMLDialogElement>(),
  input = ref<HTMLInputElement>()
const visible = ref(false),
  q = ref(''),
  active = ref(0)
const commandsOnly = computed(() => q.value.trimStart().startsWith('>'))
const filesOnly = computed(() => q.value.trimStart().startsWith('/'))
const term = computed(() => q.value.replace(/^\s*[>/]/, '').trim())
const items = computed<Item[]>(() => {
  const e = current.value
  const list: Item[] = []
  const hits: Item[] =
    !commandsOnly.value && (filesOnly.value || term.value)
      ? fileMatches(fileLayout.value.files, term.value).map((file) => {
          const index = file.path.lastIndexOf('/')
          return {
            key: 'file:' + file.path,
            icon: FileDiff,
            label: file.path.slice(index + 1),
            extra: index > 0 ? file.path.slice(0, index) : '',
            hint: file.status,
            group: working.value ? '工作区更改' : '所选提交的文件',
            action: () => viewFile(file.path),
          }
        })
      : []
  if (filesOnly.value) return hits
  const add = (
    key: string,
    icon: Component,
    label: string,
    action: () => unknown,
    terms: string,
    hint = '',
    extra = '',
    group = '操作',
  ) => {
    if (!matchCommand([label, terms].join(' '), term.value)) return
    list.push({ key, icon, label, action, hint, extra, group })
  }
  if (e && nextAction.value && !desk.busy && !term.value && !commandsOnly.value) {
    const task = nextAction.value
    const writing =
      task.action === 'changes' &&
      desk.tab === 'work' &&
      desk.panel === 'inspect' &&
      document.querySelector('[data-id="message"]')
    if (writing)
      add(
        'next',
        ArrowRight,
        '继续编辑提交说明',
        () => (writing as HTMLTextAreaElement).focus(),
        '',
        task.status,
        e.name,
        '当前任务',
      )
    else add('next', ArrowRight, task.label, () => proceed(task), '', task.status, e.name, '当前任务')
  }
  let results: Item[] = []
  if (!commandsOnly.value)
    results = destinations(entries.value, desk.visited, desk.key, term.value).map(
      ({ entry: r, recent }) => ({
        key: r.key,
        icon: r.type === 'tree' ? Network : r.type === 'remote' ? Cloud : GitBranch,
        label: r.tree?.info?.title || r.name,
        extra: r.tree?.info?.title ? r.name : r.branch?.subject || '',
        group: term.value ? '任务与分支' : '快速切换',
        hint:
          r.type === 'remote'
            ? '远程'
            : r.tree
              ? stateOf(r.tree)[0]
                ? r.tree.count && !r.tree.unmerged && !r.tree.operation && !r.tree.sharingWarning
                  ? r.tree.count + ' 个更改'
                  : stateOf(r.tree)[0]
                : '工作树'
              : recent
                ? '最近访问'
                : '本地',
        action: () => choose(r),
      }),
    )
  if (!term.value) list.push(...results)
  if (e?.tree && !e.tree.missing) {
    if (term.value || commandsOnly.value || nextAction.value?.action !== 'changes')
      add('work', Files, '查看更改与提交', () => choose(e, 'work'), 'commit 修改 文件', '', e.name)
    if (editor.value)
      add(
        'editor',
        SquareCode,
        '在 ' + editor.value + ' 中打开',
        () => openEditor(e),
        '编辑器 editor vscode',
        'Ctrl E',
      )
    add('open', FolderOpen, '打开工作目录', () => reveal(e), 'folder explorer 目录')
  }
  if (e?.ref && e.oid) {
    add(
      'compare',
      GitCompare,
      '比较分支',
      () => compareBranches(e),
      'compare diff 对比 差异',
      'Ctrl Shift D',
    )
    add(
      'merge',
      GitMerge,
      running.value || flow.state === 'review' ? '查看合并进度' : '新建合并请求',
      () => startMerge(e),
      'merge 合入 提测 合回',
      'Ctrl M',
    )
    if (e.type !== 'remote' && remotes.value.length && !desk.busy) {
      add('pull', ArrowDownToLine, '预览拉取', () => sync('pull', e), 'pull 更新 同步', '', e.name)
      if (!protectedName(e.name))
        add('push', ArrowUpFromLine, '预览推送', () => sync('push', e), 'push 上传', '', e.name)
    }
  }
  if (!desk.busy)
    add(
      'new',
      Plus,
      noBranch.value ? '开始第一个任务' : '新建工作树',
      () => dialog(noBranch.value ? 'init' : 'new'),
      'worktree 分支 创建 任务',
      'Ctrl N',
    )
  add('stash', Archive, '搁置与恢复', () => stashes(), 'stash 暂存 保存 取回 本地更改', 'Ctrl Shift S')
  add('trees', Network, '工作树总览', () => panel('trees'), 'worktree 任务 进度', 'Ctrl Alt W')
  add('log', History, '操作记录', () => panel('records'), 'history 日志 恢复 找回')
  add('repo', FolderGit2, '切换仓库', () => dialog('repos'), 'repo project 项目')
  add('ai', Sparkles, 'AI 与模型设置', () => settings('agent'), 'agent cli codex 提示词 冲突')
  add('settings', Settings2, '仓库设置', () => settings(), 'settings 配置', 'Ctrl ,')
  add(
    'diagnostic',
    Files,
    '诊断摘要',
    () => dialog('help', undefined, 'diagnostic'),
    'diagnostic 版本 反馈 问题 环境',
  )
  add('help', Keyboard, '快捷键与操作', () => dialog('help'), 'keyboard 帮助', '?')
  if (term.value) list.push(...results, ...hits)
  return list
})
// 原生 close 事件延迟一帧。同步释放可见状态，连续定位下一个文件时不吞掉 Ctrl+P。
function dismiss() {
  win.value?.close()
  visible.value = false
}
async function show(commands = false) {
  if (visible.value || !repo.value || desk.dialog) return
  visible.value = true
  await nextTick()
  if (!win.value) return
  desk.context = undefined
  flow.opened = ''
  q.value = commands ? '> ' : ''
  active.value = 0
  win.value.showModal()
  await nextTick()
  input.value?.focus()
  win.value?.querySelector('.quick-results')?.scrollTo({ top: 0 })
}
watch(q, () => {
  active.value = 0
  focus()
})
watch(() => desk.epoch, dismiss)
function focus() {
  nextTick(() =>
    win.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }),
  )
}
function move(by: number) {
  const n = items.value.length
  if (n) {
    active.value = (active.value + by + n) % n
    focus()
  }
}
function run(i: number) {
  const item = items.value[i]
  if (!item) return
  dismiss()
  item.action()
}
function key(e: KeyboardEvent) {
  if (e.isComposing) return
  if (e.key === 'ArrowDown') move(1)
  else if (e.key === 'ArrowUp') move(-1)
  else if (e.key === 'Enter' && !e.altKey && !e.ctrlKey && !e.metaKey) run(active.value)
  else if (e.key === 'Escape' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'p')) dismiss()
  else return
  e.preventDefault()
}
defineExpose({ show })
</script>
<template>
  <dialog
    v-if="visible"
    ref="win"
    class="modal quick"
    data-id="quick"
    aria-label="快速前往"
    @keydown.stop="key"
    @click.self="dismiss"
    @cancel.prevent="dismiss"
  >
    <div class="quick-frame">
      <label class="quick-input row"
        ><Search /><input
          ref="input"
          v-model="q"
          aria-label="搜索任务、分支、文件或操作"
          autocomplete="off"
          spellcheck="false"
          placeholder="找任务、分支、改动文件或操作…"
          role="combobox"
          aria-controls="quick-results"
          aria-expanded="true"
          :aria-activedescendant="'choice-' + active"
        /><kbd>Esc</kbd></label
      >
      <div class="scroll quick-results" id="quick-results" role="listbox" aria-label="搜索结果">
        <template v-for="(item, i) in items" :key="item.key">
          <div v-if="i === 0 || item.group !== items[i - 1].group" class="quick-group">
            {{ item.group }}
          </div>
          <button
            :id="'choice-' + i"
            class="row result"
            :data-command="item.key"
            :aria-selected="active === i"
            :title="[item.label, item.extra].filter(Boolean).join(' · ')"
            role="option"
            tabindex="-1"
            @mousedown.prevent
            @pointermove="active = i"
            @click="run(i)"
          >
            <component :is="item.icon" /><b class="truncate">{{ item.label }}</b>
            <span v-if="item.extra" class="truncate muted">{{ item.extra }}</span>
            <span class="spacer"></span><small class="truncate">{{ item.hint }}</small
            ><CornerDownLeft v-if="active === i" class="return-key" />
          </button>
        </template>
        <div v-if="!items.length" class="empty compact-empty">
          {{ filesOnly ? '当前文件列表中没有匹配项' : '没有匹配项，换个关键词试试' }}
        </div>
      </div>
      <div class="row tip">
        <kbd>↑</kbd><kbd>↓</kbd> 选择 <kbd>↵</kbd> 打开<span class="spacer"></span
        ><kbd>/</kbd> 找改动文件 <kbd>&gt;</kbd> 只看操作
      </div>
    </div>
  </dialog>
</template>
<style scoped>
.quick {
  width: min(600px, calc(100% - 70px));
  margin: clamp(58px, 13vh, 135px) auto auto;
  border: 1px solid var(--line);
  border-radius: 17px;
}
.quick::backdrop {
  background: #1517213d;
}
.quick-frame {
  display: flex;
  flex-direction: column;
  max-height: min(620px, 74vh);
}
.quick-input {
  gap: 12px;
  height: 62px;
  flex: none;
  border-bottom: 1px solid var(--line);
  padding: 0 20px;
  color: var(--muted);
}
.quick-input input {
  font-size: 15px;
  flex: 1;
  background: transparent;
  color: var(--text);
  outline: none;
  border: none;
}
.quick-input svg {
  width: 19px;
  height: 19px;
}
.quick-results {
  padding: 0 9px 8px;
  min-height: 120px;
}
.quick-group {
  font-size: 11.5px;
  font-weight: 520;
  color: var(--muted);
  padding: 14px 12px 5px;
}
.result {
  width: 100%;
  justify-content: flex-start;
  padding: 0 13px;
  height: 40px;
  border-radius: 9px;
  font-size: 13px;
  gap: 10px;
  scroll-margin: 10px;
}
.result svg {
  color: var(--muted);
}
.result b {
  max-width: 63%;
  font-weight: 520;
}
.result small {
  font-size: 11.5px;
  color: var(--muted);
  max-width: 34%;
  flex-shrink: 0;
}
.result .muted {
  font-size: 12px;
}
.result[aria-selected='true'] {
  background: var(--lavender);
  color: var(--accent);
}
.result[aria-selected='true'] svg,
.result[aria-selected='true'] small {
  color: var(--accent);
}
.result .return-key {
  width: 14px;
}
.tip {
  flex: none;
  border-top: 1px solid var(--line);
  padding: 11px 18px;
  gap: 6px;
  color: var(--muted);
  font-size: 11.5px;
}
</style>
