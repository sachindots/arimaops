import { useState, useRef } from 'preact/hooks'
import { memo } from 'preact/compat'

function CodeBlock({ text, lang }) {
  const [label, set] = useState('Copy')
  const ref = useRef()
  async function copy() {
    try {
      if (navigator.clipboard) await navigator.clipboard.writeText(text)
      else {
        window.getSelection().selectAllChildren(ref.current)
        if (!document.execCommand('copy')) throw Error()
      }
      set('Copied')
    } catch {
      window.getSelection()?.selectAllChildren(ref.current)
      set('Press Ctrl+C')
    }
  }
  return (
    <div class="code-block">
      <div class="line">
        <small class="mono">{lang || 'code'}</small>
        <button class="quiet push" onClick={copy}>{label}</button>
      </div>
      <pre ref={ref} tabIndex="0">{text}</pre>
    </div>
  )
}

const INLINE_RE = /(`[^`\n]+`|\*\*\*[^*\n]+\*\*\*|\*\*[^*\n]+\*\*|~~[^~\n]+~~|\[[^\]\n]+\]\([^)\s]+\)|\*[^*\s](?:[^*\n]*[^*\s])?\*|(?<![A-Za-z0-9])_[^_\s](?:[^_\n]*[^_\s])?_(?![A-Za-z0-9]))/g

function inline(text) {
  return String(text || '').split(INLINE_RE).map((s, i) => {
    if (!(i % 2)) return s
    if (s[0] === '`') return <code key={i}>{s.slice(1, -1)}</code>
    if (s.startsWith('***') && s.endsWith('***')) {
      return <strong key={i}><em>{s.slice(3, -3)}</em></strong>
    }
    if (s.startsWith('**') && s.endsWith('**')) {
      return <strong key={i}>{inline(s.slice(2, -2))}</strong>
    }
    if (s.startsWith('~~') && s.endsWith('~~')) {
      return <del key={i}>{inline(s.slice(2, -2))}</del>
    }
    if (s[0] === '*' && s.endsWith('*')) {
      return <em key={i}>{s.slice(1, -1)}</em>
    }
    if (s[0] === '_' && s.endsWith('_')) {
      return <em key={i}>{s.slice(1, -1)}</em>
    }
    const match = /^\[([^\]\n]+)\]\(([^)\s]+)\)$/.exec(s)
    if (match) {
      const [, label, url] = match
      if (/^https?:\/\//i.test(url) && !/[\u0000-\u001f\u2028\u2029]/.test(label)) {
        return <a key={i} href={url} target="_blank" rel="noopener noreferrer">{label}</a>
      }
      return /^https?:\/\//i.test(url) ? label + ' (' + url + ')' : <code key={i}>{label}</code>
    }
    return s
  })
}

function splitTableRow(line) {
  const trimmed = line.trim().replace(/^\|/, '').replace(/\|$/, '')
  return trimmed.split('|').map(cell => cell.trim())
}

function isTableSep(line) {
  const cells = splitTableRow(line)
  return cells.length > 0 && cells.every(c => /^:?-{2,}:?$/.test(c))
}

const LIST_RE = /^\s*([-+*]|\d+\.)\s+(.*)$/
const CHECK_RE = /^\[([ xX])\]\s+(.*)$/
const HR_RE = /^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/

function isBlockStart(lines, idx) {
  const l = lines[idx]
  if (!l || !l.trim()) return true
  if (l.startsWith('```') || /^#{1,6}\s+/.test(l) || /^>\s?/.test(l) || HR_RE.test(l) || LIST_RE.test(l)) {
    return true
  }
  if (l.includes('|') && idx + 1 < lines.length && isTableSep(lines[idx + 1])) return true
  return false
}

export const Markdown = memo(function Markdown({ text }) {
  const lines = String(text || '').split(/\r?\n/)
  const blocks = []
  let i = 0

  while (i < lines.length) {
    const line = lines[i++]
    if (!line.trim()) continue

    if (line.startsWith('```')) {
      const lang = line.slice(3).trim()
      const start = i
      while (i < lines.length && !/^```\s*$/.test(lines[i])) i++
      blocks.push(<CodeBlock key={blocks.length} text={lines.slice(start, i++).join('\n')} lang={lang} />)
    } else if (/^(#{1,6})\s+(.*)$/.test(line)) {
      const m = /^(#{1,6})\s+(.*)$/.exec(line)
      const level = Math.min(6, m[1].length + 1)
      const H = 'h' + level
      blocks.push(<H key={blocks.length}>{inline(m[2])}</H>)
    } else if (HR_RE.test(line)) {
      blocks.push(<hr key={blocks.length} />)
    } else if (line.includes('|') && i < lines.length && isTableSep(lines[i])) {
      const headers = splitTableRow(line)
      i++ // consume separator
      const rows = []
      while (i < lines.length && lines[i].trim() && lines[i].includes('|')) {
        rows.push(splitTableRow(lines[i++]))
      }
      blocks.push(
        <div class="table-wrap" key={blocks.length}>
          <table>
            <thead>
              <tr>{headers.map((h, ci) => <th key={ci}>{inline(h)}</th>)}</tr>
            </thead>
            <tbody>
              {rows.map((row, ri) => (
                <tr key={ri}>
                  {headers.map((_, ci) => <td key={ci}>{inline(row[ci] ?? '')}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )
    } else if (/^>\s?/.test(line)) {
      const quoteLines = [line.replace(/^>\s?/, '')]
      while (i < lines.length && /^>\s?/.test(lines[i])) {
        quoteLines.push(lines[i++].replace(/^>\s?/, ''))
      }
      blocks.push(
        <blockquote key={blocks.length}>
          <Markdown text={quoteLines.join('\n')} />
        </blockquote>
      )
    } else if (LIST_RE.test(line)) {
      const List = /^\s*\d/.test(line) ? 'ol' : 'ul'
      const items = [line]
      while (i < lines.length && LIST_RE.test(lines[i])) items.push(lines[i++])
      blocks.push(
        <List key={blocks.length}>
          {items.map((row, ri) => {
            const body = row.match(LIST_RE)[2]
            const chk = List === 'ul' ? CHECK_RE.exec(body) : null
            if (chk) {
              const checked = chk[1].toLowerCase() === 'x'
              return (
                <li class="task-item" key={ri}>
                  <input type="checkbox" checked={checked} readOnly tabIndex="-1" aria-label={checked ? 'Done' : 'Open'} />
                  <span>{inline(chk[2])}</span>
                </li>
              )
            }
            return <li key={ri}>{inline(body)}</li>
          })}
        </List>
      )
    } else {
      const para = [line]
      while (i < lines.length && !isBlockStart(lines, i)) para.push(lines[i++])
      blocks.push(<p key={blocks.length}>{inline(para.join(' '))}</p>)
    }
  }
  return <div class="markdown prose">{blocks}</div>
})
