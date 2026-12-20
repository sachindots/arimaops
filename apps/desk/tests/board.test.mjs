import test from 'node:test'
import assert from 'node:assert/strict'
import { ensureBoard, sprintStats, dailyDigest, syncGoalWithRun, linkGoalRun, planGoals } from '../ui/board.mjs'

test('sprintStats computes column counts and completion percentage', () => {
  const board = ensureBoard({
    sprints: [{ id: 's1', name: 'Sprint 1', status: 'active' }],
    goals: [
      { id: 'g1', title: 'A', column: 'done', sprintId: 's1' },
      { id: 'g2', title: 'B', column: 'in_progress', sprintId: 's1' },
      { id: 'g3', title: 'C', column: 'todo', sprintId: 's1' },
      { id: 'g4', title: 'D', column: 'done', sprintId: 's1' },
      { id: 'g5', title: 'Other', column: 'todo', sprintId: 's2' },
    ],
  })
  const stats = sprintStats(board, 's1')
  assert.equal(stats.total, 4)
  assert.equal(stats.done, 2)
  assert.equal(stats.inProgress, 1)
  assert.equal(stats.todo, 1)
  assert.equal(stats.pct, 50)
})

test('dailyDigest splits yesterday completed and today pending by local day', () => {
  const now = new Date(2026, 11, 20, 10, 0, 0).getTime()
  const yesterday = new Date(2026, 11, 19, 15, 0, 0).getTime()
  const today = new Date(2026, 11, 20, 8, 30, 0).getTime()

  const projects = [{ id: 'p1', name: 'ArimaOps' }]
  const books = {
    p1: {
      board: {
        sprints: [{ id: 's1', name: 'Sprint 4', status: 'active' }],
        goals: [
          { id: 'g1', title: 'Ship board UI', column: 'done', priority: 'medium', sprintId: 's1', updated: yesterday },
          { id: 'g2', title: 'Record 1080p tour', column: 'todo', priority: 'high', sprintId: 's1', agent: 'Claude', updated: today },
          { id: 'g3', title: 'Backlog idea', column: 'backlog', priority: 'low', sprintId: 's1', updated: today },
        ],
      },
    },
  }
  const runs = [
    { id: 'r1', project: 'p1', provider: 'Claude', state: 'answered', goal: 'Fix markdown', updated: yesterday },
    { id: 'r2', project: 'p1', provider: 'Codex', state: 'failed', goal: 'Run playwright', updated: today },
  ]
  const digest = dailyDigest(projects, books, runs, now)
  assert.equal(digest.yesterdayDone.length, 2)
  assert.equal(digest.todayPending.length, 2)
  assert.equal(digest.todayPending.some(x => x.title === 'Backlog idea'), false)
  assert.equal(digest.nextPending.priority, 'high')
})

test('syncGoalWithRun maps run lifecycle to Kanban columns', () => {
  const base = { id: 'g1', title: 'X', column: 'todo', priority: 'high', updated: 100 }
  assert.equal(syncGoalWithRun(base, { state: 'working', updated: 200 }).column, 'in_progress')
  assert.equal(syncGoalWithRun(base, { state: 'review', updated: 200 }).column, 'review')
  assert.equal(syncGoalWithRun(base, { state: 'answered', updated: 200 }).column, 'done')
  assert.equal(syncGoalWithRun({ ...base, column: 'review' }, { state: 'failed', updated: 200 }).column, 'todo')
})

test('linkGoalRun records the started run so the goal can follow it', () => {
  const raw = { goals: [{ id: 'g1', title: 'X', column: 'in_progress' }, { id: 'g2', title: 'Y', column: 'todo' }] }
  const linked = linkGoalRun(raw, 'g1', 'run-7')
  assert.equal(linked.goals[0].runId, 'run-7')
  assert.equal(linked.goals[1].runId, '')
  assert.equal(syncGoalWithRun(linked.goals[0], { state: 'review', updated: 1 }).column, 'review')
  assert.equal(linkGoalRun(raw, 'missing', 'run-7'), null)
})

test('dailyDigest lists a goal started from the board once, as its run', () => {
  const now = new Date(2026, 11, 20, 10, 0, 0).getTime()
  const projects = [{ id: 'p1', name: 'Todo' }]
  const books = { p1: { board: { goals: [
    { id: 'g1', title: 'Add priority', column: 'in_progress', runId: 'r1', updated: now },
    { id: 'g2', title: 'Old unlinked', column: 'in_progress', updated: now },
    { id: 'g3', title: 'Not started', column: 'todo', updated: now },
  ] } } }
  const runs = [
    { id: 'r1', project: 'p1', provider: 'Codex', state: 'review', goal: 'Add priority', updated: now },
    { id: 'r2', project: 'p1', provider: 'Claude', state: 'working', goal: 'Old unlinked', updated: now },
  ]
  const titles = dailyDigest(projects, books, runs, now).todayPending.map(x => x.kind + ':' + x.title).sort()
  assert.deepEqual(titles, ['goal:Not started', 'run:Add priority', 'run:Old unlinked'])
})

test('a queued run keeps its goal in To Do', () => {
  const goal = { id: 'g', column: 'backlog', updated: 1 }
  assert.equal(syncGoalWithRun(goal, { state: 'queued', updated: 2 }).column, 'todo')
  assert.equal(syncGoalWithRun({ ...goal, column: 'todo' }, { state: 'queued' }).column, 'todo')
})

test('planGoals adds one To Do goal per card, linked to its run, in the active sprint', () => {
  let n = 0
  const raw = { sprints: [{ id: 's1', name: 'Now', status: 'active' }], goals: [{ id: 'old', title: 'Old', column: 'done' }] }
  const b = planGoals(raw, [{ title: 'Page', agent: 'Codex' }, { title: 'Style', agent: 'Claude' }], ['r1', 'r2'], () => ++n, 5)
  assert.deepEqual(b.goals.map(g => [g.title, g.column, g.runId, g.sprintId, g.agent]),
    [['Page', 'todo', 'r1', 's1', 'Codex'], ['Style', 'todo', 'r2', 's1', 'Claude'], ['Old', 'done', '', '', '']])
})
