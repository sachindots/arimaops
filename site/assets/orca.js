// Lightweight interactions for arimaops.tech: copy boxes, video chapters, screenshot tabs.
(() => {
  // Copy command buttons
  document.querySelectorAll('[data-copy]').forEach(btn => {
    btn.addEventListener('click', async () => {
      const target = document.getElementById(btn.getAttribute('data-copy'))
      if (!target) return
      const orig = btn.textContent
      try {
        await navigator.clipboard.writeText(target.textContent.trim())
        btn.textContent = 'Copied'
      } catch {
        btn.textContent = 'Failed'
      }
      setTimeout(() => { btn.textContent = orig }, 1400)
    })
  })

  // Tour / How-To video chapters (supports #tour-video and #howto-video)
  function wireChapters(videoId) {
    const video = document.getElementById(videoId)
    if (!video) return
    const scope = video.closest('.tour-wrap') || document
    const chapterBtns = Array.from(scope.querySelectorAll('[data-seek]'))
    if (!chapterBtns.length) return
    const marks = chapterBtns.map(b => Number(b.getAttribute('data-seek')) || 0)
    const setActive = idx => {
      chapterBtns.forEach((b, i) => b.classList.toggle('on', i === idx))
    }
    setActive(0)
    chapterBtns.forEach((btn, idx) => {
      btn.addEventListener('click', () => {
        video.currentTime = marks[idx]
        setActive(idx)
        video.play().catch(() => {})
      })
    })
    video.addEventListener('timeupdate', () => {
      const t = video.currentTime
      let active = 0
      for (let i = 0; i < marks.length; i++) {
        if (t >= marks[i] - 0.15) active = i
      }
      setActive(active)
    })
  }
  wireChapters('tour-video')
  wireChapters('howto-video')

  // Workspace screenshot tabs
  const tabs = Array.from(document.querySelectorAll('[data-shot-tab]'))
  const img = document.getElementById('shot-preview')
  const cap = document.getElementById('shot-caption')
  if (tabs.length && img && cap) {
    tabs.forEach(tab => {
      tab.addEventListener('click', () => {
        tabs.forEach(t => t.setAttribute('aria-selected', String(t === tab)))
        img.src = tab.getAttribute('data-src')
        img.alt = tab.getAttribute('data-alt') || ''
        cap.textContent = tab.getAttribute('data-cap') || ''
      })
    })
  }
})()
