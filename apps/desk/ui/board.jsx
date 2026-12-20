import { useState, useMemo, useEffect } from 'preact/hooks'
import { Plus, ChevronLeft, ChevronRight, Play, Trash2, CheckCircle2, Flag, Pencil, Check, X } from 'lucide-react'
import { COLUMNS, PRIORITIES, ensureBoard, activeSprint, sprintStats, syncGoalWithRun } from './board.mjs'
import { uid } from './sessions.mjs'
import { IconButton } from './controls.jsx'
import { choiceFor, offline, AGENTS } from './tasks.jsx'

const AGENT_OPTIONS = ['', ...AGENTS]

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
  // Keep the column a run moved a goal to, so it stays put after the run is discarded.
  const moved = board.goals.some((g, i) => g.column !== ensureBoard(raw).goals[i]?.column)
  useEffect(() => { if (moved) rooms.change(p.id, { board }, true) }, [moved, board])
  const [runError, setRunError] = useState('')
  const [removed, setRemoved] = useState(null)
  useEffect(() => {
    if (!removed) return
    const timer = setTimeout(() => setRemoved(null), 8000)
    return () => clearTimeout(timer)
  }, [removed])

  const defaultSprint = activeSprint(board)
  const [selectedSprint, setSelectedSprint] = useState(defaultSprint?.id || '')
  const [newSprintOpen, setNewSprintOpen] = useState(false)
  const [sprintName, setSprintName] = useState('')
  const [sprintGoal, setSprintGoal] = useState('')
  const [title, setTitle] = useState('')
  const [priority, setPriority] = useState('medium')
  const [agent, setAgent] = useState('')
  const [targetCol, setTargetCol] = useState('todo')

  const [dragId, setDragId] = useState('')
  const [dropCol, setDropCol] = useState('')
  const [editingId, setEditingId] = useState('')
  const [editTitle, setEditTitle] = useState('')
  const [editPriority, setEditPriority] = useState('medium')
  const [editAgent, setEditAgent] = useState('')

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

  function setGoalColumn(id, colId) {
    const target = board.goals.find(g => g.id === id)
    if (!target || target.column === colId) return
    const goals = board.goals.map(g =>
      g.id === id ? { ...g, column: colId, updated: Date.now() } : g
    )
    persist({ ...board, goals })
  }

  function moveGoal(id, delta) {
    const goals = board.goals.map(g => {
      if (g.id !== id) return g
      const next = Math.min(COLUMNS.length - 1, Math.max(0, colIndex(g.column) + delta))
      return { ...g, column: COLUMNS[next].id, updated: Date.now() }
    })
    persist({ ...board, goals })
  }

  function beginEdit(g) {
    setEditingId(g.id)
    setEditTitle(g.title)
    setEditPriority(g.priority)
    setEditAgent(g.agent || '')
  }

  function cancelEdit() {
    setEditingId('')
    setEditTitle('')
  }

  function saveEdit(e, id) {
    e.preventDefault()
    const clean = editTitle.trim()
    if (!clean) return
    const goals = board.goals.map(g =>
      g.id === id ? { ...g, title: clean, priority: editPriority, agent: editAgent, updated: Date.now() } : g
    )
    persist({ ...board, goals })
    setEditingId('')
  }

  function deleteGoal(id) {
    if (editingId === id) setEditingId('')
    setRemoved({ goal: board.goals.find(g => g.id === id), at: board.goals.findIndex(g => g.id === id) })
    persist({ ...board, goals: board.goals.filter(g => g.id !== id) })
  }

  function undoDelete() {
    if (!removed?.goal || board.goals.some(g => g.id === removed.goal.id)) return setRemoved(null)
    const goals = board.goals.slice()
    goals.splice(removed.at, 0, removed.goal)
    persist({ ...board, goals })
    setRemoved(null)
  }

  function runGoal(g) {
    if (!desk?.start || p.kind === 'research') return
    // "Any agent" means the agent this project's task box uses, with its saved model and effort.
    // Goals run on the agent's default model; a model picked for one big task is not reused here.
    const choice = { provider: g.agent || choiceFor(rooms, p).provider, model: '', effort: '' }
    const problem = offline(rooms, p, choice.provider)
    setRunError(problem)
    if (problem) return
    // main.jsx links the started run back to this goal through slot.goal.
    desk.start(p, choice, { id: p.id, name: 'goal_' + g.id, value: g.title, goal: g.id }, 'board')
    const goals = board.goals.map(item =>
      item.id === g.id ? { ...item, column: 'in_progress', agent: choice.provider, updated: Date.now() } : item
    )
    persist({ ...board, goals })
  }

  return (
    <section class="board-page">
      <div class="board-head">
        <div class="board-title-row">
          <div>
            <h1>Goal Board</h1>
            <p class="board-sub">Track sprints, priorities, and linked agent runs for {p.name}. Drag cards between columns or click edit.</p>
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
        {runError && <p class="amber" role="alert">{runError}</p>}
        {removed && <p class="line" role="status">Goal deleted<button class="quiet" onClick={undoDelete}>Undo</button></p>}
      </div>

      <div class="kanban-grid">
        {COLUMNS.map((col, idx) => {
          const items = visibleGoals.filter(g => g.column === col.id)
          const isOver = dropCol === col.id && dragId !== ''
          return (
            <div
              class={'kanban-col col-' + col.id + (isOver ? ' drop-over' : '')}
              key={col.id}
              data-column={col.id}
              onDragOver={e => {
                if (!dragId) return
                e.preventDefault()
                if (e.dataTransfer) e.dataTransfer.dropEffect = 'move'
                if (dropCol !== col.id) setDropCol(col.id)
              }}
              onDragLeave={e => {
                if (!e.currentTarget.contains(e.relatedTarget)) {
                  if (dropCol === col.id) setDropCol('')
                }
              }}
              onDrop={e => {
                e.preventDefault()
                const droppedId = e.dataTransfer?.getData('text/plain') || dragId
                if (droppedId) setGoalColumn(droppedId, col.id)
                setDragId('')
                setDropCol('')
              }}
            >
              <div class="kanban-col-head">
                <strong>{col.label}</strong>
                <span class="kanban-count mono">{items.length}</span>
              </div>
              <div class="kanban-cards">
                {!items.length && <div class="kanban-empty">Drop goals here</div>}
                {items.map(g => {
                  const linked = g.runId && desk?.byId?.[g.runId]
                  const isEditing = editingId === g.id
                  const isDragging = dragId === g.id
                  return (
                    <article
                      class={'kanban-card' + (isDragging ? ' dragging' : '') + (isEditing ? ' editing' : '')}
                      key={g.id}
                      draggable={!isEditing}
                      onDragStart={e => {
                        setDragId(g.id)
                        if (e.dataTransfer) {
                          e.dataTransfer.effectAllowed = 'move'
                          e.dataTransfer.setData('text/plain', g.id)
                        }
                      }}
                      onDragEnd={() => {
                        setDragId('')
                        setDropCol('')
                      }}
                    >
                      {isEditing ? (
                        <form class="kanban-edit-form" onSubmit={e => saveEdit(e, g.id)}>
                          <input
                            aria-label="Edit goal title"
                            value={editTitle}
                            onInput={e => setEditTitle(e.currentTarget.value)}
                            autoFocus
                          />
                          <div class="kanban-edit-row">
                            <select
                              aria-label="Edit priority"
                              value={editPriority}
                              onChange={e => setEditPriority(e.currentTarget.value)}
                            >
                              {PRIORITIES.map(pr => (
                                <option key={pr} value={pr}>{pr[0].toUpperCase() + pr.slice(1)}</option>
                              ))}
                            </select>
                            <select
                              aria-label="Edit agent"
                              value={editAgent}
                              onChange={e => setEditAgent(e.currentTarget.value)}
                            >
                              {AGENT_OPTIONS.map(a => (
                                <option key={a || 'none'} value={a}>{a || 'Any agent'}</option>
                              ))}
                            </select>
                          </div>
                          <div class="kanban-edit-actions">
                            <button class="primary" type="submit"><Check /> Save</button>
                            <button class="quiet" type="button" onClick={cancelEdit}><X /> Cancel</button>
                          </div>
                        </form>
                      ) : (
                        <>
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
                          {desk?.errors?.[p.id + '/goal_' + g.id] && (
                            <small class="amber">{desk.errors[p.id + '/goal_' + g.id]}</small>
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
                              {p.kind !== 'research' && col.id !== 'done' && !['working', 'queued'].includes(desk?.byId?.[g.runId]?.state) && (
                                <button class="quiet cyan" onClick={() => runGoal(g)} title="Run with agent">
                                  <Play /> {g.runId ? 'Run again' : 'Run'}
                                </button>
                              )}
                              <IconButton label="Edit goal" action={() => beginEdit(g)}>
                                <Pencil />
                              </IconButton>
                              <IconButton label="Delete goal" action={() => deleteGoal(g.id)}>
                                <Trash2 />
                              </IconButton>
                            </div>
                          </div>
                        </>
                      )}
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
