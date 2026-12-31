<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { isTauri } from '@tauri-apps/api/core'
import {
  CheckCircle2,
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronDown,
  Cloud,
  Copy,
  FolderGit2,
  GitPullRequestArrow,
  GitCompare,
  ChevronLeft,
  ChevronRight,
  Search,
  History,
  Keyboard,
  LoaderCircle,
  Minus,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  RefreshCw,
  Settings2,
  TriangleAlert,
  X,
  Square,
  Info,
  Maximize2,
  Minimize2,
  GitMerge,
  FileCode2,
  Archive,
} from '@lucide/vue'
import {
  boot,
  browse,
  commit,
  current,
  currentAgent,
  currentModel,
  desk,
  dialog,
  dismiss,
  fail,
  fetchNow,
  fileStep,
  generate,
  noBranch,
  openEditor,
  panel,
  prefs,
  refresh,
  remotes,
  repo,
  settings,
  stop,
  stashes,
  sync,
  travel,
  working,
} from './lib/desk'
import { flow, running, startMerge, watchProgress, lastStep } from './lib/merge'
import { protectedName } from './lib/format'
import Worktrees from './views/Worktrees.vue'
import Stashes from './views/Stashes.vue'
import Comparison from './views/Comparison.vue'
import { comparison, compareBranches, exitComparison } from './lib/comparison'
import Sidebar from './views/Sidebar.vue'
import QuickOpen from './views/QuickOpen.vue'
import Activity from './views/Activity.vue'
import Inspector from './views/Inspector.vue'
import MergePanel from './views/MergePanel.vue'
import Preferences from './views/Preferences.vue'
import HistoryLog from './views/HistoryLog.vue'
import Modals from './views/Modals.vue'
import ContextMenu from './views/ContextMenu.vue'
import Welcome from './views/Welcome.vue'

const win = isTauri() ? getCurrentWindow() : null
const maxed = ref(false)
const sidebar = ref<InstanceType<typeof Sidebar>>()
const comparing = ref<InstanceType<typeof Comparison>>()
const quick = ref<InstanceType<typeof QuickOpen>>()
const cleanup: (() => void)[] = []
const branch = computed(() => current.value?.branch)
const remoteTitle = computed(() =>
  desk.remote ? '从 ' + desk.remote + ' 获取最新引用，不修改本地分支' : '配置远程仓库',
)
const selectedLocal = computed(() => branch.value && !branch.value.remote)
const locked = computed(() => !!desk.busy || desk.opening)
const width = ref(innerWidth)
function wideValue(key: string, defaultValue: number) {
  return Number(localStorage.getItem(key)) || defaultValue
}
const side = ref(wideValue('width:nav', 278)),
  middle = ref(wideValue('width:history', 306))
const panes = computed(() => {
  const collapse = desk.focus || desk.wide
  const l = collapse ? 0 : Math.min(side.value, Math.floor(width.value * 0.245))
  const m = desk.focus ? 0 : Math.min(middle.value, Math.floor(width.value * (collapse ? 0.36 : 0.271)))
  return { gridTemplateColumns: l + 'px ' + m + 'px minmax(0,1fr)' }
})
function resize(event: PointerEvent, key: 'nav' | 'history') {
  const node = event.currentTarget as HTMLElement
  const val = key === 'nav' ? side : middle
  const parent = node.parentElement!
  const x = event.clientX,
    base = parent.getBoundingClientRect().width
  node.setPointerCapture(event.pointerId)
  document.body.classList.add('resizing')
  node.onpointermove = (e) =>
    (val.value = Math.max(key === 'nav' ? 212 : 252, Math.min(450, base + e.clientX - x)))
  node.onlostpointercapture = () => {
    document.body.classList.remove('resizing')
    localStorage.setItem('width:' + key, '' + val.value)
    node.onpointermove = null
  }
}
function toggleRail() {
  desk.focus = false
  desk.wide = !desk.wide
}
function openNotice(n: { id: string; go?: () => void }) {
  n.go?.()
  dismiss(n.id)
}
function quit() {
  if (locked.value) {
    dialog('exit')
    return
  }
  win?.close().catch(fail)
}
function onKey(e: KeyboardEvent) {
  const key = e.key.toLowerCase()
  const writing = (e.target as HTMLElement)?.closest('input,textarea,select,[contenteditable]')
  if (e.isComposing) return
  if (key === 'escape') {
    if (desk.context) {
      desk.context = undefined
      return
    }
    if (desk.dialog) {
      if (!desk.busy || desk.dialog === 'exit') desk.dialog = ''
      return
    }
    if (flow.opened && desk.panel === 'merge') {
      flow.opened = ''
      return
    }
    if (desk.focus) {
      desk.focus = false
      return
    }
    if (desk.panel === 'compare') {
      exitComparison()
      return
    }
    if (desk.query) {
      desk.query = ''
      return
    }
    if (desk.panel !== 'inspect') {
      panel('inspect')
      return
    }
  }
  if (desk.dialog) return
  const mod = e.ctrlKey || e.metaKey
  if (mod && key === 'o') {
    e.preventDefault()
    browse()
    return
  }
  if (!repo.value) return
  if (mod && key === 'p') {
    e.preventDefault()
    quick.value?.show(e.shiftKey)
    return
  }
  if (e.altKey && !writing && (key === 'arrowleft' || key === 'arrowright')) {
    e.preventDefault()
    travel(key === 'arrowleft' ? 'previous' : 'forward')
    return
  }
  if (mod && key === 'k') {
    e.preventDefault()
    desk.wide = false
    desk.focus = false
    nextTick(() => sidebar.value?.focus())
    return
  }
  if (mod && key === 'b') {
    e.preventDefault()
    desk.focus = false
    desk.wide = !desk.wide
    return
  }
  if (mod && key === 'enter' && working.value && desk.panel === 'inspect') {
    e.preventDefault()
    commit()
    return
  }
  if (mod && e.shiftKey && key === 'g' && working.value && desk.panel === 'inspect') {
    e.preventDefault()
    generate()
    return
  }
  if (key === 'f5' || (mod && key === 'r')) {
    e.preventDefault()
    refresh()
    return
  }
  if (mod && key === ',') {
    e.preventDefault()
    settings()
    return
  }
  if (mod && e.shiftKey && key === 's' && desk.id) {
    e.preventDefault()
    if (desk.panel !== 'stashes') stashes()
    nextTick(() => document.querySelector<HTMLInputElement>('[data-id=stash-note]')?.focus())
    return
  }
  if (writing) return
  if (mod && key === 'e' && current.value?.tree) {
    e.preventDefault()
    openEditor()
    return
  }
  if (mod && e.shiftKey && key === 'd') {
    e.preventDefault()
    compareBranches()
    return
  }
  if (mod && key === 'm') {
    e.preventDefault()
    startMerge()
    return
  }
  if (mod && e.altKey && key === 'w') {
    e.preventDefault()
    panel('trees')
    return
  }
  if (mod && key === 'n') {
    e.preventDefault()
    dialog(noBranch.value ? 'init' : 'new')
    return
  }
  if (e.altKey && (key === 'arrowup' || key === 'arrowdown')) {
    e.preventDefault()
    const delta = key === 'arrowdown' ? 1 : -1
    if (desk.panel === 'compare') comparing.value?.step(delta)
    else if (desk.panel === 'inspect') fileStep(delta)
    return
  }
  if (key === '?') dialog('help')
}
function resizeWindow() {
  width.value = innerWidth
  win?.isMaximized().then((v) => (maxed.value = v))
}
function refocus() {
  if (
    !desk.busy &&
    !desk.dialog &&
    !desk.opening &&
    desk.id &&
    Date.now() - desk.lastRead > 8000 &&
    prefs.value?.refresh !== false
  )
    refresh(undefined, true)
}
function dismissMenu(e: Event) {
  if (!(e.target as HTMLElement).closest('.context-menu,.menu-trigger')) desk.context = undefined
  if (!(e.target as HTMLElement).closest('.merge-picker')) flow.opened = ''
}
function noNativeMenu(e: MouseEvent) {
  if (
    !(e.target as HTMLElement).closest('input,textarea,[contenteditable]') &&
    !window.getSelection()?.toString()
  )
    e.preventDefault()
}
onMounted(async () => {
  window.addEventListener('resize', resizeWindow)
  window.addEventListener('focus', refocus)
  window.addEventListener('keydown', onKey)
  document.addEventListener('pointerdown', dismissMenu)
  document.addEventListener('contextmenu', noNativeMenu)
  if (!win) {
    desk.err = '请从 FlowDesk 桌面端打开。网页预览无法访问本地 Git。'
    desk.ready = true
    return
  }
  resizeWindow()
  try {
    cleanup.push(
      await win.onCloseRequested((e) => {
        if (locked.value) {
          e.preventDefault()
          dialog('exit')
        }
      }),
    )
    cleanup.push(await watchProgress())
  } catch (e) {
    fail(e)
  }
  await boot()
})
onUnmounted(() => {
  window.removeEventListener('resize', resizeWindow)
  window.removeEventListener('focus', refocus)
  window.removeEventListener('keydown', onKey)
  document.removeEventListener('pointerdown', dismissMenu)
  document.removeEventListener('contextmenu', noNativeMenu)
  cleanup.forEach((f) => f())
})
</script>
<template>
  <div class="app-shell" :class="{ maxed }" data-app="FlowDesk">
    <header class="titlebar" data-tauri-drag-region>
      <div class="brand no-pointer"><img src="./logo.svg" alt="" /><strong>FlowDesk</strong></div>
      <template v-if="repo">
        <span class="vr"></span>
        <button
          class="icon-btn"
          :title="desk.wide || desk.focus ? '展开侧边栏  Ctrl+B' : '收起侧边栏  Ctrl+B'"
          @click="toggleRail"
        >
          <PanelLeftOpen v-if="desk.wide || desk.focus" /><PanelLeftClose v-else />
        </button>
        <button
          class="repo-switch truncate"
          data-id="repos"
          @click="dialog('repos')"
          :title="repo.root"
        >
          <FolderGit2 /><b class="truncate">{{ repo.name }}</b
          ><ChevronDown :size="14" />
        </button>
      </template>
      <div class="spacer drag" data-tauri-drag-region></div>
      <div class="navigator row" v-if="repo">
        <button
          class="icon-btn sm"
          :disabled="!desk.previous.length"
          data-id="back-nav"
          title="上一个查看位置  Alt+←"
          @click="travel('previous')"
        >
          <ChevronLeft />
        </button>
        <button
          class="icon-btn sm"
          :disabled="!desk.forward.length"
          data-id="forward-nav"
          title="下一个查看位置  Alt+→"
          @click="travel('forward')"
        >
          <ChevronRight />
        </button>
        <button
          class="quick-trigger"
          title="快速前往  Ctrl+P"
          data-id="quick-open"
          @click="quick?.show()"
        >
          <Search /><span>快速前往</span><kbd>Ctrl P</kbd>
        </button>
      </div>
      <div class="spacer navigator-gap drag" data-tauri-drag-region></div>
      <div v-if="repo" class="title-actions">
        <button
          class="text-btn"
          :disabled="locked"
          :title="remoteTitle"
          data-id="fetch"
          @click="fetchNow()"
        >
          <RefreshCw :class="{ spin: desk.busy === '获取远程更新' }" />Fetch
        </button>
        <select
          class="inline-select"
          v-if="remotes.length > 1"
          v-model="desk.remote"
          aria-label="选择 Fetch 的远程仓库"
          :title="remoteTitle"
        >
          <option v-for="r in remotes" :key="r">{{ r }}</option>
        </select>
        <button
          class="text-btn"
          :disabled="!selectedLocal || locked"
          :title="'预览并快进更新 ' + (current?.name || '')"
          data-id="pull"
          @click="sync('pull')"
        >
          <ArrowDownToLine />Pull<span v-if="branch?.behind" class="small-counter">{{
            branch.behind
          }}</span>
        </button>
        <button
          class="text-btn"
          :title="protectedName(current?.name || '') ? '主干禁止直接推送' : '预览将要推送的提交'"
          :disabled="!selectedLocal || locked || protectedName(current?.name || '')"
          data-id="push"
          @click="sync('push')"
        >
          <ArrowUpFromLine />Push<span v-if="branch?.ahead" class="small-counter">{{
            branch.ahead
          }}</span>
        </button>
        <span class="vr"></span>
        <button v-if="running" class="primary compact" data-id="task-progress" @click="panel('merge')">
          <LoaderCircle class="spin" />{{ flow.restore ? '恢复中' : flow.pull ? '拉取中' : '合并中' }}
          {{ lastStep?.percent || 0 }}%
        </button>
        <button
          v-else
          class="primary compact"
          data-id="merge"
          title="预检合并范围和完成方式  Ctrl+M"
          :disabled="noBranch"
          @click="startMerge()"
        >
          <GitPullRequestArrow />{{ flow.state === 'review' ? '继续处理合并' : '新建合并请求' }}
        </button>
      </div>
      <div class="window-buttons">
        <button title="最小化" @click="win?.minimize()"><Minus /></button>
        <button :title="maxed ? '还原' : '最大化'" @click="win?.toggleMaximize()">
          <Copy v-if="maxed" /><Square v-else />
        </button>
        <button title="关闭" @click="quit"><X /></button>
      </div>
    </header>
    <div class="workspace" v-if="repo" :style="panes">
      <aside class="sidebar pane" v-show="!desk.focus && !desk.wide">
        <Sidebar ref="sidebar" />
        <div class="resize-handle" @pointerdown="resize($event, 'nav')" @dblclick="side = 278" />
      </aside>
      <section v-show="!desk.focus" class="activity pane" aria-label="提交与更改">
        <Activity />
        <div class="resize-handle" @pointerdown="resize($event, 'history')" @dblclick="middle = 306" />
      </section>
      <main class="right pane">
        <nav class="panel-nav">
          <button
            :class="{ active: desk.panel === 'inspect' }"
            data-id="inspect-tab"
            @click="panel('inspect')"
          >
            <FileCode2 />{{ working ? '更改详情' : '提交详情' }}
          </button>
          <button
            :class="{ active: desk.panel === 'merge' }"
            data-id="merge-tab"
            @click="flow.state === 'idle' ? startMerge() : panel('merge')"
          >
            <GitMerge />{{ flow.restore || flow.pull ? '操作进度' : running ? '合并中' : '合并进度'
            }}<i v-if="flow.state === 'review'" class="ping amber"></i
            ><i v-if="running" class="ping pulse"></i>
          </button>
          <button v-if="desk.panel === 'compare'" class="active" @click="exitComparison">
            <GitCompare />{{
              comparison?.kind === 'plan'
                ? '合并预览'
                : comparison?.kind === 'history'
                  ? '操作前后'
                  : '分支比较'
            }}
          </button>
          <button
            v-if="desk.panel === 'settings' || desk.panel === 'records'"
            class="active"
            @click="panel('inspect')"
          >
            <Settings2 v-if="desk.panel === 'settings'" /><History v-else />{{
              desk.panel === 'settings' ? '设置' : '操作记录'
            }}
          </button>
          <button
            v-else-if="desk.panel !== 'compare'"
            data-id="trees-tab"
            :class="{ active: desk.panel === 'trees' }"
            @click="panel('trees')"
          >
            <Network />工作树
          </button>
          <button
            v-if="!['compare', 'settings', 'records'].includes(desk.panel)"
            data-id="stashes-tab"
            :title="
              desk.snap?.automaticStashes
                ? '有 ' + desk.snap.automaticStashes + ' 条自动搁置仍保留，点击查看'
                : '搁置与恢复 · Git Stash  Ctrl+Shift+S'
            "
            :class="{ active: desk.panel === 'stashes' }"
            @click="stashes()"
          >
            <Archive />搁置<span
              class="stash-total"
              :class="{ retained: desk.snap?.automaticStashes }"
              v-if="desk.snap?.stashCount"
              >{{ desk.snap.stashCount }}</span
            >
          </button>
          <div class="spacer"></div>
          <button
            class="icon-btn"
            v-if="desk.panel === 'inspect' || desk.panel === 'compare' || desk.focus"
            :title="desk.focus ? '还原工作区  Esc' : '专注查看'"
            @click="desk.focus = !desk.focus"
          >
            <Minimize2 v-if="desk.focus" /><Maximize2 v-else />
          </button>
          <button class="icon-btn" v-else title="返回详情  Esc" @click="panel('inspect')"><X /></button>
        </nav>
        <Inspector v-show="desk.panel === 'inspect'" />
        <Comparison v-if="desk.panel === 'compare' && comparison" ref="comparing" />
        <MergePanel v-if="desk.panel === 'merge'" />
        <Worktrees v-if="desk.panel === 'trees'" />
        <Stashes v-if="desk.panel === 'stashes'" :key="desk.id" />
        <Preferences v-if="desk.panel === 'settings'" />
        <HistoryLog v-if="desk.panel === 'records'" />
      </main>
    </div>
    <Welcome v-else />
    <footer class="statusbar" v-if="repo">
      <button
        class="truncate"
        v-if="current"
        :title="current.tree?.path || current.name"
        @click="current.tree ? dialog('tree') : dialog('repos')"
      >
        <Network /><span class="truncate">{{ current.name }}</span>
      </button>
      <button v-if="desk.remote" @click="settings('remote')" :title="desk.snap?.remotes[desk.remote]">
        <Cloud />{{ desk.remote
        }}<span class="status-extra" v-if="repo.lastFetch">
          · {{ repo.lastFetch.slice(5, 16) }} 获取</span
        >
      </button>
      <button v-if="desk.snap?.orphanJobs.length" class="warn" @click="panel('records')">
        <TriangleAlert />待检查的隔离目录
      </button>
      <div class="spacer"></div>
      <button v-if="desk.busy" class="busy-inline" @click="running ? panel('merge') : null">
        <LoaderCircle class="spin" />{{ running ? lastStep?.message || desk.busy : desk.busy }}
      </button>
      <button v-if="desk.cancelable" @click="stop()" :disabled="desk.stopping">
        {{ desk.stopping ? '停止中' : '停止' }}
      </button>
      <span v-if="!desk.busy" class="status-extra">拖动分支到目标即可预检合并</span>
      <button
        class="tool-agent"
        @click="settings('agent')"
        :title="(currentAgent?.status || '') + ' · ' + currentModel"
      >
        <i
          v-if="!prefs?.aiDisabled"
          class="ping"
          :class="{
            ok: currentAgent?.detected && currentAgent.status !== '未登录',
            amber: !currentAgent?.detected || currentAgent.status === '未登录',
          }"
        ></i
        >{{ prefs?.aiDisabled ? 'AI 已关闭' : currentAgent?.name || '配置 AI' }}
      </button>
      <button data-id="help" title="快捷键与诊断  ?" @click="dialog('help')"><Keyboard /></button>
      <button
        title="刷新本地状态  F5"
        data-id="refresh"
        :disabled="desk.refreshing || !!desk.busy"
        @click="refresh()"
      >
        <RefreshCw :class="{ spin: desk.refreshing }" />刷新
      </button>
    </footer>
    <ContextMenu v-if="desk.context" />
    <QuickOpen v-if="repo" ref="quick" />
    <Modals v-if="desk.dialog" :key="desk.dialog + desk.modalData" />
    <div class="notifications" role="status" aria-live="polite">
      <div v-for="n in desk.notifications" :key="n.id" class="toast" :class="n.tone">
        <TriangleAlert v-if="n.tone === 'error'" /><CheckCircle2
          v-else-if="n.tone === 'success'"
        /><Info v-else />
        <div class="toast-text">{{ n.message }}</div>
        <button v-if="n.link" class="link-btn" @click="openNotice(n)">
          {{ n.link }}
        </button>
        <button class="icon-btn sm" title="关闭通知" @click="dismiss(n.id)"><X /></button>
      </div>
    </div>
  </div>
</template>
