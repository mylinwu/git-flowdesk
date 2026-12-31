<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { LoaderCircle, TriangleAlert } from '@lucide/vue'
import { desk } from '../lib/desk'
import { rpc } from '../lib/api'
import { layoutOf } from '../lib/fileTree'
import { userError } from '../lib/format'
import type { Patch, StashPart } from '../lib/types'
import ChangeList from './ChangeList.vue'
import FileBadge from './FileBadge.vue'
import DiffCode from './DiffCode.vue'

const props = defineProps<{ oid: string }>()
const parts = ref<StashPart[]>([])
const tab = ref(0)
const selected = ref('')
const part = computed(() => parts.value[tab.value])
const layout = computed(() => layoutOf(part.value?.files || [], desk.fileTree))
const file = computed(() => layout.value.files.find((f) => f.path === selected.value))
const patch = ref<Patch>()
const reading = ref(false)
const loading = ref(true)
const issue = ref('')
const problem = ref('')
watch(
  () => props.oid,
  async (oid, _, onCleanup) => {
    let active = true
    onCleanup(() => (active = false))
    parts.value = []
    tab.value = 0
    loading.value = true
    issue.value = ''
    try {
      const data = await rpc<StashPart[]>('inspectStash', desk.id, { oid })
      if (active) parts.value = data
    } catch (e) {
      if (active) issue.value = userError(e)
    } finally {
      if (active) loading.value = false
    }
  },
  { immediate: true },
)
watch(part, () => (selected.value = layout.value.files[0]?.path || ''))
watch([part, selected], async ([pair, path], _, onCleanup) => {
  let active = true
  onCleanup(() => (active = false))
  patch.value = undefined
  problem.value = ''
  reading.value = false
  if (!pair || !file.value || file.value.binary) return
  reading.value = true
  try {
    const result = await rpc<Patch>('rangePatch', desk.id, {
      before: pair.before,
      after: pair.after,
      file: path,
    })
    if (active) patch.value = result
  } catch (e) {
    if (active) problem.value = userError(e)
  } finally {
    if (active) reading.value = false
  }
})
</script>
<template>
  <div class="shelf-diff" data-id="stash-diff">
    <div v-if="loading" class="state-line"><LoaderCircle class="spin" />正在读取改动</div>
    <div v-else-if="issue" class="notice error">
      <TriangleAlert /><span>{{ issue }}</span>
    </div>
    <template v-else-if="part">
      <div class="parts row">
        <button
          v-for="(item, i) in parts"
          :key="item.name"
          data-id="stash-part"
          class="text-btn"
          :aria-pressed="tab === i"
          :class="{ chosen: tab === i }"
          @click="tab = i"
        >
          {{ item.name }}<span>{{ item.count }}</span>
        </button>
      </div>
      <div class="file-box">
        <ChangeList
          :comparison="layout"
          :current-path="selected"
          :scope="'stash:' + desk.id + ':' + oid + ':' + part.name"
          @open="selected = $event"
        >
          <template #heading
            ><span class="muted">{{
              part.count > part.files.length ? '显示前 ' + part.files.length + ' 个文件' : '改动文件'
            }}</span></template
          >
        </ChangeList>
      </div>
      <article v-if="file" class="change-card">
        <header class="diff-head row">
          <FileBadge :path="file.path" /><b :title="file.path" class="truncate selectable">{{
            file.path
          }}</b>
          <span class="spacer"></span>
          <template v-if="!file.binary">
            <span class="added">+{{ file.plus }}</span
            ><span class="removed">−{{ file.minus }}</span>
          </template>
        </header>
        <div class="state-line" v-if="reading"><LoaderCircle class="spin" />读取差异</div>
        <div v-else-if="problem" class="notice error">{{ problem }}</div>
        <div v-else-if="file.binary || patch?.binary" class="state-line">二进制文件</div>
        <template v-else>
          <div v-if="patch?.truncated" class="state-line">文件较大，仅显示部分差异</div>
          <DiffCode v-if="patch?.content" :content="patch.content" :split="false" />
          <div v-else class="state-line">没有文本差异</div>
        </template>
      </article>
    </template>
    <div class="state-line" v-else>没有可预览的文件</div>
  </div>
</template>
<style scoped>
.shelf-diff {
  border-top: 1px solid var(--line);
  padding: 9px 14px 14px;
}
.parts {
  gap: 6px;
  flex-wrap: wrap;
}
.parts button {
  font-size: 12px;
  color: var(--label);
  min-height: 29px;
}
.parts button.chosen {
  color: var(--accent);
  background: var(--lavender);
}
.parts span {
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  opacity: 0.85;
}
.file-box {
  margin: 5px 0 12px;
}
.diff-head {
  min-height: 37px;
  font-size: 12px;
}
@container inspector (max-width:465px) {
  .shelf-diff {
    padding: 8px;
  }
  .parts {
    gap: 3px;
  }
  .parts button {
    padding: 4px 6px;
  }
}
</style>
