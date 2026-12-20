import test from 'node:test'
import assert from 'node:assert/strict'
import {activity,selection} from '../ui/accounts.mjs'
import {upgrade,sent,reply,active,outgoing} from '../ui/sessions.mjs'

test('project choice and overrides never bleed into other projects or profiles',()=>{
  const data={defaults:{a:{Codex:'work'}}}
  assert.deepEqual(selection(data,'b',['Codex']),{Codex:'system'})
  assert.deepEqual(selection(data,'a',['Claude','Codex'],{Codex:'personal'}),{Claude:'system',Codex:'personal'})
  assert.deepEqual(selection(data,'a',['Codex']),{Codex:'work'})
})
test('follow-ups only include the chosen profile',()=>{
  const b=upgrade({draft:'internal'})
  const request={body:'internal',batch:'z',to:['Codex'],accounts:{Codex:'work'},labels:{Codex:'Work'},session:'main'}
  const done=reply(sent(b,request),{...request,provider:'Codex',text:'internal reply',status:'done'})
  const s={...active(done),to:request.to,draft:'continue'}
  assert.equal(s.messages[1].accountLabel,'Work')
  assert.equal(outgoing(s),'continue')
  assert.equal(outgoing({...s,accounts:{Codex:'personal'}}),'continue')
  assert.match(outgoing({...s,accounts:{Codex:'work'}}),/internal reply/)
})
test('monitor separates time, provider, account and project without guessing quota',()=>{
  const now=2000000000
  const books={a:{attempts:[
    {at:now,by:'Claude',ms:1000,status:'done'},
    {at:now-200,by:'Claude',ms:5000,status:'failed',limited:true},
    {at:now-300,by:'Claude',account:'work',ms:0,status:'cancelled'}]},
    b:{attempts:[{at:now-90000000,by:'Codex',ms:100,status:'done'}]}}
  assert.equal(activity(books,'',7,now).total.count,4)
  const scoped=activity(books,'',1,now)
  assert.equal(scoped.total.count,3)
  assert.equal(scoped.total.failed,1)
  assert.equal(scoped.total.limited,1)
  assert.equal(scoped.groups.get('Claude/system').mean,3)
  assert.equal(scoped.groups.get('Claude/work').cancelled,1)
  assert.equal(activity(books,'b',1,now).total.mean,null)
})
test('usage counts task runs and totals only measured tokens',()=>{
  const now=2000000000,hour=36e5
  const books={a:{attempts:[{at:now-hour,by:'Claude',ms:100,status:'done',usage:{input:10,output:5,cost:0.1}}]}}
  const turn=(ago,outcome,usage)=>({at:now-ago,finished:now-ago+2000,outcome,...(usage?{usage}:{})})
  const runs=[
    {project:'a',provider:'Codex',account:'system',error:'',turns:[turn(2*hour,'review',{input:100,cached:60,output:7}),turn(hour/2,'answered')]},
    {project:'a',provider:'Claude',account:'system',error:'Usage limit reported. Check this subscription before retrying.',turns:[turn(6*hour,'failed',{input:1,output:1}),turn(hour/3,'failed')]},
    {project:'b',provider:'Codex',account:'system',turns:[{at:now-hour,finished:null,outcome:''},turn(hour,'stopped')]}]
  const all=activity(books,'',1,now,runs)
  assert.equal(all.total.count,6)
  assert.equal(all.total.cancelled,1)
  assert.equal(all.total.limited,1)
  assert.equal(all.total.measured,3)
  assert.equal(all.total.tokens,15+107+2)
  assert.equal(all.total.hour5,15+107)
  assert.equal(all.groups.get('Codex/system').count,3)
  assert.equal(all.groups.get('Codex/system').tokens,107)
  assert.equal(all.groups.get('Claude/system').hour5,15)
  assert.equal(activity(books,'a',1,now,runs).total.count,5)
  assert.equal(activity(books,'b',1,now,runs).total.measured,0)
  assert.equal(activity(books,'',1,now).total.count,1)
})

import {used} from '../ui/accounts.mjs'
test('the usage bar reads the busiest window that has not reset',()=>{
  const now=1e12
  assert.equal(used(undefined,now),null)
  assert.equal(used([],now),null)
  assert.equal(used([{used:21,reset:now+1},{used:62}],now),62)
  assert.equal(used([{used:95,reset:now-1},{used:40,reset:now+5}],now),40)
  assert.equal(used([{used:'?'}],now),null)
})
