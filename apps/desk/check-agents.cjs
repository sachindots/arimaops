#!/usr/bin/env node
// One disposable desktop. Only --live enables the three fixed synthetic briefs in agent_host.py.
const fs=require('node:fs'),assert=require('node:assert/strict')
const {spawn}=require('node:child_process')
const {createInterface}=require('node:readline')
const {once}=require('node:events')
const {setTimeout:wait}=require('node:timers/promises')
process.chdir(__dirname)
const flags=process.argv.slice(2)
if(flags.length>1||flags.some(f=>!['--live','--browser','--preflight'].includes(f)))throw Error('Expected --live, --preflight, --browser or no arguments')
const live=flags.includes('--live'),preflight=flags.includes('--preflight'),visible=live||flags.includes('--browser')
const simulateCopilot=!live&&!preflight
const report={mode:live?'live':preflight?'preflight':'fixture',at:new Date().toISOString(),profiles:{},results:{},workflow:'incomplete'}
const note='PRIVATE-CHECKOUT-243'
const branch='Shipping boundary review'
const market='Salon discovery'
const followUp='Which assertion would catch the empty-cart regression?'
const steps=[]
function step(message){console.log('•',message);steps.push(message)}

async function controls(browser,html,post){
 if(!browser){
   const ui=require('./tests/interface.cjs')(html)
   ui.window.webkit.messageHandlers.desk.postMessage=raw=>post(JSON.parse(raw))
   ui.packets.forEach(post)
   await wait(150)
   return {
     deliver:event=>ui.window.arimaEvent(event),
     click:name=>ui.exact(name),
     project:name=>ui.exact(name),
     fill:(label,v)=>ui.fire(label==='Message'?'textarea':'input',label,'input',v),
     submit:name=>ui.form(name),
     draft:()=>ui.find('textarea','Message')?.value,
     disabled:()=>ui.find('button','Review & send')?.attrs.disabled!=null,
     text:()=>ui.root.textContent
   }
 }
 const p=await browser.newPage({offline:true,viewport:{width:1360,height:860},reducedMotion:'reduce'})
 p.setDefaultTimeout(7000)
 await p.route(/^https?:/,r=>r.abort())
 await p.exposeFunction('deskPacket',raw=>post(JSON.parse(raw)))
 await p.setContent(html.replace('</head>','<script>window.webkit={messageHandlers:{desk:{postMessage:window.deskPacket}}}</script></head>'))
 await p.locator('#app main').waitFor()
 const button=name=>p.getByRole('button',{name,exact:true})
 const click=name=>button(name).click()
 const field=label=>p.getByLabel(label,{exact:true})
 // A sidebar project's accessible name ends with its status dot, e.g. "Checkout QA Unread".
 const escape=text=>text.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')
 const project=name=>p.getByRole('navigation').getByRole('button',{name:new RegExp('^'+escape(name)+'( (Unread|Running|Needs attention))?$')}).click()
 return {click,submit:click,project,fill:(label,v)=>field(label).fill(v),
         draft:()=>field('Message').inputValue(),text:()=>p.locator('body').innerText(),
         disabled:()=>button('Review & send').isDisabled(),
         deliver:event=>p.evaluate(e=>window.arimaEvent(e),event)}
}

async function run(){
 let browser
 if(visible){
   const {chromium}=require('playwright-core')
   const executablePath=process.env.ARIMA_BROWSER||['/usr/bin/google-chrome','/usr/bin/chromium',chromium.executablePath()].find(f=>fs.existsSync(f))
   browser=await chromium.launch({headless:false,executablePath,slowMo:160,timeout:15000})
 }
 const child=spawn('/usr/bin/python3',['-B','tests/agent_host.py',...(live||preflight?flags:[])],{stdio:['pipe','pipe','inherit']})
 const pending=new Map(),responses=new Map(),sent=new Set()
 let seq=0,ui,error,queue=Promise.resolve()
 const post=msg=>child.stdin.write(JSON.stringify(msg)+'\n')
 const rpc=op=>new Promise((resolve,reject)=>{
   const id=++seq,timer=setTimeout(()=>{pending.delete(id);reject(Error('Timed out opening '+op))},40000)
   pending.set(id,(v,e)=>{clearTimeout(timer);pending.delete(id);if(e)reject(Error(e));else resolve(v)})
   post({op,seq:id})
 })
 createInterface({input:child.stdout}).on('line',line=>{
   const msg=JSON.parse(line)
   if(msg.seq)return pending.get(msg.seq)?.(msg.value,msg.error)
   if(msg.error){error=Error(msg.error);return}
   const e=msg.event
   if(e.type==='error'||e.type==='dismiss'){error=Error(e.message||'Request not approved');return}
   if(e.type==='sent')sent.add(e.to[0])
   if(e.type==='answer'){
     responses.set(e.provider,e)
     report.results[e.provider]={status:e.status,characters:e.status==='done'?e.text.length:0}
     if(e.status!=='done')report.results[e.provider].reason=e.text.slice(0,185)
     console.log(e.provider,e.status,e.status==='done'?e.text.slice(0,550).replace(/[\x00-\x1f]/g,' '):e.text.slice(0,185))
   }
   queue=queue.then(()=>ui.deliver(e)).catch(e=>{error=e})
 })
 const until=async(fn,limit=8500)=>{
   const end=Date.now()+limit
   do {
     if(error)throw error
     if(await fn())return
     await wait(100)
   }while(Date.now()<end)
   throw Error('Timed out after '+steps.at(-1))
 }
 try{
   const {html,briefs,profiles,restricted}=await rpc('page')
   report.networkBlocked=restricted
   for(const p of profiles)report.profiles[p.provider]=p.state
   console.log(live?'REAL CLIs · one request per eligible provider':preflight?'REAL CLI STATUS · sends disabled':'SIMULATION · no provider connections',report.profiles)
   ui=await controls(browser,html,packet=>post({op:'packet',packet}))
   const {click,submit,fill,text,draft}=ui
   async function request(name){
     const state=report.profiles[name]
     if(state==='missing'){report.results[name]={status:state};return}
     await fill('Message','@'+(name==='Antigravity'?'agy':name)+' '+briefs[name])
     await until(async()=>await draft()===briefs[name])
     if(state!=='signedIn'||restricted||preflight){
       assert.equal(await ui.disabled(),state!=='signedIn'||restricted)
       const status=state!=='signedIn'?state:restricted?'networkBlocked':'readyForApproval'
       report.results[name]={status}
       console.log(name,'stopped before sending ·',status)
       return
     }
     assert(!(await ui.disabled()))
     await click('Review & send')
     await until(()=>sent.has(name))
   }
   step('Create a disposable Git project and write a private note')
   await click('Add project')
   await fill('Project name','Checkout QA')
   await submit('Create')
   await until(async()=> (await text()).includes('Your first task will appear here'))
   await click('Chats')
   await click('New chat')
   await fill('Message',note)
   await click('Save note')
   step('Ask Codex for a checkout fix')
   await request('Codex')
   step('Branch into independent Antigravity QA')
   await click('New branch')
   await fill('Chat name',branch)
   await submit('Create branch')
   await until(async()=> (await text()).includes(branch)&&await draft()==='')
   assert(!(await text()).includes(note))
   await request('Antigravity')
   step('Start a separate market-research project and ask Claude')
   await click('Add a project')
   await click('New research project')
   await fill('Project name',market)
   await submit('Create project')
   await click('Chats')
   await click('New chat')
   await request('Claude')
   if(simulateCopilot){
     step('Ask the Copilot stand-in in a fresh research chat')
     await click('Back to chats')
     await click('New chat')
     await request('Copilot')
   }
   step('Monitor active work and await replies without retrying')
   await click('Home')
   await click('Open Dot')
   assert(!(await text()).includes(note))
   await until(()=>responses.size===sent.size,192000)
   await queue
   await wait(380)
   await click('Minimise Dot')
   await click('Workspace settings')
   await click('Usage')
   await until(async()=> (await text()).includes('Recent requests'))
   if(visible)await wait(1700)
   await click('Close')
   step('Return to the parent thread and test draft recovery')
   await ui.project('Checkout QA')
   await click(branch)
   await click('Back to parent')
   if(sent.has('Codex')){
     await fill('Message',followUp)
     await wait(260)
     await click(branch)
     await click('Back to parent')
     assert.equal(await draft(),followUp)
   }
   await wait(300)
   const {books,repos,requests,calls}=await rpc('reopen')
   const id=Object.keys(repos).find(k=>repos[k]==='Checkout QA')
   const code=books[id],research=Object.values(books).find(b=>b.title===market)
   assert.equal(code.sessions.length,2)
   assert.equal(research.sessions.length,simulateCopilot?2:1)
   const parent=code.sessions.find(s=>!s.parent),childChat=code.sessions.find(s=>s.parent===parent.id)
   assert.equal(childChat.title,branch)
   assert(parent.messages.some(m=>m.to==='Local note'&&m.text===note))
   assert(!parent.title.includes(note))
   assert(!JSON.stringify([childChat,research]).includes(note))
   if(sent.has('Codex'))assert.equal(parent.draft,followUp)
   assert.deepEqual(requests,[...sent].sort())
   const chats={Codex:parent,Antigravity:childChat,Claude:research.sessions[0]}
   if(simulateCopilot)chats.Copilot=research.sessions[1]
   for(const [name,s] of Object.entries(chats)){
     const agents=s.messages.filter(m=>m.by!=='You')
     if(!sent.has(name)){assert.equal(agents.length,0);continue}
     assert.equal(agents.length,1)
     assert.equal(agents[0].by,name)
     assert.equal(agents[0].status,responses.get(name).status)
     assert.equal(agents[0].account,'system')
     assert.equal(agents[0].text,responses.get(name).text)
     if(!live)assert.deepEqual(calls[name],[briefs[name]])
   }
   assert.equal([...(code.attempts||[]),...(research.attempts||[])].length,sent.size)
   if(error)throw error
   report.workflow='passed'
   console.log('PASS · 2 projects, '+Object.keys(chats).length+' chats, independent context and SQLite reopen · requests:',sent.size)
   if(preflight){
     assert.equal(sent.size,0)
     console.log('Preflight only · no provider responses tested')
     return
   }
   if(Object.values(report.results).filter(r=>r.status==='done').length!==Object.keys(chats).length){
     console.log('INCOMPLETE · one or more providers did not answer')
     process.exitCode=2
   }else if(!live)console.log('All four simulated replies were routed correctly.')
   if(visible)await wait(2400)
 }finally{
   if(child.exitCode===null){const exit=once(child,'exit');child.stdin.end();await exit}
   if(browser)await browser.close()
 }
}
run().catch(err=>{console.error('Stopped at',steps.at(-1)||'browser startup',String(err.message).slice(-660));process.exitCode=1})
 .finally(()=>{
   if(live||preflight){
     report.lastStep=steps.at(-1)||'browser startup'
     const file=preflight?'agent-preflight.json':'agent-check.json'
     fs.writeFileSync(file+'.tmp-'+process.pid,JSON.stringify(report,null,2)+'\n',{mode:0o600,flag:'wx'})
     fs.renameSync(file+'.tmp-'+process.pid,file)
     console.log('Saved',__dirname+'/'+file)
   }
 })
