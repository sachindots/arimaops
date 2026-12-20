// Pure helpers for per-project Goal Board, Sprints, and Daily Briefing.

export const COLUMNS = [
  { id: 'backlog', label: 'Backlog' },
  { id: 'todo', label: 'To Do' },
  { id: 'in_progress', label: 'In Progress' },
  { id: 'review', label: 'Review' },
  { id: 'done', label: 'Done' },
]

export const COLUMN_IDS = new Set(COLUMNS.map(c => c.id))
export const PRIORITIES = ['high', 'medium', 'low']

export function ensureBoard(raw) {
  const sprints = Array.isArray(raw?.sprints)
    ? raw.sprints.filter(s => s && typeof s.id === 'string' && s.name).map(s => ({
        id: s.id,
        name: String(s.name),
        goal: String(s.goal || ''),
        status: s.status === 'closed' ? 'closed' : 'active',
        created: Number(s.created) || 0,
        closedAt: Number(s.closedAt) || 0,
      }))
    : []
  const goals = Array.isArray(raw?.goals)
    ? raw.goals.filter(g => g && typeof g.id === 'string' && g.title).map(g => ({
        id: g.id,
        title: String(g.title),
        column: COLUMN_IDS.has(g.column) ? g.column : 'todo',
        priority: PRIORITIES.includes(g.priority) ? g.priority : 'medium',
        sprintId: typeof g.sprintId === 'string' ? g.sprintId : '',
        agent: typeof g.agent === 'string' ? g.agent : '',
        runId: typeof g.runId === 'string' ? g.runId : '',
        created: Number(g.created) || 0,
        updated: Number(g.updated) || 0,
      }))
    : []
  return { sprints, goals }
}

export function activeSprint(board) {
  const b = ensureBoard(board)
  return b.sprints.find(s => s.status === 'active') || b.sprints[b.sprints.length - 1] || null
}

export function sprintStats(board, sprintId = '') {
  const b = ensureBoard(board)
  const scoped = sprintId ? b.goals.filter(g => g.sprintId === sprintId) : b.goals
  const counts = { backlog: 0, todo: 0, in_progress: 0, review: 0, done: 0 }
  for (const g of scoped) counts[g.column] = (counts[g.column] || 0) + 1
  const total = scoped.length
  const done = counts.done
  const pct = total ? Math.round((done / total) * 100) : 0
  return { total, done, inProgress: counts.in_progress, review: counts.review, todo: counts.todo, backlog: counts.backlog, pct }
}

export function syncGoalWithRun(goal, run) {
  if (!goal || !run) return goal
  if (goal.column === 'done' && ['answered', 'applied'].includes(run.state)) return goal
  const map = {
    queued: 'todo',
    working: 'in_progress',
    review: 'review',
    answered: 'done',
    applied: 'done',
    failed: 'todo',
    interrupted: 'todo',
  }
  const nextCol = map[run.state]
  if (!nextCol || nextCol === goal.column) return goal
  return { ...goal, column: nextCol, updated: Number(run.updated) || Date.now() }
}

// Record which run a goal started, so syncGoalWithRun can follow it.
export function linkGoalRun(raw, goalId, runId) {
  const b = ensureBoard(raw)
  if (!b.goals.some(g => g.id === goalId)) return null
  return { ...b, goals: b.goals.map(g => (g.id === goalId ? { ...g, runId, updated: Date.now() } : g)) }
}

// "Add to board" on the plan sheet: one To Do goal per card, linked to the run that card started.
export function planGoals(raw, cards, runIds, makeId, now = Date.now()) {
  let b = ensureBoard(raw)
  const sprintId = activeSprint(b)?.id || ''
  const goals = cards.map(c => ({ id: 'gl-' + makeId(), title: c.title, column: 'todo', priority: 'medium', sprintId, agent: c.agent, runId: '', created: now, updated: now }))
  b = { ...b, goals: [...goals, ...b.goals] }
  goals.forEach((g, i) => { if (runIds[i]) b = linkGoalRun(b, g.id, runIds[i]) })
  return b
}

function localMidnight(ms) {
  const d = new Date(ms)
  d.setHours(0, 0, 0, 0)
  return d.getTime()
}

export function dailyDigest(projects = [], books = {}, runs = [], nowMs = Date.now()) {
  const todayStart = localMidnight(nowMs)
  const yesterdayStart = todayStart - 86400000
  const byId = new Map((projects || []).map(p => [p.id, p]))
  const yesterdayDone = []
  const todayPending = []

  const prioRank = { high: 0, medium: 1, low: 2 }
  // A goal started from the board is listed once, as its run.
  const listed = new Set()

  for (const r of runs || []) {
    const p = byId.get(r.project)
    const projectName = p?.name || r._name || r.project || 'Project'
    const updated = Number(r.updated) || 0
    const isDone = r.state === 'answered' || r.state === 'applied'
    const isOpen = ['queued', 'working', 'review', 'failed', 'interrupted'].includes(r.state)
    const title = String(r.goal || `${r.provider || 'Agent'} task`).trim()
    listed.add(r.id).add(r.project + '\n' + title)
    if (updated >= yesterdayStart && updated < todayStart && (isDone || r.state === 'review')) {
      yesterdayDone.push({
        kind: 'run',
        id: r.id,
        project: r.project,
        projectName,
        title,
        provider: r.provider || '',
        state: r.state,
        ok: r.check?.ok,
        updated,
      })
    } else if (isOpen || (updated >= todayStart && !isDone && r.state !== 'stopped')) {
      todayPending.push({
        kind: 'run',
        id: r.id,
        project: r.project,
        projectName,
        title,
        provider: r.provider || '',
        state: r.state,
        priority: r.state === 'failed' || r.state === 'interrupted' ? 'high' : 'medium',
        updated,
      })
    }
  }

  for (const p of projects || []) {
    const board = ensureBoard(books?.[p.id]?.board)
    const sprint = activeSprint(board)
    for (const g of board.goals) {
      if (listed.has(g.runId) || listed.has(p.id + '\n' + g.title.trim())) continue
      const inSprint = !sprint || sprint.status !== 'active' || g.sprintId === sprint.id
      if (g.column === 'done') {
        if (g.updated >= yesterdayStart && g.updated < todayStart) {
          yesterdayDone.push({
            kind: 'goal',
            id: g.id,
            project: p.id,
            projectName: p.name,
            title: g.title,
            provider: g.agent || '',
            state: 'done',
            updated: g.updated,
          })
        }
      } else if (inSprint && g.column !== 'backlog') {
        todayPending.push({
          kind: 'goal',
          id: g.id,
          project: p.id,
          projectName: p.name,
          title: g.title,
          provider: g.agent || '',
          state: g.column,
          priority: g.priority || 'medium',
          updated: g.updated,
        })
      }
    }
  }

  yesterdayDone.sort((a, b) => (b.updated || 0) - (a.updated || 0))
  todayPending.sort((a, b) => {
    const pa = prioRank[a.priority] ?? 1
    const pb = prioRank[b.priority] ?? 1
    if (pa !== pb) return pa - pb
    return (b.updated || 0) - (a.updated || 0)
  })

  return {
    yesterdayDone: yesterdayDone.slice(0, 12),
    todayPending: todayPending.slice(0, 16),
    nextPending: todayPending[0] || null,
  }
}
