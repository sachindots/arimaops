import { useState, useMemo } from 'preact/hooks'
import { Plus, ChevronLeft, ChevronRight, Play, Trash2, CheckCircle2, Flag } from 'lucide-react'
import { COLUMNS, PRIORITIES, ensureBoard, activeSprint, sprintStats, syncGoalWithRun } from './board.mjs'
import { uid } from './sessions.mjs'
import { IconButton } from './controls.jsx'

const AGENT_OPTIONS = ['', 'Antigravity', 'Claude', 'Codex', 'Copilot']

function colIndex(id) {
  return Math.max(0, COLUMNS.findIndex(c => c.id === id))
}

export function BoardPage({ p, rooms, desk, openRun }) {
  const raw = rooms.books[p.id]?.board
  const board = useMemo(() => {
    const b = ensureBoard(raw)
    if (!desk?.byId) return b
    return {
      ...b,
      goals: b.goals.map(g => (g.runId && desk.byId[g.runId] ? syncGoalWithRun(g, desk.byId[g.runId]) : g)),
    }
  }, [raw, desk?.byId])

  const defaultSprint = activeSprint(board)
  const [selectedSprint, setSelectedSprint] = useState(defaultSprint?.id || '')
  const [newSprintOpen, setNewSprintOpen] = useState(false)
  const [sprintName, setSprintName] = useState('')
  const [sprintGoal, setSprintGoal] = useState('')
  const [title, setTitle] = useState('')
  const [priority, setPriority] = useState('medium')
  const [agent, setAgent] = useState('')
  const [targetCol, setTargetCol] = useState('todo')

  const currentSprintId =
    selectedSprint && (selectedSprint === '__all__' || board.sprints.some(s => s.id === selectedSprint))
      ? selectedSprint
      : defaultSprint?.id || '__all__'
  const currentSprint = board.sprints.find(s => s.id === currentSprintId) || null
  const filterSprintId = currentSprintId === '__all__' ? '' : currentSprintId
  const stats = sprintStats(board, filterSprintId)
  const visibleGoals = filterSprintId
    ? board.goals.filter(g => g.sprintId === filterSprintId)
    : board.goals

  function persist(next) {
    rooms.change(p.id, { board: next }, true)
  }

  function createSprint(e) {
    e.preventDefault()
    const name = sprintName.trim()
    if (!name) return
    const id = 'sp-' + uid()
    const sprint = { id, name, goal: sprintGoal.trim(), status: 'active', created: Date.now(), closedAt: 0 }
    persist({ ...board, sprints: [...board.sprints, sprint] })
    setSelectedSprint(id)
    setSprintName('')
    setSprintGoal('')
    setNewSprintOpen(false)
  }

  function closeSprint() {
    if (!currentSprint || currentSprint.status === 'closed') return
    const sprints = board.sprints.map(s =>
      s.id === currentSprint.id ? { ...s, status: 'closed', closedAt: Date.now() } : s
    )
    persist({ ...board, sprints })
  }

  function addGoal(e) {
    e.preventDefault()
    const clean = title.trim()
    if (!clean) return
    const now = Date.now()
    const goal = {
      id: 'gl-' + uid(),
      title: clean,
      column: targetCol,
      priority,
      sprintId: currentSprint?.id || '',
      agent,
      runId: '',
      created: now,
      updated: now,
    }
    persist({ ...board, goals: [goal, ...board.goals] })
    setTitle('')
  }

  function moveGoal(id, delta) {
    const goals = board.goals.map(g => {
      if (g.id !== id) return g
      const next = Math.min(COLUMNS.length - 1, Math.max(0, colIndex(g.column) + delta))
      return { ...g, column: COLUMNS[next].id, updated: Date.now() }
    })
    persist({ ...board, goals })
  }

  function deleteGoal(id) {
    persist({ ...board, goals: board.goals.filter(g => g.id !== id) })
  }

  function runGoal(g) {
    if (!desk?.start || p.kind === 'research') return
    const provider = g.agent || 'Antigravity'
    const slot = { id: p.id, name: 'dotDraft', value: g.title, change: () => {} }
    desk.start(p, { provider, model: '', effort: '' }, slot, 'board')
    const goals = board.goals.map(item =>
      item.id === g.id ? { ...item, column: 'in_progress', agent: provider, updated: Date.now() } : item
    )
    persist({ ...board, goals })
  }

  return (
    <section class="board-page">
      <div class="board-head">
        <div class="board-title-row">
          <div>
            <h1>Goal Board</h1>
            <p class="board-sub">Track sprints, priorities, and linked agent runs for {p.name}.</p>
          </div>
          <div class="line board-sprint-controls">
            <select
              aria-label="Select sprint"
              value={currentSprintId}
              onChange={e => setSelectedSprint(e.currentTarget.value)}
            >
              <option value="__all__">All goals ({board.goals.length})</option>
              {board.sprints.map(s => (
                <option key={s.id} value={s.id}>
                  {s.name} ({s.status})
                </option>
              ))}
            </select>
            <button class="secondary" onClick={() => setNewSprintOpen(v => !v)}>
              <Plus /> New sprint
            </button>
            {currentSprint && currentSprint.status === 'active' && (
              <button class="quiet" onClick={closeSprint}>
                <CheckCircle2 /> Close sprint
              </button>
            )}
          </div>
        </div>

        {newSprintOpen && (
          <form class="board-sprint-form" onSubmit={createSprint}>
            <input
              aria-label="Sprint name"
              placeholder="Sprint name (e.g. Sprint 4 · ADE Launch)"
              value={sprintName}
              onInput={e => setSprintName(e.currentTarget.value)}
            />
            <input
              aria-label="Sprint goal"
              placeholder="Focus / definition of done (optional)"
              value={sprintGoal}
              onInput={e => setSprintGoal(e.currentTarget.value)}
            />
            <button class="primary" type="submit">Create sprint</button>
            <button class="quiet" type="button" onClick={() => setNewSprintOpen(false)}>Cancel</button>
          </form>
        )}

        <div class="board-progress-wrap">
          <div class="board-progress-meta">
            <span>
              <strong>{currentSprint ? currentSprint.name : 'All goals'}</strong>
              {currentSprint?.goal ? ` · ${currentSprint.goal}` : ''}
            </span>
            <span class="mono">{stats.done}/{stats.total} done · {stats.pct}%</span>
          </div>
          <div class="board-progress-track" role="progressbar" aria-valuenow={stats.pct} aria-valuemin="0" aria-valuemax="100">
            <span class="board-progress-fill" style={{ width: `${stats.pct}%` }} />
          </div>
        </div>

        <form class="board-add-form" onSubmit={addGoal}>
          <input
            aria-label="New goal"
            placeholder="Add a goal or task to the board…"
            value={title}
            onInput={e => setTitle(e.currentTarget.value)}
          />
          <select aria-label="Goal priority" value={priority} onChange={e => setPriority(e.currentTarget.value)}>
            {PRIORITIES.map(pr => (
              <option key={pr} value={pr}>{pr[0].toUpperCase() + pr.slice(1)}</option>
            ))}
          </select>
          <select aria-label="Goal column" value={targetCol} onChange={e => setTargetCol(e.currentTarget.value)}>
            {COLUMNS.map(c => (
              <option key={c.id} value={c.id}>{c.label}</option>
            ))}
          </select>
          <select aria-label="Assigned agent" value={agent} onChange={e => setAgent(e.currentTarget.value)}>
            {AGENT_OPTIONS.map(a => (
              <option key={a || 'none'} value={a}>{a || 'Any agent'}</option>
            ))}
          </select>
          <button class="primary" type="submit"><Plus /> Add goal</button>
        </form>
      </div>

      <div class="kanban-grid">
        {COLUMNS.map((col, idx) => {
          const items = visibleGoals.filter(g => g.column === col.id)
          return (
            <div class={'kanban-col col-' + col.id} key={col.id} data-column={col.id}>
              <div class="kanban-col-head">
                <strong>{col.label}</strong>
                <span class="kanban-count mono">{items.length}</span>
              </div>
              <div class="kanban-cards">
                {!items.length && <div class="kanban-empty">No goals</div>}
                {items.map(g => {
                  const linked = g.runId && desk?.byId?.[g.runId]
                  return (
                    <article class="kanban-card" key={g.id}>
                      <div class="kanban-card-top">
                        <span class={'prio-badge prio-' + g.priority}>
                          <Flag /> {g.priority}
                        </span>
                        {g.agent && <span class="agent-chip mono">{g.agent}</span>}
                      </div>
                      <p class="kanban-card-title">{g.title}</p>
                      {linked && (
                        <button class="quiet linked-run" onClick={() => openRun?.(linked)}>
                          {linked.provider} · {linked.state}
                        </button>
                      )}
                      <div class="kanban-card-actions">
                        <div class="line">
                          <IconButton label="Move left" action={() => moveGoal(g.id, -1)} disabled={idx === 0}>
                            <ChevronLeft />
                          </IconButton>
                          <IconButton label="Move right" action={() => moveGoal(g.id, 1)} disabled={idx === COLUMNS.length - 1}>
                            <ChevronRight />
                          </IconButton>
                        </div>
                        <div class="line">
                          {p.kind !== 'research' && col.id !== 'done' && (
                            <button class="quiet cyan" onClick={() => runGoal(g)} title="Run with agent">
                              <Play /> Run
                            </button>
                          )}
                          <IconButton label="Delete goal" action={() => deleteGoal(g.id)}>
                            <Trash2 />
                          </IconButton>
                        </div>
                      </div>
                    </article>
                  )
                })}
              </div>
            </div>
          )
        })}
      </div>
    </section>
  )
}
