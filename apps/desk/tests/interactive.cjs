// Non-networked interaction test of the compiled desktop UI, using simulated model answers.
const assert=require('node:assert/strict')
const {setTimeout:wait}=require('node:timers/promises')
const mount=require('./interface.cjs')
const providers=['Claude','Codex','Antigravity','Copilot'],id='research_demo'
const accounts={defaults:{},profiles:providers.map(provider=>({provider,id:'system',label:'System',state:'signedIn'}))}
const seed={at:1,projects:[],workspaceControls:true,providers,accounts,notebooks:{[id]:{title:'Testing plan'}}}
const html=require('node:fs').readFileSync('public/index.html','utf8').replace('data-mode="demo"','data-mode="desktop"')
  .replace('<!--ARIMA_SEED-->','<script type="application/json" id="initial">'+JSON.stringify(seed)+'</script>')
const question=JSON.stringify({id:'root',component:'ChoicePicker',label:'Which test?',value:[],
  options:[{label:'Test restart',value:'a'},{label:'Test rollback',value:'b'}]})
const result='```artifact example.py\nprint("<i>no markup</i>")\n```'
async function journey(provider){
  const {root,packets,window,exact,form,find,fire}=mount(html)
  const emit=async e=>{window.arimaEvent(e);await wait(40)}
  const draft=()=>find('textarea','Message').value
  const fill=v=>fire('textarea','Message','input',v)
  const reviews=()=>packets.filter(p=>p.type==='review')
  async function respond(text){
    const request=reviews().at(-1)
    assert.deepEqual(request.to,[provider])
    await emit({...request,type:'sent',body:draft(),models:{[provider]:'sample-2'}})
    await emit({...request,type:'answer',provider,status:'done',text})
    assert(root.textContent.includes('Requested · sample-2'))
  }
  await wait(160)
  await exact('Workspace settings')
  await exact('Agents')
  await fire('input',provider+' chat model','input','sample-2')
  await form('Save '+provider+' model')
  assert.deepEqual(packets.at(-1),{type:'account',id,op:'model',provider,model:'sample-2'})
  await exact('Accounts')
  await exact('Add '+provider+' account')
  const method={Claude:'sso',Codex:'device',Antigravity:'manual',Copilot:'device'}[provider]
  await fire('select',provider+' sign-in method','change',method)
  await fire('input',provider+' account name','input','Team')
  await form('Create and sign in')
  assert.deepEqual(packets.at(-1),{type:'account',id,op:'add',provider,label:'Team',method})
  await exact('Close')
  await exact('Testing plan')
  await exact('Chats')
  await exact('New chat')
  await fill('@'+provider+' Help me test')
  await exact('Manage accounts')
  await exact('Close')
  assert.equal(draft(),'Help me test')
  await exact('Reply format')
  await exact('Ask me a question')
  assert(draft().includes('ChoicePicker'))
  assert.equal(reviews().length,0)
  await exact('Review & send')
  await respond(question)
  await fill('My existing draft')
  await exact('Test restart')
  assert.equal(draft(),'My existing draft\n\nWhich test?\nAnswer · Test restart')
  assert.equal(reviews().length,1)
  await exact('Reply format')
  await exact('Create an artifact')
  assert(draft().includes('```artifact'))
  await exact('Review & send')
  await respond(result)
  assert(!find('i','no markup'))
  assert(root.textContent.includes('<i>no markup</i>'))
  await exact('Save as…')
  const {batch,session}=reviews().at(-1)
  assert.deepEqual(packets.at(-1),{id,type:'save-artifact',session,batch,provider})
  await emit({id,type:'artifact-saved',session,batch,provider})
  assert(root.textContent.includes('Saved'))
  assert.equal(reviews().length,2)
  console.log('PASS · '+provider+' simulated UI · model, sign-in choice, editable answer, inert preview, save packet')
}
async function compare(){
  const {window,packets,exact,fire,root}=mount(html)
  const emit=async e=>{window.arimaEvent(e);await wait(35)}
  await wait(160)
  await exact('Testing plan')
  await exact('Chats')
  await exact('New chat')
  for(let mask=1;mask<8;mask++){
    const to=providers.filter((name,i)=>name==='Copilot'||mask&(1<<i))
    await fire('textarea','Message','input','Compare '+mask)
    await exact('Choose recipients')
    if(mask>1)await exact('Clear selection')
    if(mask===7)await exact('Compare all')
    else for(const n of to)await exact(n)
    await exact('Done')
    await exact('Review & send')
    const q=packets.at(-1)
    assert.equal(q.type,'review')
    assert.deepEqual(q.to,to)
    assert.equal(q.body,'Compare '+mask)
    assert.deepEqual(Object.keys(q.accounts),to)
    await emit({...q,type:'sent'})
    await exact('Stop Copilot')
    assert.deepEqual(packets.at(-1),{type:'stop',id,session:q.session,batch:q.batch,provider:'Copilot'})
    for(const provider of [...to].reverse()){
      await emit({...q,type:'answer',provider,status:provider==='Copilot'?'cancelled':'done',text:'Answer '+provider})
    }
    await exact('Compare replies')
    assert(root.textContent.includes('My decision'))
    await exact('Close')
  }
  console.log('PASS · all seven Copilot comparisons, independent drafts, Stop and out-of-order replies')
}
;(async()=>{for(const name of providers)await journey(name);await compare()})().catch(e=>{console.error(e);process.exitCode=1})

