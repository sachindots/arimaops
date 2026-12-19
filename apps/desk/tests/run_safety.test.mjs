import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import mount from './interface.cjs'
import {classifyInput} from '../ui/dot.mjs'

const projects=['Delta','Atlas'].map((name,i)=>({id:'p'+i,name,files:[],total:0,version:'1',agentsAllowed:true}))
const run=(id,state='working',more={})=>({id,goal:'Task '+id,project:'p0',state,rev:1,created:1,updated:1,steps:[],files:[],tree:'tree',provider:'Codex',turns:[{text:'Request',at:1,reply:''}],...more})
const pause=()=>new Promise(resolve=>setTimeout(resolve,60))
async function desk(runs=[],books={}){
  const seed={at:Date.now(),projects,providers:['Codex','Claude','Antigravity','Copilot'],notebooks:books,runs}
  const html=readFileSync('public/index.html','utf8').replace('data-mode="demo"','data-mode="desktop"')
    .replace('<!--ARIMA_SEED-->','<script type="application/json" id="initial">'+JSON.stringify(seed).replaceAll('<','\\u003c')+'</script>')
  const ui=mount(html)
  await pause()
  return {...ui,ask:text=>ui.fire('textarea','Ask Dot','input',text),event:async e=>{ui.window.arimaEvent(e);await pause()}}
}

test('Dot starts Copilot with the selected account’s model and effort',async()=>{
  const ui=await desk()
  const catalog=[{id:'sample-2',label:'Sample',efforts:['low','high']}]
  await ui.event({type:'accounts',data:{defaults:{p0:{Copilot:'work'}},profiles:[
    {provider:'Copilot',id:'work',label:'Work',state:'signedIn',catalog},
    {provider:'Codex',id:'system',label:'System',state:'signedIn'}
  ]}})
  await ui.exact('Open Dot')
  await ui.fire('select','Agent','change','Copilot')
  assert.match(ui.find('select','Model').textContent,/Sample/)
  await ui.fire('select','Model','change','sample-2')
  assert.match(ui.find('select','Effort').textContent,/high/)
  await ui.fire('select','Effort','change','high')
  await ui.ask('Write a greeting')
  await ui.exact('Start as a task')
  const start=ui.packets.find(p=>p.type==='run-start')
  assert.equal(start.provider,'Copilot')
  assert.equal(start.model,'sample-2')
  assert.equal(start.effort,'high')
})

test('confirming a question keeps the project shown in the choice',async()=>{
  const ui=await desk()
  await ui.exact('Open Dot')
  await ui.ask('Can you fix checkout in Atlas?')
  await ui.exact('Choose action')
  await ui.exact('Start as a task · Atlas')
  await ui.exact('Start as a task')
  assert.equal(ui.packets.find(p=>p.type==='run-start')?.id,'p1')
})

test('a task is not reduced to a bare status word by removing the project',()=>{
  for(const text of ['Update Atlas','Change Atlas','Check Atlas'])
    assert.notEqual(classifyInput(text,{projects}).kind,'status',text)
})

test('the full project name wins over a shorter prefix in a status question',()=>{
  const result=classifyInput('What changed in Atlas API?',{projects:[...projects,{id:'api',name:'Atlas API'}]})
  assert.equal(result.kind,'status')
  assert.deepEqual(result.named.map(p=>p.id),['api'])
})

test('stale stop choices cannot stop a subsequent turn',async()=>{
  const r=run('a'),ui=await desk([r,run('b')])
  await ui.exact('Open Dot')
  await ui.ask('stop')
  const button=[...ui.root.all()].find(el=>el.attrs.class==='primary push'&&el.textContent==='Stop')
  button.events.click.call(button,{type:'click',target:button})
  await pause()
  await ui.event({type:'run',run:{...r,rev:3,turns:[...r.turns,...r.turns]}})
  await ui.exact('Task a · Delta')
  assert(!ui.packets.some(p=>p.type==='run-stop'))
})

test('a late diff cannot lock Stop for a new turn',async()=>{
  const r=run('a','review',{files:[{path:'a'}]}),ui=await desk([r])
  await ui.exact('Review')
  assert(ui.packets.some(p=>p.type==='run-diff'))
  await ui.event({type:'run',run:{...r,state:'working',rev:2}})
  await ui.event({type:'run-diff',run:'a',tree:r.tree,diff:'stale'})
  await ui.exact('Stop')
  assert(ui.packets.some(p=>p.type==='run-stop'))
})

test('retry acknowledgement preserves unsent replies',async()=>{
  const r=run('a','failed',{error:'login required'}),ui=await desk([r],{p0:{reply_a:'unsent work'}})
  await ui.exact('Try with Claude')
  const request=ui.packets.find(p=>p.type==='run-start').request
  await ui.event({type:'run',request,run:run('b')})
  assert(!ui.packets.some(p=>p.type==='run-discard'))
})

test('apply packet binds acceptance to the revision being displayed',async()=>{
  const r=run('a','review',{files:[{path:'a'}]}),ui=await desk([r])
  await ui.exact('Review')
  await ui.event({type:'run-diff',run:'a',tree:r.tree,diff:'diff --git a/a b/a\n@@\n+text'})
  await ui.exact('Apply to project')
  assert.equal(ui.packets.find(p=>p.type==='run-apply')?.rev,r.rev)
})

test('a line separator in a markdown label stays inert',async()=>{
  const reply='[one\u2028two](https://example.org) <b>text</b>'
  const ui=await desk([run('a','answered',{turns:[{text:'hello',at:1,reply}]})])
  await ui.exact('Open')
  assert(ui.root.textContent.includes('one\u2028two'))
  assert(ui.root.outerHTML.includes('&lt;b>text&lt;/b>'))
})

test('stop follows live events in this turn and carries the turn number',async()=>{
  const r=run('a'),ui=await desk([r])
  await ui.event({type:'run',run:{...r,rev:6}})
  await ui.exact('Stop')
  assert.equal(ui.packets.find(p=>p.type==='run-stop')?.turn,1)
})

test('a discard confirmation does not transfer to a new answer',async()=>{
  const r=run('a','answered'),ui=await desk([r])
  await ui.exact('Open')
  await ui.exact('Discard')
  await ui.event({type:'run',run:{...r,rev:2,turns:[...r.turns,...r.turns]}})
  if(ui.find('button','Discard task'))await ui.exact('Discard task')
  assert(!ui.packets.some(p=>p.type==='run-discard'))
})

test('an answer cannot navigate to a disconnected project',async()=>{
  const ui=await desk()
  await ui.exact('Open Dot')
  await ui.ask('Atlas')
  await ui.exact('Ask')
  const entry=[...ui.root.all()].find(el=>el.attrs.class==='answer-row')
  assert(entry)
  await ui.event({type:'membership',opened:false,id:'p1',at:Date.now(),projects:projects.slice(0,1),runs:[]})
  if([...ui.root.all()].includes(entry))entry.events.click.call(entry,{type:'click',target:entry})
  assert(!ui.packets.some(p=>p.id==='p1'&&p.type==='hide-terminal'))
})

test('changing the result while the first diff is in flight requests the new diff',async()=>{
  const r=run('a','review',{files:[{path:'a'}]}),ui=await desk([r])
  await ui.exact('Review')
  await ui.event({type:'run',run:{...r,rev:2,tree:'new'}})
  await ui.event({type:'run-diff',run:'a',tree:r.tree,diff:'stale'})
  assert.equal(ui.packets.filter(p=>p.type==='run-diff').length,2)
  await ui.event({type:'run-diff',run:'a',tree:'new',diff:'diff --git a/a b/a\n@@\n+current'})
  assert(ui.root.textContent.includes('+current'))
})

test('a suggested check starts even while its diff is loading',async()=>{
  const r=run('a','review',{files:[{path:'a'}],suggestedCheck:'pytest'}),ui=await desk([r])
  await ui.exact('Review')
  assert(ui.packets.some(p=>p.type==='run-diff'))
  await ui.exact('Run pytest')
  assert.equal(ui.packets.filter(p=>p.type==='run-check').length,1)
})

test('switching agents restores each model and effort from the saved notebook',async()=>{
  const ui=await desk([],{p0:{taskChoice:{provider:'Claude',model:'',effort:''},
    taskChoices:{Codex:{provider:'Codex',model:'model-a',effort:'high'}}}})
  await ui.exact('Open Dot')
  await ui.fire('select','Agent','change','Codex')
  await ui.ask('Write a greeting')
  await ui.exact('Start as a task')
  const start=ui.packets.find(p=>p.type==='run-start')
  assert.equal(start.model,'model-a')
  assert.equal(start.effort,'high')
})
