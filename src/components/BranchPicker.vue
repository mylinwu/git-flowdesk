<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { Check, ChevronDown, Cloud, GitBranch, Search } from '@lucide/vue'
import { oidShort, pretty } from '../lib/format'
import type { Entry } from '../lib/types'

const props = defineProps<{ title: string; entries: Entry[]; exclude: string }>()
const value = defineModel<string>({ required: true })
const anchor = ref<HTMLDivElement>(),
  search = ref<HTMLInputElement>(),
  trigger = ref<HTMLButtonElement>()
const open = ref(false),
  q = ref(''),
  index = ref(0)
const items = computed(() => {
  const term = q.value.trim().toLowerCase()
  return props.entries
    .filter((e) => e.ref !== props.exclude && e.name.toLowerCase().includes(term))
    .slice(0, 100)
})
watch(q, () => (index.value = 0))
async function toggle() {
  open.value = !open.value
  if (!open.value) return
  q.value = ''
  await nextTick()
  index.value = Math.max(
    0,
    items.value.findIndex((e) => e.ref === value.value),
  )
  search.value?.focus()
  scrollToActive()
}
function close() {
  open.value = false
  trigger.value?.focus()
}
function pick(ref?: string) {
  if (!ref) return
  value.value = ref
  close()
}
function scrollToActive() {
  nextTick(() => anchor.value?.querySelector('.active')?.scrollIntoView({ block: 'nearest' }))
}
function move(delta: number) {
  if (!items.value.length) return
  index.value = (index.value + delta + items.value.length) % items.value.length
  scrollToActive()
}
function dismiss(e: Event) {
  if (!anchor.value?.contains(e.target as Node)) open.value = false
}
onMounted(() => document.addEventListener('pointerdown', dismiss))
onUnmounted(() => document.removeEventListener('pointerdown', dismiss))
</script>
<template>
  <div
    class="branch-pick"
    ref="anchor"
    @keydown.esc.stop.prevent="close"
    @focusout="
      (e) => {
        if (!anchor?.contains(e.relatedTarget as Node)) open = false
      }
    "
  >
    <button
      class="trigger row"
      ref="trigger"
      @click="toggle"
      :aria-expanded="open"
      :aria-label="title"
      :title="value"
    >
      <span class="muted">{{ title }}</span>
      <Cloud v-if="value.startsWith('refs/remotes/')" /><GitBranch v-else />
      <b class="truncate">{{ value ? pretty(value) : '选择分支' }}</b><ChevronDown />
    </button>
    <div class="popup options" v-if="open">
      <div class="search">
        <Search /><input
          v-model="q"
          placeholder="按分支名查找"
          ref="search"
          autocomplete="off"
          :aria-label="'查找' + title"
          @keydown.down.prevent="move(1)"
          @keydown.up.prevent="move(-1)"
          @keydown.enter.prevent="
            (e) => {
              if (!e.isComposing) pick(items[index]?.ref)
            }
          "
        />
      </div>
      <div class="scroll">
        <button
          v-for="(e, i) in items"
          :key="e.key"
          :class="{ active: i === index }"
          :title="e.ref"
          @mousedown.prevent
          @click="pick(e.ref)"
          :data-ref="e.ref"
        >
          <Cloud v-if="e.type === 'remote'" /><GitBranch v-else /><span class="truncate">{{
            e.name
          }}</span>
          <span class="spacer"></span><Check v-if="value === e.ref" /><code v-else>{{
            oidShort(e.oid)
          }}</code>
        </button>
        <div class="state-line" v-if="!items.length">没有匹配的分支</div>
        <div class="more" v-if="items.length === 100">显示前 100 条，可输入更精确的名称</div>
      </div>
    </div>
  </div>
</template>
<style scoped>
.branch-pick {
  min-width: 0;
  position: relative;
}
.trigger {
  width: 100%;
  height: 38px;
  gap: 7px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: 9px;
}
.trigger b {
  text-align: left;
  flex: 1;
  font-weight: 550;
}
.trigger svg {
  color: var(--muted);
  width: 14px;
}
.trigger .muted {
  font-size: 11.5px;
}
.trigger:hover {
  background: var(--subtle);
}
.trigger[aria-expanded='true'] {
  border-color: var(--accent);
}
.options {
  position: absolute;
  top: 44px;
  left: 0;
  width: max(100%, min(365px, 83cqw));
  z-index: 6;
  padding: 7px;
}
.branch-pick:last-of-type .options {
  right: 0;
  left: auto;
}
.options .scroll {
  max-height: min(36vh, 298px);
  margin-top: 6px;
}
.options button {
  width: 100%;
  font-size: 12px;
  gap: 7px;
  border-radius: 6px;
  padding: 8px;
}
.options button.active {
  background: var(--lavender);
  color: var(--accent);
}
.options button:hover {
  background: var(--hover);
  color: var(--text);
}
.options code,
.more {
  font-size: 11px;
  color: var(--muted);
}
.more {
  padding: 8px;
  text-align: center;
}
@container inspector (max-width:590px) {
  .trigger {
    gap: 5px;
    padding: 0 8px;
  }
  .trigger svg:first-of-type {
    display: none;
  }
}
</style>
