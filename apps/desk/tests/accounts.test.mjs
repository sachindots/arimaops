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
