<script setup lang="ts">
import { computed } from 'vue'
import { File, Braces, FileText, Image, FileCode2 } from '@lucide/vue'
const props = defineProps<{ path: string }>()
const ext = computed(() => props.path.split('.').pop()?.toLowerCase() || '')
const kinds: Record<string, string> = {
  ts: 'TS',
  tsx: 'TS',
  js: 'JS',
  jsx: 'JS',
  vue: 'V',
  rs: 'RS',
  py: 'Py',
  java: 'J',
  css: '#',
  scss: '#',
  md: 'M',
  html: '<>',
}
</script>
<template>
  <span class="file-badge" :class="'ext-' + ext.replace(/[^a-z]/g, '').slice(0, 12)" aria-hidden="true">
    <template v-if="Object.hasOwn(kinds, ext)">{{ kinds[ext] }}</template>
    <Braces v-else-if="['json', 'yaml', 'yml', 'toml'].includes(ext)" />
    <Image v-else-if="['svg', 'jpg', 'jpeg', 'png', 'webp'].includes(ext)" />
    <FileText v-else-if="['txt', 'log'].includes(ext)" />
    <FileCode2 v-else-if="path.includes('.')" /><File v-else />
  </span>
</template>
