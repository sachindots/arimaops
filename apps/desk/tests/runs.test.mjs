import test from 'node:test'
import assert from 'node:assert/strict'
import {seedRuns,reduceRuns,canApply,needsReview,looksStuck,ordered,matchingReview,runLabel} from '../ui/runs.mjs'

const projects=[{id:'p',name:'Atlas',agentsAllowed:true}]
const run=(rev,state='working',more={})=>({id:'r',project:'p',rev,state,tree:'t'+rev,files:[],steps:[],turns:[{}],created:1,updated:1,...more})
const seeded=r=>seedRuns({projects,runs:r?[r]:[]})

test('late, duplicate and foreign events never change the page',()=>{
  const s=seeded(run(5,'stopped'))
  assert.equal(reduceRuns(s,{type:'run',run:run(4)}),s)
  assert.equal(reduceRuns(s,{type:'run',run:run(5)}),s)
  assert.equal(reduceRuns(s,{type:'run',run:{...run(9),id:'x',project:'other'}}),s)
  assert.equal(reduceRuns(s,{type:'run',run:run(6,'working')}).byId.r.state,'working')
})
test('a discarded task cannot come back',()=>{
  const s=reduceRuns(seeded(run(5,'review')),{type:'run-gone',run:'r'})
  assert.equal(reduceRuns(s,{type:'run',run:run(99)}),s)
})
test('a diff belongs to one exact result',()=>{
  let s=seeded(run(5,'review'))
  assert.equal(reduceRuns(s,{type:'run-diff',run:'r',tree:'old',diff:''}),s)
  s=reduceRuns(s,{type:'run-diff',run:'r',tree:'t5',diff:'x'})
  assert.equal(s.diffs.r.diff,'x')
  assert.equal(reduceRuns(s,{type:'run',run:run(6,'review')}).diffs.r,undefined)
})
test('an approval is void once the task or project moves on',()=>{
  const r=run(5,'review',{files:[{path:'a'}]}),p={id:'p',version:'1'},review={id:'r',rev:5,tree:'t5',version:'1'}
  assert(matchingReview(r,p,review)&&canApply(r))
  assert(!matchingReview({...r,rev:6},p,review))
  assert(!matchingReview(r,{...p,version:'2'},review))
  assert(!canApply({...r,files:[]}))
})
test('four identical steps in the current turn look stuck',()=>{
  const step={turn:0,kind:'command',text:'Ran npm test'}
  assert(looksStuck(run(1,'working',{steps:[step,step,step,step]})))
  assert(!looksStuck(run(1,'working',{steps:[step,step,step]})))
  assert(!looksStuck(run(1,'review',{steps:[step,step,step,step]})))
})
test('work that needs a person comes first and says so',()=>{
  const rows=[{...run(1,'applied'),id:'a'},{...run(1,'working'),id:'b'},{...run(1,'review'),id:'c'}]
  assert.deepEqual(ordered(rows).map(r=>r.id),['c','b','a'])
  assert(needsReview(run(1,'stopped',{files:[{}]}))&&!needsReview(run(1,'stopped')))
  assert.equal(runLabel(run(1,'review',{check:{ok:false}})),'Check failed')
  assert.equal(runLabel(run(1,'stopped')),'Stopped. Nothing was applied.')
})
