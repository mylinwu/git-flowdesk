<script setup lang="ts">
import { ref, watch, nextTick } from 'vue'
import { LoaderCircle, FileText } from '@lucide/vue'
const props = defineProps<{
  content: string
  split: boolean
  from?: string
  to?: string
  path?: string
}>()
const target = ref<HTMLElement>()
const busy = ref(false),
  fallback = ref(false)
let seq = 0
watch(
  () => [props.content, props.split, props.from, props.to, props.path],
  async () => {
    const token = ++seq
    busy.value = true
    fallback.value = false
    await nextTick()
    try {
      const { renderDiff, asPatch } = await import('../lib/diff')
      if (!target.value || token !== seq) return
      const input =
        props.from !== undefined
          ? asPatch(props.path || 'snippet.txt', props.from, props.to || '')
          : props.content
      fallback.value = !renderDiff(target.value, input, props.split)
    } catch {
      if (token === seq) fallback.value = true
    } finally {
      if (token === seq) busy.value = false
    }
  },
  { immediate: true },
)
</script>
<template>
  <div v-if="busy" class="state-line"><LoaderCircle class="spin" />正在排版差异</div>
  <div class="patch-view selectable" :class="{ split }" v-show="!busy && !fallback" ref="target"></div>
  <pre v-if="fallback && content" class="raw-diff selectable">{{ content }}</pre>
  <div v-else-if="fallback" class="state-line"><FileText />无可显示的文本差异</div>
</template>
