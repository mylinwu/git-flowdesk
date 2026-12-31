import { computed, nextTick, ref, watch, type Ref } from 'vue'
import type { TreeRow } from './fileTree'

// 普通任务使用原生列表布局。长清单的窗口只影响 DOM，选择、查找和提交都基于完整路径数组。
const rowHeight = 32
const overscan = 12
export function useFileViewport(element: Ref<HTMLElement | undefined>, rows: Readonly<Ref<TreeRow[]>>) {
  const scroll = ref(0),
    height = ref(0)
  const windowed = computed(() => rows.value.length > 200)
  const window = computed(() => {
    const list = rows.value
    if (!windowed.value) return { rows: list, start: 0, top: 0, bottom: 0 }
    const visible = Math.ceil((height.value || 520) / rowHeight) + 1
    const first = Math.min(Math.floor(scroll.value / rowHeight), list.length - visible)
    const start = Math.max(0, first - overscan)
    const end = Math.min(list.length, Math.max(0, first) + visible + overscan)
    return {
      rows: list.slice(start, end),
      start,
      top: start * rowHeight,
      bottom: (list.length - end) * rowHeight,
    }
  })
  watch(
    element,
    (el, _, cleanup) => {
      if (!el) return
      const measure = () => {
        scroll.value = el.scrollTop
        height.value = el.clientHeight
      }
      const observer = new ResizeObserver(measure)
      observer.observe(el)
      el.addEventListener('scroll', measure, { passive: true })
      measure()
      cleanup(() => {
        observer.disconnect()
        el.removeEventListener('scroll', measure)
      })
    },
    { flush: 'post' },
  )
  async function reveal(index: number, focus = false) {
    if (index < 0 || index >= rows.value.length) return
    await nextTick()
    const el = element.value
    if (!el) return
    if (windowed.value) {
      const top = index * rowHeight
      if (top < el.scrollTop || top + rowHeight > el.scrollTop + el.clientHeight) {
        el.scrollTop = Math.max(0, top - Math.floor(el.clientHeight / 2) + rowHeight / 2)
        scroll.value = el.scrollTop
        await nextTick()
      }
    }
    const button = el.querySelector<HTMLElement>('[data-row="' + index + '"]')
    if (!button) return
    const v = el.getBoundingClientRect(),
      b = button.getBoundingClientRect()
    if (b.bottom > v.bottom) el.scrollTop += b.bottom - v.bottom + 2
    else if (b.top < v.top) el.scrollTop += b.top - v.top - 2
    if (focus) button.focus({ preventScroll: true })
  }
  return { windowed, window, reveal, rowHeight }
}
