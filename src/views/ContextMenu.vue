<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  GitMerge,
  GitCompare,
  GitPullRequestArrow,
  CornerDownRight,
  Network,
  FolderOpen,
  ArrowDownToLine,
  ArrowUpFromLine,
  Copy,
  Trash2,
  GitBranchPlus,
  Settings2,
  Files,
  Archive,
  SquareCode,
  RotateCw,
  CloudDownload,
  History,
} from '@lucide/vue'
import {
  desk,
  dialog,
  choose,
  copy,
  reveal,
  stashes,
  fetchNow,
  sync,
  remotes,
  openEditor,
  editor,
} from '../lib/desk'
import { startMerge } from '../lib/merge'
import { compareBranches } from '../lib/comparison'
import { defaultTarget, pretty, protectedName } from '../lib/format'
const e = computed(() => desk.context!.entry)
const tree = computed(() => e.value.tree)
const test = computed(() => desk.snap && defaultTarget(desk.snap, tree.value))
const menu = ref<HTMLElement>()
const x = ref(0),
  y = ref(0)
watch(
  () => desk.context,
  async (c) => {
    if (!c) return
    await nextTick()
    if (!menu.value) return
    x.value = Math.max(6, Math.min(c.x, innerWidth - menu.value.offsetWidth - 8))
    y.value = Math.max(6, Math.min(c.y, innerHeight - menu.value.offsetHeight - 8))
    menu.value.focus()
  },
  { immediate: true },
)
function click(ev: MouseEvent) {
  if ((ev.target as HTMLElement).closest('button')) desk.context = undefined
}
function cycle(ev: KeyboardEvent) {
  if (!['ArrowUp', 'ArrowDown'].includes(ev.key)) return
  const buttons = [...menu.value!.querySelectorAll('button:not(:disabled)')] as HTMLButtonElement[]
  const i = buttons.indexOf(document.activeElement as HTMLButtonElement)
  buttons[(i + (ev.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length]?.focus()
  ev.preventDefault()
}
</script>
<template>
  <div
    v-if="desk.context"
    class="context-menu popup scroll"
    ref="menu"
    role="menu"
    tabindex="-1"
    :style="{ left: x + 'px', top: y + 'px' }"
    @click="click"
    @keydown="cycle"
  >
    <div class="menu-label truncate">{{ e.name }}</div>
    <button v-if="e.ref" @click="startMerge(e)">
      <GitPullRequestArrow />新建合并请求<span class="spacer"></span><kbd>Ctrl M</kbd>
    </button>
    <button
      v-if="e.type !== 'remote' && e.ref && !protectedName(e.name)"
      @click="startMerge(e, 'into')"
    >
      <CornerDownRight />合并到此分支…
    </button>
    <button v-if="tree?.info?.back" @click="startMerge(e, 'back')">
      <GitMerge /><span class="truncate">合回 {{ tree.info.back }}</span>
    </button>
    <button
      v-if="
        test &&
        e.ref &&
        e.name !== test &&
        !protectedName(e.name) &&
        !['test', 'dev', 'prod'].includes(e.name) &&
        (!tree?.info?.back || tree.integrated)
      "
      @click="startMerge(e, 'test')"
    >
      <GitMerge /><span class="truncate">合入 {{ test }}</span>
    </button>
    <button
      v-if="
        e.type !== 'remote' &&
        e.ref &&
        !protectedName(e.name) &&
        desk.snap?.primaryRef &&
        e.ref !== desk.snap?.primaryRef
      "
      @click="startMerge(e, 'base')"
    >
      <RotateCw />同步 {{ pretty(desk.snap.primaryRef) }} 到此分支
    </button>
    <hr />
    <button v-if="e.ref && e.oid" data-id="compare-branches" @click="compareBranches(e)">
      <GitCompare />比较分支…<span class="spacer"></span><kbd>Ctrl Shift D</kbd>
    </button>
    <button v-if="tree && !tree.missing" @click="choose(e, 'work')"><Files />查看更改与提交</button>
    <button v-if="tree && !tree.missing" data-id="open-stashes" @click="stashes(e)">
      <Archive />搁置与恢复…
    </button>
    <button v-if="e.oid" @click="choose(e, 'history')"><History />查看提交记录</button>
    <button
      v-if="e.ref"
      :disabled="!!desk.busy"
      @click="
        dialog('new', e, e.type === 'local' && !tree && !protectedName(e.name) ? 'existing' : 'new')
      "
    >
      <Network />{{
        e.type === 'local' && !tree && !protectedName(e.name)
          ? '为此分支创建工作树'
          : '基于此分支新建工作树'
      }}
    </button>
    <button v-if="tree" @click="dialog('tree', e)"><Settings2 />工作树与合回设置</button>
    <hr v-if="remotes.length" />
    <button
      v-if="remotes.length"
      :disabled="!!desk.busy"
      @click="fetchNow(e.type === 'remote' ? e.name.split('/')[0] : desk.remote)"
    >
      <CloudDownload />Fetch 获取远程更新
    </button>
    <button v-if="e.type === 'remote'" :disabled="!!desk.busy" @click="dialog('track', e)">
      <GitBranchPlus />创建本地跟踪分支
    </button>
    <template v-if="remotes.length && e.type !== 'remote' && e.ref">
      <button :disabled="!!desk.busy" @click="sync('pull', e)"><ArrowDownToLine />Pull 快进拉取</button>
      <button :disabled="!!desk.busy || protectedName(e.name)" @click="sync('push', e)">
        <ArrowUpFromLine />Push 推送分支
      </button>
    </template>
    <hr />
    <button v-if="e.ref" @click="copy(e.name, '分支名已复制')"><Copy />复制分支名</button>
    <button v-if="editor && tree && !tree.missing" @click="openEditor(e)" data-id="open-editor">
      <SquareCode />在 {{ editor }} 中打开<span class="spacer"></span><kbd>Ctrl E</kbd>
    </button>
    <button v-if="tree && !tree.missing" @click="reveal(e)"><FolderOpen />在资源管理器中打开</button>
    <button
      v-if="tree && !tree.main"
      class="danger-text"
      :disabled="!!desk.busy || tree.missing"
      @click="dialog('clean', e)"
    >
      <Trash2 />清理工作树…
    </button>
  </div>
</template>
