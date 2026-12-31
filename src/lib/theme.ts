import { ref, watch } from 'vue'
export const theme = ref(localStorage.getItem('color-scheme') || 'light')
const darkMode = window.matchMedia('(prefers-color-scheme: dark)')
function paint() {
  const dark = theme.value === 'dark' || (theme.value === 'system' && darkMode.matches)
  document.documentElement.dataset.scheme = dark ? 'dark' : 'light'
  localStorage.setItem('color-scheme', theme.value)
}
watch(theme, paint, { immediate: true })
darkMode.addEventListener('change', paint)
