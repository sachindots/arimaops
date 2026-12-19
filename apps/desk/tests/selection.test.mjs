import assert from 'node:assert/strict'
import {test} from 'node:test'
import {readFileSync} from 'node:fs'
import {suggested,outcomes} from '../ui/selection.mjs'
const catalog=JSON.parse(readFileSync(new URL('../routes.json',import.meta.url)))
const hosts=['Claude','Codex']
test('suggestions respect availability, workload and limited evidence',()=>{
  assert.equal(suggested(catalog,'draft',{},hosts),'haiku')
  assert.equal(suggested(catalog,'fix',{},hosts),'codex')
  assert.equal(suggested(catalog,'draft',{},['Codex']),'codex')
  assert.equal(suggested(catalog,'review',{},['Antigravity']),null)
})
test('only explicit, attributed outcomes from comparable work count',()=>{
  const m={route:{task:'fix',key:'sonnet'},status:'done',quality:'accepted'}
  const messages=[m,m,m,m,{...m,status:'failed'},{...m,quality:null}]
  const books={demo:{sessions:[{messages}]}}
  assert.equal(suggested(catalog,'fix',books,hosts),'codex')
  messages.push({...m,quality:'rework'})
  assert.deepEqual(outcomes(books,'fix','sonnet'),{wins:4,n:5})
  assert.equal(suggested(catalog,'fix',books,hosts),'sonnet')
  assert.equal(suggested(catalog,'draft',books,hosts),'haiku')
  assert.equal(suggested(catalog,'fix',books,['Codex']),'codex')
})
test('repeated rework never wins by being the only measured model',()=>{
 const messages=Array(5).fill({route:{task:'draft',key:'haiku'},status:'done',quality:'rework'})
 const books={p:{sessions:[{messages}]}}
 assert.equal(suggested(catalog,'draft',books,hosts),'codex')
})
test('Copilot routes cover all workflows without changing existing first choices',()=>{
  for(const task of Object.keys(catalog.tasks)){
    assert.equal(suggested(catalog,task,{},['Copilot']),'copilot')
    assert.equal(suggested(catalog,task,{},[...hosts,'Copilot']),suggested(catalog,task,{},hosts))
  }
})
