import {Attachments} from './attachments.jsx'
import {Markdown} from './markdown.jsx'
import {formats,parseQuestion,parseArtifact} from './replies.mjs'
import {AccountPicker,Accounts} from './accounts.jsx'
import {count,projectAccount,selection} from './accounts.mjs'
import catalog from '../routes.json'
import {useEffect,useLayoutEffect,useRef,useState} from 'preact/hooks'
import {ArrowUp,ArrowUpRight,ArrowLeft,ArrowDown,BookMarked,Check,ChevronDown,ChevronRight,Clock3,CornerDownRight,FileText,GitFork,MessageSquare,MoreHorizontal,Pencil,Plus,Quote,Search,Square,SquareTerminal,X,Columns2,NotebookPen,Play,MessagesSquare,Settings2,Copy} from 'lucide-react'
import {TIERS,tierOf,attached,continuity,outgoing,replaceSession,estimate,mentioned,sentTo,tagged,active,context,recent,running,tree,upgrade,setsOfReplies} from './sessions.mjs'
import {FieldDialog,Sheet,Elapsed,IconButton} from './controls.jsx'
import {demo,native,terminal,post} from './rooms.jsx'

const age=t=>{
  if(!t)return ''
  const minutes=Math.floor((Date.now()-t)/60000)
  if(minutes<1)return 'Now'
  if(minutes<60)return minutes+'m'
  if(minutes<1440)return Math.floor(minutes/60)+'h'
  return new Date(t).toLocaleDateString(undefined,{month:'short',day:'numeric'})
}
const quote=m=>'Quoted from '+m.by+'\n'+m.text
const last=s=>s.messages.reduce((a,b)=>(b.finished||b.at||0)>=(a?.finished||a?.at||0)?b:a,null)
// A reply group reads as who answered, not as the text of whichever reply finished last.
function preview(s,tail){
  const group=tail.batch?s.messages.filter(m=>m.batch===tail.batch&&m.by!=='You'&&!m.judge):[]
  if(group.length>1){
    const done=group.filter(m=>m.status==='done').map(m=>m.by),bad=group.filter(m=>!['done','pending'].includes(m.status)).map(m=>m.by)
    return [done.length&&done.join(', ')+' replied',bad.length&&bad.join(', ')+' failed'].filter(Boolean).join(' · ')||'Waiting for replies'
  }
  return tail.text.replace(/[#*_`>|]+/g,'').replace(/\s+/g,' ').trim()
}
const failedState=m=>['failed','interrupted','cancelled'].includes(m.status)

export function AllChats({p,rooms,go,visit,plan}){
  const b=upgrade(rooms.books[p.id])
  const [query,setQuery]=useState('')
  const [search,setSearch]=useState(false)
  const [filter,setFilter]=useState('all')
  const [expanded,setExpanded]=useState(()=>[active(b).parent||b.current])
  const chats=recent(b),list=tree(b,query,filter)
  const children=id=>chats.filter(c=>c.parent===id)
  const auto=!!query||filter!=='all'
  function show(s){
    while(s?.parent){
      if(!auto&&!expanded.includes(s.parent))return false
      s=b.sessions.find(t=>t.id===s.parent)
    }
    return true
  }
  function start(){
    const pending=chats.find(s=>!s.parent&&s.title==='New chat'&&!s.messages.length&&!s.draft)
    if(pending)return visit(p.id,pending.id)
    rooms.createChat(p.id,'New chat',null,b.starter||'')
    go('chat')
  }
  return <section class="home inner">
    <header class="heading">
      <div><h1>{p.name}</h1><p>{p.mission||p.branch}</p></div>
      <div class="line task-buttons">{(native||demo)&&<button class="quiet" onClick={plan}>Draft with a playbook</button>}<button class="primary" onClick={start}><Plus/>New chat</button></div>
    </header>
    <div class="list-header">
      {search?<label class="finder"><Search/><input ref={el=>el?.focus()} aria-label="Search chats" value={query} placeholder="Search titles and messages" onInput={e=>setQuery(e.target.value)} onKeyDown={e=>{if(e.key==='Escape'){setSearch(false);setQuery('')}}}/></label>:
        <h2>{filter==='all'?'Recent chats':filter==='running'?'Running chats':'Unread chats'}</h2>}
      <div class="line push">
        {p.running>0&&!search&&<button class={'filter'+(filter==='running'?' on':'')} onClick={()=>setFilter(filter==='running'?'all':'running')}><i class="spot green"/>{p.running} running</button>}
        {!!p.signals.unread&&!search&&<button class={'filter'+(filter==='unread'?' on':'')} onClick={()=>setFilter(filter==='unread'?'all':'unread')}>{p.signals.unread} unread</button>}
        <IconButton label={search?'Clear search':'Search chats'} action={()=>{setQuery('');setSearch(!search)}}>{search?<X/>:<Search/>}</IconButton>
      </div>
    </div>
    <div class="session-list">{list.filter(({s})=>show(s)).map(({s,depth})=>{
      const tail=last(s),kids=children(s.id),jobs=running(s)
      const open=expanded.includes(s.id)||auto
      return <div class={'session-row'+(depth?' child':'')} key={s.id} style={{paddingLeft:Math.min(depth,3)*21}}>
        <button class="open-session" onClick={()=>visit(p.id,s.id)}>
          {depth?<CornerDownRight/>:<MessageSquare/>}
          <span class="session-copy"><strong class="truncate">{s.title}{s.unread&&<i class="spot cyan"/>}</strong>
            <span class="truncate">{jobs.length?jobs.map(m=>m.by).join(' and ')+' working…':s.draft&&!s.unread?'Draft · '+s.draft:tail?.to==='Local note'?'Private note':tail?preview(s,tail)||'Empty chat':'Empty chat'}</span>
          </span>
          {jobs.length>0&&<i aria-label="Running" class="spot green"/>}
          <time>{age(s.updated)}</time>
        </button>
        {kids.length>0&&!auto&&<button class="branches" aria-label={(open?'Hide':'Show')+' branches of '+s.title} aria-expanded={open}
          onClick={()=>setExpanded(open?expanded.filter(k=>k!==s.id):[...expanded,s.id])}><GitFork/>{kids.length}{open?<ChevronDown/>:<ChevronRight/>}</button>}
      </div>
    })}</div>
    {!list.length&&<div class="empty">{query?'No matching chats':filter!=='all'?'Nothing here right now.':'Start a new chat for this project.'}
      {filter!=='all'&&<button class="secondary" onClick={()=>setFilter('all')}>Show all chats</button>}</div>}
  </section>
}

const mac=typeof navigator!=='undefined'&&/Mac/.test(navigator.platform)
const reasons={signedOut:'signed out',keyringBlocked:'keyring unavailable',missing:'not installed',unknown:'login not verified',unchecked:'login not checked'}
const tagName=n=>n==='Antigravity'?'agy':n.toLowerCase()
function Author({name}){
  return <span aria-hidden="true" class={'author '+name.toLowerCase()}>{name==='Claude'?'✳':name==='Codex'?'⌘':name.charAt(0)}</span>
}
function ReplyActions({m,act}){
  return <IconButton label={'Actions for '+m.by} extra="more" action={()=>act({kind:'message',m})}><MoreHorizontal/></IconButton>
}
function Response({m,stop,act,compare=false,answer,save,saved}){
  const interactive=native&&!m.judge&&!compare&&m.status==='done'&&!m.manual
  const question=interactive&&parseQuestion(m.text)
  const file=interactive&&parseArtifact(m.text)
  const pending=m.status==='pending'
  return <article class={'reply'+(pending?' busy':'')}>
    <div class="byline"><Author name={m.by}/><strong>{m.judge?'Combined review · '+m.judge:m.by}</strong>{m.accountLabel&&<small>{m.accountLabel}</small>}{m.model&&<small class="model-id">Requested · {m.model}</small>}{m.manual&&<small>Imported</small>}
      {pending?<><i class="spot green"/><Elapsed at={m.at}/><button class="quiet push" onClick={()=>stop(m)}><Square/>Stop {m.by}</button></>:
        <>{m.status&&m.status!=='done'&&(m.judge&&/skipped|paused/i.test(m.text)?<span>skipped</span>:<span class="red">{m.status}</span>)}
          {!compare&&<ReplyActions m={m} act={act}/>}</>}
    </div>
    {question?<div class="agent-question">
      <strong>{question.label}</strong>
      <div class="line">{question.options.map(o=><button key={o.value} class="secondary" disabled={!answer}
        onClick={()=>answer(question.label+'\nAnswer · '+o.label)}>{o.label}</button>)}</div>
      <small>{answer?'Choose to draft a reply, or type your own answer.':'Select only this agent and account to draft an answer.'}</small>
    </div>:file?<div class="agent-artifact">
      <div class="line"><FileText/><strong>{file.name}</strong>
        {saved&&<small role="status" class="green">Saved</small>}
        <button class="secondary push" onClick={save}>Save as…</button></div>
      <pre>{file.content}</pre>
    </div>:m.text?<div class="prose-wrap" aria-live={pending?'polite':'off'}><Markdown text={m.text}/></div>:<div class="prose" aria-live={pending?'polite':'off'}>{m.text}</div>}
  </article>
}

function Recipients({options,to,close,save}){
  const [selected,set]=useState(()=>options.filter(n=>to.includes(n)))
  const all=selected.length===options.length
  const toggle=name=>set(options.filter(n=>n===name?!selected.includes(n):selected.includes(n)))
  return <Sheet kind="recipients" title="Recipients" close={close}>
    <div class="options">
      <button onClick={()=>save([])}><NotebookPen/>Private note{!selected.length&&<Check class="push"/>}</button>
      {!!options.length&&<div class="line">
        <small>Choose one or more</small>
        {options.length>1&&<button class="quiet push" onClick={()=>set(options)} disabled={all}>
          <Columns2/>{options.length===2?'Compare independently':'Compare all'}</button>}
      </div>}
      {options.map(name=><button key={name} aria-label={name} aria-pressed={selected.includes(name)} onClick={()=>toggle(name)}>
        <Author name={name}/>{name}<span class="push">{selected.includes(name)&&<Check/>}</span>
      </button>)}
    </div>
    <p>{demo?'This sample uses a fixed question and simulated replies.':!options.length?'No agent CLI is installed.':'Compare sends only the draft to each selected agent. Previous turns and other agents’ replies stay out.'}</p>
    <div class="end">
      {selected.length>0&&<button class="quiet" onClick={()=>set([])}>Clear selection</button>}
      <button class="primary" aria-label="Done" onClick={()=>save(selected)}>Done{selected.length>1?' · '+selected.length:''}</button>
    </div>
  </Sheet>
}

function Comparison({group,decision,close,save,stop,choose,retry,streams}){
  const [selected,set]=useState(0)
  const [text,setText]=useState(decision||'')
  return <Sheet kind="comparison" title="Compare replies" close={close}>
    <p class="question">{group.question}</p>
    <div class="compare-tabs underline">{group.answers.map((m,i)=><button class={i===selected?'on':''} onClick={()=>set(i)} key={m.by}>{m.by}</button>)}</div>
    <div class={'comparison-grid'+(group.answers.length===3?' three':group.answers.length===4?' four':'')}>{group.answers.map((m,i)=><div class={i===selected?'shown':''} key={m.by}>
      <Response m={streams[m.batch+m.by]?{...m,text:streams[m.batch+m.by]}:m} stop={stop} compare/>
      {['failed','cancelled','interrupted'].includes(m.status)&&retry&&<button class="secondary" onClick={()=>retry(m)}>Retry {m.by} in this comparison</button>}
      {m.status==='done'&&<button class="quiet" onClick={()=>choose(m)}><Quote/>Quote {m.by}</button>}
    </div>)}</div>
    {group.judge&&<section class="judge-result"><h3>Combined review</h3><Response m={group.judge} stop={stop} compare/></section>}
    <label>My decision<textarea rows="3" aria-label="My decision" value={text} placeholder="What will you do, and why?" onInput={e=>setText(e.target.value)}/></label>
    <div class="end"><small>Private to this chat</small><button class="primary" onClick={()=>save(text.trim())}>Save decision</button></div>
  </Sheet>
}

export function Chat({p,rooms,go,visit,screen,plan,prepare}){
  const id=p.id,b=upgrade(rooms.books[id]),s=active(b),sid=s.id
  const children=b.sessions.filter(c=>c.parent===sid)
  const parent=b.sessions.find(t=>t.id===s.parent)
  const scroller=useRef(null),input=useRef(null),follow=useRef(true)
  const [jump,setJump]=useState(false)
  const [limit,showMore]=useState(24)
  const pairs=setsOfReplies(s.messages)
  const [panel,act]=useState(()=>screen==='compare'&&pairs.length?{kind:'compare',batch:pairs[0].batch}:
    screen==='compose'?{kind:'context'}:screen==='agents'?{kind:'to'}:screen==='message'?{kind:'message',m:s.messages.at(-1)}:screen==='new-branch'?{kind:'branch'}:null)
  const modal=panel?.kind,close=()=>act(null)
  const draft=s.draft||'',to=s.to||[],jobs=running(s)
  useLayoutEffect(()=>{const el=input.current;if(el){el.style.height='auto';el.style.height=el.scrollHeight+'px'}},[draft,sid])
  const write=(patch,urgent=false)=>rooms.edit(id,sid,patch,urgent)
  const bottom=()=>{const el=scroller.current;if(el)el.scrollTop=el.scrollHeight;follow.current=true;setJump(false)}
  const remembered=rooms.local[id]?.scroll?.[sid]
  useEffect(()=>{
    const el=scroller.current
    if(remembered!=null){el.scrollTop=remembered;follow.current=false}
    if(!s.messages.length)input.current?.focus()
    if(screen==='review'&&demo)rooms.simulate(id,sid)
    return ()=>{
      rooms.local[id]??={}
      rooms.local[id].scroll??={}
      rooms.local[id].scroll[sid]=follow.current?null:el?.scrollTop
    }
  },[])
  const prior=useRef(s.messages)
  useEffect(()=>{
    if(prior.current===s.messages){if(follow.current)bottom();return}
    prior.current=s.messages
    if(follow.current)bottom()
    else setJump(true)
  },[s.messages])
  function insert(text){
    write({draft:[draft,text].filter(Boolean).join('\n\n')},true)
    close()
    requestAnimationFrame(()=>input.current?.focus())
  }
  function stop(m){rooms.stop(id,sid,m)}
  function saveNote(){if(!draft.trim())return;follow.current=true;rooms.note(id,sid)}
  const selected=pairs.find(g=>g.batch===panel?.batch)
  const choose=m=>insert(quote(m))
  const routed=s.route&&catalog.models[s.route.key]
  const reviewed=!!to.length&&native
  const options=rooms.providers
  const [override,setOverride]=useState({})
  const lastRequest=[...s.messages].reverse().find(m=>m.by==='You'&&m.batch)?.batch
  useEffect(()=>setOverride({}),[lastRequest])
  const accounts=selection(rooms.accounts,id,to,override)
  const judges=to.filter(n=>['Codex','Antigravity','Copilot'].includes(n))
  // Auto picks from the draft; a click changes the tier for this message only.
  const tier=s.tier||tierOf(draft,s.route?.task,attached(draft))
  // Combined review costs one more request that rereads every answer, so it is off unless chosen, and Quick never offers it.
  const judge=tier!=='quick'&&to.length>1&&judges.includes(s.judge)?s.judge:''
  const tries={}
  for(const a of b.attempts||[])tries[a.by+'/'+a.account]=a
  const limited=name=>{const a=tries[name+'/'+(accounts[name]||'system')];return !!a?.limited&&Date.now()-a.at<5*36e5}
  const room=Math.max(0,15900-draft.length),fit=text=>text.length<=room?text:'…'+text.slice(-room)
  const request={...s,accounts,judge,tier:routed?null:tier}
  const history=continuity(request),size=outgoing(request).length
  const profileOf=name=>rooms.accounts?.profiles.find(p=>p.provider===name&&p.id===accounts[name])
  const unavailable=native&&to.some(n=>!options.includes(n))
  const notReady=rooms.accounts&&to.some(name=>{const profile=profileOf(name);return !profile||profile.state!=='signedIn'||profile.checking})
  // A red dot: signed out or not installed. A login being checked is not a problem yet.
  const gone=to.filter(n=>native&&!options.includes(n)||!!rooms.accounts&&!profileOf(n)?.checking&&profileOf(n)?.state!=='signedIn')
  const offline=reviewed&&rooms.accounts?.networkBlocked
  const waiting=reviewed&&jobs.length>0
  const canSend=!offline&&!notReady&&!unavailable&&!!draft.trim()&&!rooms.pending&&(!reviewed||size<=16000)&&!waiting
  const problem=offline?'Network access is blocked here. Open ArimaOps from Applications. Your draft stays local.':
    unavailable?'A selected CLI is unavailable. Check Workspace settings or choose another recipient.':
    notReady?gone.length?gone.map(n=>n+': '+(reasons[profileOf(n)?.state]||'not signed in')).join(' · ')+'. Sign in, or remove '+(gone.length>1?'them':'it')+'.':'Check the login or choose a signed-in account before sending.':
    reviewed&&size>16000?'Shorten the draft or turn off history. The limit is 16,000 characters.':''
  const [replaced,setReplaced]=useState(null)
  // Recipients just built from tags, while the draft is still only a partial next tag: a second tag adds to them.
  const run=useRef(null)
  // The note belongs to the message being written; a send ends it.
  const note=replaced?.at===lastRequest&&replaced
  const pick=list=>{setReplaced(null);run.current=null;write({to:list,retryOf:null},true)}
  function compose(value){
    const t=tagged(value),partial=/^(@\w*)?$/
    if(!t.to||routed||!t.to.every(n=>demo||options.includes(n))){
      if(!partial.test(value))run.current=null
      return write({draft:value,retryOf:null})
    }
    const join=run.current&&/^@\w*$/.test(draft)
    const joined=join?[...new Set([...run.current,...t.to])]:t.to
    run.current=partial.test(t.draft)?joined:null
    const from=join&&note?note.from:to
    setReplaced(from.length===joined.length&&joined.every(n=>from.includes(n))?null:{from,to:joined,at:lastRequest})
    write({to:joined,draft:t.draft,retryOf:null})
  }
  const at=!routed&&/(^|\s)@(\w*)$/.exec(draft)
  const wanted=at?options.filter(n=>!gone.includes(n)&&(n.toLowerCase().startsWith(at[2].toLowerCase())||tagName(n).startsWith(at[2].toLowerCase()))):[]
  const extra=routed?[]:mentioned(draft,to).filter(n=>options.includes(n))
  const tokens=to.length&&draft.trim()?estimate(size,to.length,judge):0
  return <section class="conversation">
    <div class="chat-title">
      <IconButton label={parent?'Back to parent':'Back to chats'} action={()=>parent?visit(id,parent.id):go('chats')}><ArrowLeft/></IconButton>
      <div class="truncate">
        {!parent&&<small class="phone-project truncate">{p.name}</small>}
        {parent&&<button class="parent truncate" onClick={()=>visit(id,parent.id)}>{parent.title}</button>}
        <h2 class="truncate">{s.title}</h2>
      </div>
      <button class="quiet push" aria-label="New branch" onClick={()=>act({kind:'branch'})}><GitFork/><span>Branch</span></button>
      <IconButton label="Chat options" action={()=>act({kind:'chat'})}><MoreHorizontal/></IconButton>
    </div>
    <div class="transcript" ref={scroller} onScroll={e=>{
      const el=e.currentTarget
      follow.current=el.scrollHeight-el.clientHeight-el.scrollTop<55
      if(follow.current)setJump(false)
    }}>
      <div class="readable">
        {s.task&&<details class="old-brief"><summary>Playbook details · {s.task.goal}</summary>
          {['check','next','decision','proof','manualOwner'].map(k=>s.task[k]&&<p>{({check:'Acceptance check',next:'Next action',decision:'Decision',proof:'Evidence',manualOwner:'Owner'})[k]} · {s.task[k]}</p>)}
          <div class="line"><button class="quiet" onClick={()=>prepare({workflow:'review',body:s.task.goal,owner:to[0],parent:s.id})}>Second opinion</button>
          <button class="quiet" disabled={!!jobs.length} onClick={()=>prepare({workflow:s.route?.task||'fix',body:s.task.goal,owner:to[0],replace:s.id})}>Agent fit</button></div>
        </details>}
        {!s.messages.length&&<div class="welcome">
          <MessagesSquare/><h2>{parent?'New branch':'New chat'}</h2>
          <p>{parent?'Start fresh or choose context from the parent chat.':'Write a private note or choose agents to ask.'}</p>
          {demo&&<button class="secondary" onClick={()=>rooms.simulate(id,sid,to)}><Play/>Try a sample review</button>}
        </div>}
        {s.messages.length>limit&&<button class="secondary" onClick={()=>{
          const el=scroller.current,height=el.scrollHeight
          showMore(limit+24)
          requestAnimationFrame(()=>{el.scrollTop+=el.scrollHeight-height})
        }}>Show earlier messages · {s.messages.length-limit}</button>}
        {s.messages.slice(-limit).map((m,i)=>{
          const pair=pairs.find(g=>g.batch===m.batch)
          const isLast=pair&&s.messages.findLast(a=>a.batch===m.batch)===m
          return <div key={s.messages.length-Math.min(s.messages.length,limit)+i}>
            {m.by==='You'?<div class="turn"><ReplyActions m={m} act={act}/><div class="prompt">
              {m.to==='Local note'?<><small>Private note</small><Markdown text={m.text}/></>:<><div class="prose">{m.text}</div>{sentTo(m)&&<small class="sent-to">to {sentTo(m)}</small>}</>}</div></div>:
              <Response m={rooms.streams[m.batch+m.by]?{...m,text:rooms.streams[m.batch+m.by]}:m} act={act} stop={stop}
                answer={!jobs.length&&to.length===1&&to[0]===m.by&&accounts[m.by]===(m.account||'system')?insert:null}
                saved={rooms.savedArtifact===JSON.stringify([id,sid,m.batch,m.by])}
                save={()=>post('save-artifact',id,{session:sid,batch:m.batch,provider:m.by})}/>}
            {!m.judge&&failedState(m)&&<div class="pair-actions line">
              <button class="secondary" disabled={!!draft||jobs.length>0||!!routed&&to[0]!==m.by} onClick={()=>{
                const original=s.messages.find(a=>a.by==='You'&&a.batch===m.batch)
                if(!original)return
                setOverride({[m.by]:m.account||'system'})
                write({draft:original.text,to:[m.by],fresh:true,...(pair?{retryOf:m.batch}:{})},true)
                input.current?.focus()
              }}>Retry {m.by}</button><small>{m.text.startsWith('Usage limit reported')?'Choose an account and review before sending.':'Fills the draft. Review before sending.'}</small>
            </div>}
            {s.task?.path&&m.status==='done' &&<div class="patch-result">
              {m.check?.error&&<p class="warning">Stopped · {m.check.error}</p>}
              {m.check?.digest?<small class="green">Saved · {m.check.digest.slice(0,12)} · {m.check.verification||'Syntax only'} · Verify the saved result.</small>:
                <button class="secondary" onClick={()=>post('check-edit',id,{session:s.id,path:s.task.path,base:s.task.base,batch:m.batch})}>{s.task.rule?'Run checks & review diff':'Check syntax & review diff'}</button>}
            </div>}
            {isLast&&<div class="pair-actions">
              <button class="secondary" onClick={()=>act({kind:'compare',batch:m.batch})}><Columns2/>{s.decisions?.[m.batch]?'Review decision':'Compare replies'}</button>
              {s.decisions?.[m.batch]&&<p class="prose"><strong>Decision</strong> · {s.decisions[m.batch]}</p>}
            </div>}
          </div>
        })}
      </div>
    </div>
    <div class="compose-wrap readable">
      {jump&&<button class="secondary latest" onClick={bottom}><ArrowDown/>Latest reply</button>}
      <div class="composer">
        <div class="strip">
          {routed?<span class="route-display">{routed.host} · {routed.label}{routed.effort?' · '+routed.effort:''} · Private task</span>:
            waiting?<><span class="waiting"><i class="spot green"/>Waiting for {jobs.length===1?jobs[0].by:jobs.length+' replies'}</span>
              {jobs.length>1&&<button class="quiet" onClick={()=>jobs.forEach(stop)}><Square/>Stop all</button>}</>:
            <>{to.map(n=><span class="chip" key={n} title={n+(limited(n)?' · usage limit reported':gone.includes(n)?' · signed out':'')}>
                <Author name={n}/><span class="name">{n}</span>
                {gone.includes(n)&&<i class="spot red" role="img" aria-label={n+' is signed out'}/>}
                {limited(n)&&<small class="amber">limited</small>}
                {accounts[n]!==projectAccount(rooms.accounts,id,n)&&<small class="cyan">Once</small>}
                <button type="button" class="icon" aria-label={'Remove '+n} onClick={()=>pick(to.filter(x=>x!==n))}><X/></button></span>)}
              {(native||demo)&&<IconButton label="Choose recipients" action={()=>act({kind:'to'})}><Plus/></IconButton>}
              {!to.length&&<small>Private note</small>}</>}
          <span class="strip-tools push">
            {reviewed&&!routed&&<button class="choice" title="Model tier for this message. Click to change." onClick={()=>write({tier:TIERS[(TIERS.indexOf(tier)+1)%TIERS.length]},true)}>{tier[0].toUpperCase()+tier.slice(1)}</button>}
            {tokens>0&&<small title="Characters ÷ 4 for each request. An estimate, not what the agents report.">≈{count(tokens)}<span class="unit"> tokens</span></small>}
            <IconButton label="Send options" action={()=>act({kind:'options'})}><Settings2/></IconButton>
          </span>
        </div>
        <textarea ref={input} aria-label="Message" value={draft} rows="2" placeholder={options.length||demo?to.length?'Message · type @ to pick agents':'Private note · type @ to ask an agent':'Private note…'}
          onInput={e=>compose(e.target.value)} onKeyDown={e=>{
            if((e.ctrlKey||e.metaKey)&&e.key==='Enter'&&canSend&&!e.isComposing){
              e.preventDefault()
              if(reviewed)rooms.send(id,request,to)
              else if(!to.length)saveNote()
            }
          }}/>
        <div class="actions">
          <Attachments compact key={sid} rooms={rooms} id={id} value={draft} change={text=>write({draft:text,retryOf:null},true)}/>
          <IconButton label="Add context" action={()=>act({kind:'context'})}><Plus/></IconButton>
          <small class="hint push">{waiting?'Send is off until replies finish':(mac?'⌘':'Ctrl')+'+Enter to send'}</small>
          {demo&&to.length>0?<button disabled={!!jobs.length} class="primary" onClick={()=>act({kind:'sample'})}>Run sample<Play/></button>:
            <button class="primary" disabled={!canSend} title={waiting?'Replies are still coming. Stop them or wait.':''} onClick={()=>{
              if(reviewed){follow.current=true;rooms.send(id,request,to)}else saveNote()
            }}>{reviewed?'Review & send':'Save note'}<ArrowUp/></button>}
        </div>
      </div>
      {problem&&<p class="warning">{problem}</p>}
      {(wanted.length>0||extra.length>0||note||s.retryOf)&&<div class="tag-line line">
        {wanted.length>0&&<><small>Tag</small>{wanted.map(n=><button key={n} class="chip-button" aria-label={'Tag '+n} onClick={()=>{compose(draft.replace(/@\w*$/,'@'+tagName(n)+' '));requestAnimationFrame(()=>input.current?.focus())}}><Author name={n}/>{n}</button>)}</>}
        {extra.map(n=><button key={n} class="quiet cyan" onClick={()=>pick([...to,n])}>Add {n}?</button>)}
        {note&&<small>Now to {note.to.join(' · ')} · <button class="quiet" onClick={()=>pick(note.from)}>Undo</button></small>}
        {s.retryOf&&<small>Review and send to retry in this comparison. Editing the question starts a separate turn.</small>}
      </div>}
    </div>
    {modal==='options'&&<Sheet title="Send options" close={close} kind="workspace-sheet">
      {to.length>1&&<p>Each reviewer starts with this draft and no prior chat.</p>}
      {native&&to.length>1&&!!judges.length&&(tier==='quick'?<p>Combined review is not offered on Quick. Pick Standard or Deep to turn it on.</p>:<div class="judge-choice">
        <label>Combined review<select aria-label="Automatic judge" value={judge} onChange={e=>write({judge:e.target.value},true)}>
          <option value="">Off</option>{judges.map(n=><option value={n}>{n}</option>)}
        </select></label>
        {judge&&<small>{judge} receives all answers in an extra request. Pauses at 80% usage.</small>}
      </div>)}
      {history&&<div class="continuity line"><label class="line"><input type="checkbox" checked={!s.fresh} onChange={e=>write({fresh:!e.target.checked},true)}/>Include recent {to[0]} turns</label>
        <button class="quiet push" onClick={()=>act({kind:'packet'})}>Preview · {size.toLocaleString()}</button></div>}
      {native&&<AccountPicker limited={limited} routed={routed} format={()=>act({kind:'format'})} configure={()=>act({kind:'accounts'})} data={rooms.accounts} id={id} to={to} choices={accounts}
        change={(name,pid)=>setOverride(prev=>({...prev,[name]:pid}))}/>}
      {!(native&&rooms.accounts?.profiles?.length&&to.length)&&<div class="line"><button class="quiet" onClick={()=>act({kind:'format'})}>Reply format</button></div>}
    </Sheet>}
    {modal==='packet'&&<Sheet title="Outgoing text" close={close}><p>Only complete exchanges with this {to[0]} profile in this chat can be included. At most two turns and 5,000 characters of history.</p><textarea readOnly rows="14" value={outgoing(request)}/></Sheet>}
    {modal==='to'&&<Recipients {...{options,to,close}} save={to=>{pick(to);close()}}/>}
    {modal==='format'&&<Sheet title="Reply format" close={close} kind="workspace-sheet">
      <p>Add format instructions to this draft. You can edit them before sending.</p>
      <div class="options">
        <button aria-label="Ask me a question" onClick={()=>insert(formats.question)}><MessageSquare/><span>Ask me a question<small>Get clickable choices from the agent</small></span></button>
        <button aria-label="Create an artifact" onClick={()=>insert(formats.artifact)}><FileText/><span>Create an artifact<small>Preview a text or code file and choose where to save it</small></span></button>
      </div>
    </Sheet>}
    {modal==='accounts'&&<Sheet title="Accounts" close={close} kind="workspace-sheet">
      {rooms.accountError&&<p role="alert" class="warning">{rooms.accountError}</p>}
      <Accounts current={p} rooms={rooms}/>
    </Sheet>}
    {modal==='context'&&<Sheet title="Add to draft" close={close}>
      <div class="options">
        {(native||demo)&&<button onClick={()=>{close();plan()}}><Settings2/>Draft with a playbook<ArrowUpRight class="push"/></button>}
        {(b.decisions||[]).slice().reverse().map(item=><button onClick={()=>insert('Project decision\n'+item.text)}><Check/><span class="truncate">Decision · {item.text}</span></button>)}
        {b.ownerProfile&&<button onClick={()=>insert('Owner profile\n'+b.ownerProfile)}><FileText/>Owner profile</button>}
        {b.instructions&&<button onClick={()=>insert('Project instructions\n'+b.instructions)}><FileText/>Project instructions</button>}
        {context(s)&&<button onClick={()=>insert('Recent conversation\n'+fit(context(s)))}><Clock3/>Recent messages · {context(s).length.toLocaleString()} chars</button>}
        {parent&&context(parent)&&<button onClick={()=>insert('From '+parent.title+'\n'+fit(context(parent)))}><GitFork/>Parent messages</button>}
        {b.brief&&<button onClick={()=>insert('Brief\n'+b.brief)}><BookMarked/>Research brief</button>}
        <button onClick={()=>{close();go('notebook','brief')}}><NotebookPen/>Open notes<ArrowUpRight class="push"/></button>
      </div>
      <p>Recent context includes up to six messages. Private notes stay out. Review the draft before sending.</p>
    </Sheet>}
    {modal==='chat'&&<Sheet title="Chat options" close={close}><div class="options">
      <button onClick={()=>{close();prepare({workflow:'review',body:s.task?.goal||s.title,owner:to[0],parent:s.id})}}>Second opinion</button>
      <button onClick={()=>act({kind:'rename'})}><Pencil/>Rename chat</button>
      <button onClick={()=>{rooms.createChat(id,'New chat');close()}}><MessageSquare/>New chat</button>
      {native&&<button onClick={()=>{terminal(id);close()}}><SquareTerminal/>Terminal</button>}
      {demo&&<button disabled={!!jobs.length} onClick={()=>act({kind:'sample'})}><Play/>Simulate a review</button>}
      {children.map(c=><button key={c.id} onClick={()=>visit(id,c.id)}><CornerDownRight/>{c.title}</button>)}
    </div></Sheet>}
    {modal==='sample'&&<Sheet title="Try a sample review" close={close}>
      <p>Simulate {to.join(' and ')||'Claude and Codex'} answering “How should we test a risky assumption?” Your draft stays private. No agent will be contacted.</p>
      <div class="end"><button class="primary" onClick={()=>{close();rooms.simulate(id,sid,to)}}>Start simulation</button></div>
    </Sheet>}
    {modal==='message'&&<Sheet title="Message actions" close={close}><div class="options">
      {panel.m.status==='done'&&<button onClick={()=>{
        const recipient=options.find(n=>n!==panel.m.by)
        const objective=s.task?.goal||''
        rooms.createChat(id,'Independent review · '+s.title.slice(0,42),sid,objective,
          recipient?[recipient]:[])
        close()
      }}><Columns2/>Independent review · goal only</button>}
      {panel.m.route&&panel.m.status==='done'&&<button onClick={()=>act({kind:'rate',m:panel.m})}><Check/>Rate result</button>}
      {['failed','interrupted','cancelled'].includes(panel.m.status)&&<button onClick={()=>{
        const prompt=s.messages.find(m=>m.by==='You'&&m.batch===panel.m.batch)
        if(prompt)rooms.createChat(id,'Retry · '+s.title.slice(0,50),sid,prompt.text,[panel.m.by],panel.m.route)
        close()
      }}>Prepare retry in new chat</button>}
      <button onClick={()=>{navigator.clipboard?.writeText(panel.m.text);close()}}><Copy/>Copy reply</button>
      <button onClick={()=>choose(panel.m)}><Quote/>Quote in draft</button>
      <button onClick={()=>act({kind:'branch',m:panel.m})}><GitFork/>Branch from this message</button>
      <button onClick={()=>{rooms.change(id,{report:((b.report||'')+'\n\n'+panel.m.by+' · '+panel.m.text).trim()},true);go('notebook','report')}}><BookMarked/>Add to report</button>
    </div></Sheet>}
    {modal==='rate'&&<Sheet title="Rate result" close={close}>
      <p>Your rating is a local judgment. Count a success only after verifying current inputs and accepting the work with little or no correction.</p>
      {s.task?.path&&!panel.m.check?.digest&&<p class="warning">Check the diff and verify the saved result before marking it accepted.</p>}
      <div class="options">{[['accepted','Verified and accepted'],['rework','Incorrect or major rework'],[null,'Leave unrated']].map(([quality,text])=>
        <button disabled={quality==='accepted'&&s.task?.path&&!panel.m.check?.digest} onClick={()=>{
          const m=panel.m,key=m.batch+'-'+m.by,ratings={...b.ratings}
          if(quality)ratings[key]={...m.route,quality}
          else delete ratings[key]
          rooms.change(id,{...replaceSession(b,sid,c=>({...c,messages:c.messages.map(v=>v===m?{...v,quality}:v)})),ratings},true)
          close()
        }}>{text}{(panel.m.quality||null)===quality&&<Check/>}</button>)}</div>
    </Sheet>}
    {(modal==='branch'||modal==='rename')&&<FieldDialog title={modal==='branch'?'New branch':'Rename chat'}
      initial={modal==='branch'?'':s.title} label="Chat name" description={modal==='branch'?(panel.m?'Only this quote enters the draft.':'The new chat starts without inherited history.'):''}
      submit={modal==='branch'?'Create branch':'Save'} close={close} save={title=>{
        if(modal==='branch')rooms.createChat(id,title,sid,panel.m?quote(panel.m):'')
        else write({title},true)
        close()
      }}/>}
    {modal==='compare'&&selected&&<Comparison group={selected} streams={rooms.streams} retry={!routed&&!jobs.length&&!draft&&native?m=>{
      setOverride({[m.by]:m.account||'system'})
      write({draft:selected.question,to:[m.by],fresh:true,retryOf:selected.batch},true)
      close()
      input.current?.focus()
    }:null} decision={s.decisions?.[selected.batch]} close={close} stop={stop} choose={choose} save={value=>{
      write({decisions:{...s.decisions,[selected.batch]:value},...(s.task?{task:{...s.task,decision:value,decidedAt:Date.now()}}:{})},true);close()
    }}/>}
  </section>
}
