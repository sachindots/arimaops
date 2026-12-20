import test from 'node:test'
import assert from 'node:assert/strict'
import {active,append,context,createSession,indicators,replaceSession,reply,sent,session,switchSession,tierOf,taskTier,attached,tree,upgrade} from '../ui/sessions.mjs'

test('upgrade preserves the old project conversation, research and unsent draft',()=>{
  const old={draft:'private draft',messages:[{by:'Claude',text:'first'}],report:'notes'}
  const b=upgrade(old)
  assert.equal(active(b).draft,old.draft)
  assert.equal(active(b).messages[0].text,'first')
  assert.equal(b.report,'notes')
  assert.deepEqual(upgrade(JSON.parse(JSON.stringify(b))),b)
})
test('a sub-session only carries an explicitly chosen quote',()=>{
  let b=upgrade({draft:'private draft',messages:[{by:'You',text:'private chat'}]})
  b=createSession(b,session('Child','main','sub','selected quote'))
  assert.equal(active(b).draft,'selected quote')
  assert.equal(context(active(b)),'')
  assert.equal(active(b).messages.length,0)
  assert.equal(active(switchSession(b,'main')).draft,'private draft')
  assert.deepEqual(tree(b,'child').map(x=>x.depth),[0,1])
  assert.throws(()=>createSession(b,session('Missing','other','new')))
})
test('independent sessions accept reversed replies while user is in a third chat',()=>{
  let b=upgrade({draft:'prompt A'})
  const send=(session,batch,body)=>{ b=sent(b,{session,batch,body,to:['Claude','Codex']}) }
  send('main','batchA','prompt A')
  b=createSession(b,session('Branch','main','branch','prompt B'))
  send('branch','batchB','prompt B')
  b=createSession(b,session('Elsewhere',null,'third','untouched draft'))
  assert.equal(indicators(b).jobs.length,4)
  const cancel={session:'branch',batch:'batchB',provider:'Codex',status:'cancelled',text:'stopped'}
  b=reply(b,cancel)
  b=reply(b,{...cancel,status:'done',text:'late reply'})
  b=reply(b,{...cancel,session:'main',status:'done',text:'wrong session'})
  assert.equal(indicators(b).jobs.length,3)
  b=reply(b,{session:'branch',batch:'batchB',provider:'Claude',status:'done',text:'B'})
  b=reply(b,{session:'main',batch:'batchA',provider:'Claude',status:'done',text:'A'})
  b=reply(b,{session:'main',batch:'batchA',provider:'Codex',status:'failed',text:'offline'})
  assert.equal(indicators(b).unread,2)
  assert.equal(indicators(b).attention.length,1)
  assert.equal(indicators(b).jobs.length,0)
  assert.equal(active(b).draft,'untouched draft')
  assert.equal(active(b).messages.length,0)
  assert.deepEqual(active(switchSession(b,'branch')).messages.map(m=>m.text),['prompt B','B','stopped'])
  b=switchSession(b,'main')
  assert.deepEqual(active(b).messages.map(m=>m.text),['prompt A','A','offline'])
  assert.equal(indicators(b).unread,1)
  assert.equal(indicators(b).attention.length,0)
})
test('pending request and prompt survive the rolling history limit',()=>{
  let b=sent(upgrade({}),{session:'main',batch:'slow',body:'prompt',to:['Claude']})
  b=replaceSession(b,'main',s=>append(s,Array.from({length:110},(_,n)=>({by:'You',text:String(n)}))))
  assert.equal(indicators(b).jobs.length,1)
  assert.equal(active(b).messages[0].text,'prompt')
  assert.ok(!context(active(b)).includes('Waiting for a response'))
  b=reply(b,{session:'main',batch:'slow',provider:'Claude',status:'done',text:'late success'},true)
  assert.equal(active(b).messages[1].text,'late success')
  assert.equal(indicators(b).unread,0)
})
test('a branch off a blank project remains reachable from its project tree',()=>{
  const b=createSession(upgrade({}),session('Investigate','main','sub'))
  assert.deepEqual(tree(b).map(x=>x.s.id),['main','sub'])
})
test('new replies do not re-open a failure the user already read',()=>{
  let b=sent(upgrade({}),{session:'main',body:'hello',batch:'check',to:['Claude','Codex']})
  b=reply(b,{session:'main',batch:'check',provider:'Codex',status:'failed',text:'failed'})
  assert.equal(indicators(b).attention.length,1)
  b=switchSession(b,'main')
  b=reply(b,{session:'main',batch:'check',provider:'Claude',status:'done',text:'success'})
  assert.equal(indicators(b).unread,1)
  assert.equal(indicators(b).attention.length,0)
})
import {setsOfReplies} from '../ui/sessions.mjs'
test('local notes, unfinished results and errors stay out of shared context',()=>{
  const s=session()
  s.messages=[{by:'You',to:'Local note',text:'Secret'},{by:'Codex',status:'failed',text:'Secret'},
    {by:'Claude',status:'pending',text:'Secret'},{by:'You',text:'Hello'},{by:'Claude',status:'done',text:'Hi'}]
  assert.equal(context(s),'You: Hello\n\nClaude: Hi')
})
test('compare answers to the same prompt, even when two reviews interleave',()=>{
  const replies=setsOfReplies([
    {by:'You',batch:'one',text:'Question 1'}, {by:'Codex',batch:'one',text:'Answer 1'},
    {by:'You',batch:'two',text:'Question 2'}, {by:'Claude',batch:'two',text:'Different question'},
    {by:'Claude',batch:'one',text:'Answer 2'}, {by:'Codex',text:'Unrelated'}
  ])
  assert.equal(replies.length,1)
  assert.equal(replies[0].question,'Question 1')
  assert.deepEqual(replies[0].answers.map(m=>m.text),['Answer 1','Answer 2'])
})

import {delta,continuity,outgoing,tagged,titleFor} from '../ui/sessions.mjs'
test('only private completed pairs to the same provider can enter a follow-up',()=>{
 const s={to:['Codex'],draft:'next',messages:[
   {by:'You',to:'Local note',text:'private'},
   {by:'You',to:'Claude + Codex',batch:'pair',text:'shared'},
   {by:'Claude',batch:'pair',status:'done',text:'other'},
   {by:'You',to:'Codex',batch:'b',text:'question'},
   {by:'Codex',batch:'b',status:'done',text:'reply'}
 ]}
 assert.equal(continuity(s),'You\nquestion\n\nCodex\nreply')
 for(const changes of [{fresh:true},{to:['Claude']},{route:{task:'review'}},{to:['Claude','Codex']}])
   assert.equal(outgoing({...s,...changes}),'next')
 assert.ok(outgoing(s).endsWith('Current request\nnext'))
 assert.deepEqual(tagged('@claude test'),{to:['Claude'],draft:'test'})
 assert.deepEqual(tagged('quote @claude test'),{draft:'quote @claude test'})
 assert.equal(titleFor('Fix the importer\nnotes',{sessions:[{title:'Fix the importer'}]}),'Fix the importer · 2')
})
test('draft-only bridge packets stay small with large histories',()=>{
 const s={id:'a',messages:[{text:'x'.repeat(1000000)}],draft:''}
 const b={sessions:[s],report:'y'.repeat(1000000)}
 const patch=delta(b,{...b,sessions:[{...s,draft:'Hi'}]})
 assert.deepEqual(patch,{chats:{},fields:{},drafts:{a:'Hi'},removed:[]})
 assert.ok(JSON.stringify(patch).length<100)
})

test('Antigravity tags select one recipient, with independent three-way reviews',()=>{
  for(const tag of ['@agy','@Antigravity','@AGY']){
    assert.deepEqual(tagged(tag+' review this'),{to:['Antigravity'],draft:'review this'})
  }
  const event={session:'main',batch:'triple',body:'brief',to:['Claude','Codex','Antigravity']}
  let b=sent(upgrade({}),event)
  for(const provider of event.to){
    b=reply(b,{...event,provider,status:'done',text:'Response from '+provider},true)
  }
  const s=b.sessions[0]
  assert.equal(setsOfReplies(s.messages)[0].answers.length,3)
  assert.equal(continuity({...s,to:['Antigravity']}),'')
})

test('a private note cannot become the sidebar or Dot title',()=>{
  const chat=append(session(),[{by:'You',to:'Local note',text:'secret note'}])
  assert.equal(chat.title,'New chat')
  assert.equal(append(chat,[{by:'You',to:'Codex',text:'Test checkout'}]).title,'Test checkout')
  assert.equal(chat.messages[0].text,'secret note')
})

test('reply format instructions never become the chat title',async()=>{
  const {append,session}=await import('../ui/sessions.mjs')
  const {formats}=await import('../ui/replies.mjs')
  const s=append(session(),[{by:'You',to:'Claude',text:'Pick a launch date\n\n'+formats.question,batch:'b'}])
  assert.equal(s.title,'Pick a launch date')
  const only=append(session(),[{by:'You',to:'Claude',text:formats.artifact,batch:'c'}])
  assert.equal(only.title,'New chat')
})

test('Copilot tags and history respect account, comparison and second-opinion boundaries',()=>{
  for(const tag of ['@Copilot','@copilot','@COPILOT'])
    assert.deepEqual(tagged(tag+' next'),{to:['Copilot'],draft:'next'})
  assert.deepEqual(tagged('@copilot-x next'),{draft:'@copilot-x next'})
  const accounts={Copilot:'work'}
  const pair={session:'main',batch:'one',body:'first',accounts,to:['Copilot']}
  let b=reply(sent(upgrade({}),pair),{...pair,provider:'Copilot',text:'first reply',status:'done'})
  const group={...pair,batch:'many',body:'shared',to:['Claude','Codex','Antigravity','Copilot']}
  b=sent(b,group)
  for(const provider of [...group.to].reverse())
    b=reply(b,{...group,provider,text:'private '+provider,status:'done'})
  const s={...active(b),accounts,to:['Copilot'],draft:'next'}
  assert.equal(setsOfReplies(s.messages)[0].answers.length,4)
  assert.equal(continuity(s),'You\nfirst\n\nCopilot\nfirst reply')
  assert.equal(outgoing({...s,accounts:{}}),'next')
  assert.equal(outgoing({...s,route:{task:'review'}}),'next')
  assert.equal(outgoing({...s,to:group.to}),'next')
})

test('only an explicit fresh retry of the same question replaces a failed comparison slot',async()=>{
  const {setsOfReplies}=await import('../ui/sessions.mjs')
  let b=sent(upgrade({draft:'Q'}),{session:'main',batch:'a',body:'Q',to:['Codex','Copilot']})
  for(const [provider,status] of [['Codex','done'],['Copilot','failed']])
    b=reply(b,{session:'main',batch:'a',provider,status,text:status})
  const retry=(body,flag)=>sent(replaceSession(b,'main',s=>({...s,draft:body,fresh:true,retryOf:flag})),
    {session:'main',batch:'b',body,to:['Copilot']})
  const batches=book=>setsOfReplies(active(book).messages)[0].answers.map(a=>a.batch)
  assert.deepEqual(batches(retry('different','a')),['a','a'])
  assert.deepEqual(batches(retry('Q',null)),['a','a'])
  assert.deepEqual(batches(retry('Q','a')),['a','b'])
})

test('file and skill turns stay out of automatic history',()=>{
  for(const name of ['Reference document','Project instructions']){
    const s={to:['Codex'],messages:[
      {by:'You',to:'Codex',batch:'one',text:'Question\n\n'+name+' · sample.md\nprivate excerpt'},
      {by:'Codex',batch:'one',status:'done',text:'quoted excerpt'}]}
    assert.equal(continuity(s),'')
  }
})

test('chat tier comes from the draft and the route, and a click lasts one message',()=>{
  assert.equal(tierOf('why is the build slow?',null,false),'quick')
  assert.equal(tierOf('a'.repeat(400),null,false),'quick')
  assert.equal(tierOf('a'.repeat(401),null,false),'standard')
  assert.equal(tierOf('short\n```js\nx\n```',null,false),'standard')
  assert.equal(tierOf('short',null,true),'standard')
  assert.equal(tierOf('a'.repeat(4000),null,false),'standard')
  assert.equal(tierOf('a'.repeat(4001),null,false),'deep')
  for(const task of ['fix','review','research'])assert.equal(tierOf('short',task,false),'deep')
  assert.equal(tierOf('short','draft',false),'quick')
  assert.ok(attached('Q\n\nReference document · a.md\nx')&&!attached('Reference document is a phrase'))
  const b=replaceSession(upgrade({}),'main',s=>({...s,tier:'deep'}))
  const e={session:'main',batch:'t',body:'hi',to:['Claude'],tier:'deep'}
  const after=sent(b,e)
  assert.equal(active(after).tier,null)
  assert.equal(active(after).messages[0].tier,'deep')
  assert.equal(active(sent(upgrade({}),{...e,tier:null})).messages[0].tier,undefined)
  const done=reply(after,{...e,provider:'Claude',status:'done',text:'ok',usage:{input:1,output:2}})
  assert.deepEqual(active(done).messages[1].usage,{input:1,output:2})
})
test('tasks use Quick only when the project has a check',()=>{
  assert.equal(taskTier('npm test'),'quick')
  assert.equal(taskTier(''),'standard')
  assert.equal(taskTier(undefined),'standard')
})

import {estimate,mentioned,sends,sentTo} from '../ui/sessions.mjs'
test('a whole leading run of tags becomes the recipients',()=>{
  assert.deepEqual(tagged('@claude @codex compare these'),{to:['Claude','Codex'],draft:'compare these'})
  assert.deepEqual(tagged('@Copilot @AGY @copilot go'),{to:['Copilot','Antigravity'],draft:'go'})
  assert.deepEqual(tagged('@claude '),{to:['Claude'],draft:''})
  // Not finished yet, or not a tag at all: stays text.
  assert.deepEqual(tagged('@claude @codex'),{draft:'@claude @codex'})
  assert.deepEqual(tagged('@claude @cod'),{to:['Claude'],draft:'@cod'})
  assert.deepEqual(tagged('@claude@codex hi'),{draft:'@claude@codex hi'})
  assert.deepEqual(tagged('@gpt hi'),{draft:'@gpt hi'})
  // Only the leading run counts.
  assert.deepEqual(tagged('@claude hi @codex'),{to:['Claude'],draft:'hi @codex'})
})
test('a tag inside a sentence only offers to add that agent',()=>{
  assert.deepEqual(mentioned('ask @codex about the flaky test',['Claude']),['Codex'])
  assert.deepEqual(mentioned('ask @codex and @agy, then @codex',[]),['Codex','Antigravity'])
  assert.deepEqual(mentioned('ask @codex about it',['Codex']),[])
  assert.deepEqual(mentioned('mail me@copilot.com or @copilot-x',[]),[])
  assert.deepEqual(mentioned('@claude look at @codex output',['Claude']),['Codex'])
})
test('a sent message names its recipients from the saved text',()=>{
  assert.equal(sentTo({by:'You',to:'Claude + Copilot'}),'Claude · Copilot')
  assert.equal(sentTo({by:'You',to:['Codex']}),'Codex')
  assert.equal(sentTo({by:'You',to:'Local note'}),'')
  assert.equal(sentTo({by:'You'}),'')
})
test('the token estimate is characters over four for every request',()=>{
  assert.equal(estimate(400,1,''),100)
  assert.equal(estimate(400,4,''),400)
  assert.equal(estimate(400,2,'Codex'),300)
})
test('sends counts how many of today\'s chat messages were Quick',()=>{
  const at=Date.now(),old=at-2*864e5
  const book=upgrade({sessions:[{id:'a',messages:[
    {by:'You',to:'Claude',batch:'1',tier:'quick',at,text:'a'},
    {by:'You',to:'Claude',batch:'2',tier:'standard',at,text:'b'},
    {by:'You',to:'Claude',batch:'3',at,text:'c'},
    {by:'You',to:'Claude',batch:'4',tier:'quick',at:old,text:'d'},
    {by:'You',to:'Local note',text:'e',at},
    {by:'Claude',batch:'1',status:'done',at,text:'f'}]}]})
  assert.deepEqual(sends({p:book,empty:{}},at-1000),{total:3,quick:1})
})
