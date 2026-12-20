import test from 'node:test'
import assert from 'node:assert/strict'
import {classifyInput,statusAnswer,suggestPlan} from '../ui/dot.mjs'

const projects=[{id:'a',name:'Atlas',files:[{code:'.M',path:'src/a.js'}],total:1,branch:'main',version:'1'},
  {id:'b',name:'shop-cart',files:[],total:0,branch:'main',version:'1'}]
const run=(id,state,more={})=>({id,project:'a',goal:'Goal '+id,provider:'Claude',state,files:[],steps:[],turns:[{}],created:1,updated:1,...more})
const kind=(text,focus)=>classifyInput(text,{projects,focus}).kind

test('only whole, exact phrases are local commands',()=>{
  for(const [text,expected] of [['stop','stop'],['Stop.','stop'],['apply','apply'],['undo','undo'],['open Atlas','open'],['new project Ledger','create'],
    ['remember to call Ravi, then invoice him','remember'],['status','status'],['What needs attention?','status'],['What changed in Atlas?','status'],['நிலை','status']])
    assert.equal(kind(text),expected,text)
})
test('instructions that contain command words start work',()=>{
  for(const text of ['stop the server and fix login','apply the CSS fix','Fix the status page','Review the failed tests','undo the rename in src/a.js, then run the tests'])
    assert.equal(kind(text),'start',text)
  assert.equal(kind('Use Decimal instead',run('x','working')),'reply')
})
test('a question never starts work by itself',()=>{
  for(const text of ['Why is checkout slow?','Can you fix the login bug?','What changed? Fix it.'])assert.equal(kind(text),'choose',text)
})
test('a project named in the request is the destination',()=>{
  assert.deepEqual(classifyInput('Add a dark mode to shop-cart',{projects}).named.map(p=>p.id),['b'])
})
test('change answers list project files once and only unapplied task files',()=>{
  const files=[{path:'src/a.js'}]
  const {items}=statusAnswer('What changed in Atlas?',projects,projects[0],false,[run('done','applied',{files}),run('new','review',{files})])
  assert.deepEqual(items.map(o=>[o.project||o.run,o.detail]),[['a','src/a.js'],['new','Not applied yet · src/a.js']])
  assert.equal(statusAnswer('Which agents are running?',projects,projects[0],false,[]).body,'No agents are working.')
})
test('Plan first is suggested for multi-part builds that name no file',()=>{
  for(const text of ['Create a resume website with about, experience and contact sections','Build a todo app:\n- list\n- add items','make a landing page and a pricing feature'])
    assert.equal(suggestPlan(text),true,text)
  for(const text of ['Create a resume website','fix the flaky login test','Build a site with index.html and styles.css','build the app in src/app and add tests',
    'What should we build for the site, and when?','Create a dashboard; use ./lib/chart.js',''])
    assert.equal(suggestPlan(text),false,text)
})
