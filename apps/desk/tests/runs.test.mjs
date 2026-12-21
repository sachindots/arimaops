import test from 'node:test'
import assert from 'node:assert/strict'
import {seedRuns,reduceRuns,canApply,needsReview,ordered,matchingReview,runLabel,runTitle,group,sections,actionLabel,pages,asks} from '../ui/runs.mjs'
import {endQuestion} from '../ui/replies.mjs'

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
test('work that needs a person comes first and says so',()=>{
  const rows=[{...run(1,'applied'),id:'a'},{...run(1,'working'),id:'b'},{...run(1,'review'),id:'c'}]
  assert.deepEqual(ordered(rows).map(r=>r.id),['c','b','a'])
  assert(needsReview(run(1,'stopped',{files:[{}]}))&&!needsReview(run(1,'stopped')))
  assert.equal(runLabel(run(1,'review',{check:{ok:false}})),'Check failed')
  assert.equal(runLabel(run(1,'stopped')),'Stopped. Nothing was applied.')
})

test('an applied result whose check failed still needs the user',()=>{
  const failed=run(2,'applied',{check:{ok:false},canUndo:true})
  assert.equal(runLabel(failed),'Applied · check failed')
  assert.equal(needsReview(failed),true)
  assert.equal(needsReview({...failed,canUndo:false}),false)
  assert.equal(needsReview(run(2,'applied',{check:{ok:true},canUndo:true})),false)
  assert.equal(runLabel(run(2,'applied',{check:{ok:true}})),'Applied')
})

test('run titles keep the first sentence of the prompt',()=>{
  assert.equal(runTitle({goal:'Fix the login bug. Then add tests.'}),'Fix the login bug')
  assert.equal(runTitle({goal:'Frontend lane only\nchange App.tsx'}),'Frontend lane only')
  assert.equal(runTitle({goal:'v2.4.1 release notes'}),'v2.4.1 release notes')
  assert.equal(runTitle({goal:'x'.repeat(80)}).length,60)
})

test('queued runs form a Waiting group between Working and Done',()=>{
  const rows=[{...run(1,'applied'),id:'a'},{...run(1,'queued',{created:5}),id:'q2'},{...run(1,'queued',{created:3}),id:'q1'},{...run(1,'working'),id:'w'},{...run(1,'review'),id:'n'}]
  assert.deepEqual(ordered(rows).map(r=>r.id),['n','w','q1','q2','a'])
  assert.equal(group(rows[1]),'Waiting')
  assert.deepEqual(sections,['Needs you','Working','Waiting','Done'])
  assert(!needsReview(rows[1])&&!canApply(rows[1]))
  assert.equal(actionLabel(rows[1]),'Cancel')
})
test('a waiting run says what it waits for',()=>{
  const byId={d1:{state:'applied'},d2:{state:'review'},d3:{state:'working'}}
  assert.equal(runLabel(run(1,'queued',{after:['d1','d2','d3']}),byId),'Waiting for 2 to be applied')
  assert.equal(runLabel(run(1,'queued',{after:['d1'],held:'x'}),byId),'Held · x')
  assert.equal(runLabel(run(1,'queued',{after:['d1','gone']}),byId),'Waiting for 1 to be applied')
  const held='Codex is at 84% of a usage window. The 20% reserve is kept. Read limits again in Settings › Usage after it resets.'
  assert.equal(runLabel(run(1,'queued',{after:[],held}),byId),'Held · Codex at 84%')
  assert.equal(runLabel(run(1,'queued',{after:[],held:''}),byId),'Queued · 4 tasks working')
  assert.equal(runLabel(run(1,'queued')),'Queued · 4 tasks working')
})
test('planner runs wait for the user until the plan runs, and plan runs say when they left their files',()=>{
  const planned={questions:[],cards:[{id:1},{id:2}]}
  const ready=run(1,'answered',{planner:true,planned})
  assert(needsReview(ready))
  assert.equal(runLabel(ready),'Plan ready · 2 tasks')
  assert.equal(runLabel({...ready,planned:{...planned,questions:['Which name?']}}),'Plan has questions')
  const started={...ready,workers:['a','b']}
  assert(!needsReview(started))
  assert.equal(runLabel(started),'Plan started · 2 tasks')
  assert.equal(runLabel(run(2,'review',{plan:'p',outOfScope:['notes.txt']})),'Out of scope · 1 file')
  assert.equal(runTitle(run(3,'queued',{title:'Styling and phone layout',goal:'Long brief. More.'})),'Styling and phone layout')
})
test('preview offers changed pages, index first, or index.html for style-only changes',()=>{
  const files=(...l)=>({files:l.map(([path,change='modified'])=>({path,change}))})
  assert.deepEqual(pages(files(['about.html','added'],['index.html'],['styles/main.css'])),['index.html','about.html'])
  assert.deepEqual(pages(files(['styles/main.css'])),['index.html'])
  assert.deepEqual(pages(files(['old.html','deleted'],['README.md'])),[])
  assert.deepEqual(pages(files(['a.html'],['b.html'],['c.html'],['d.html'])),['a.html','b.html','c.html'])
})
test('a reply ending in an A2UI choice is a question for the person, and nothing else is',()=>{
  const pick={id:'root',component:'ChoicePicker',label:'Which layout?',options:[{label:'One page',value:'one'},{label:'Two pages',value:'two'}],value:[]}
  const reply='Built the header.\n\n```a2ui\n'+JSON.stringify(pick)+'\n```\n'
  assert.deepEqual(endQuestion(reply),{text:'Built the header.',question:pick})
  assert.deepEqual(endQuestion(JSON.stringify(pick)),{text:'',question:pick})
  for(const text of ['Plain summary.','```a2ui\n{"component":"Button"}\n```','```a2ui\n'+JSON.stringify(pick)+'\n```\nMore text after.',
    '```a2ui\n'+JSON.stringify({...pick,options:[...pick.options,{label:'One page',value:'x'}]})+'\n```'])
    assert.equal(endQuestion(text).question,null,text)
  const run=(state,text)=>({id:'q',state,files:[],steps:[],turns:[{reply:text}],goal:'Build'})
  assert(asks(run('answered',reply))&&needsReview(run('answered',reply)))
  assert.equal(group(run('answered',reply)),'Needs you')
  assert.equal(runLabel(run('answered',reply)),'Has a question')
  assert(!asks(run('applied',reply))&&!asks(run('answered','Done.')))
  assert.equal(group(run('answered','Done.')),'Done')
})
