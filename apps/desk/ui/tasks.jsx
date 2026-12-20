import {Attachments} from './attachments.jsx'
import {dailyDigest} from './board.mjs'
import {useState,useEffect,useLayoutEffect,useRef} from 'preact/hooks'
import {Plus,Folder,BookOpen,ChevronRight,ArrowUp,Square,Search,ChevronDown,Play,CheckCircle2,Clock} from 'lucide-react'
import {Elapsed,Sheet,IconButton} from './controls.jsx'
import {activity,count,projectAccount,tokens,used} from './accounts.mjs'
import {indicators,recent,running,sends,taskTier} from './sessions.mjs'
import {needs,explain,states,classify} from './model.mjs'
import {demo,native,post} from './rooms.jsx'
import {suggestPlan} from './dot.mjs'
import {runLabel,lastStep,group,sections,actionLabel,canApply,ordered,projectLabel,needsReview,runTitle} from './runs.mjs'

export const AGENTS=['Codex','Claude','Antigravity','Copilot']
const agents=AGENTS

export const today=()=>{
  const now=new Date()
  return new Date(+now-now.getTimezoneOffset()*60000).toISOString().slice(0,10)
}

export function queue(projects,books,runs=[]){
  const out=[]
  for(const p of projects){
    const b=books[p.id]||{}
    for(const r of runs)if(r.project===p.id&&needsReview(r))out.push({p,r,label:r.state==='failed'?'Failed':'Review',detail:runTitle(r)})
    if(needs(p))out.push({p,label:p.request&&!p.conflicts&&!p.error?'Approval':'Blocker',detail:explain(p)[0]})
    for(const s of recent(b)){
      if(s.unread)out.push({p,s,label:s.unreadFailure?'Failed':'Reply',detail:s.title})
      else if((s.route?.task==='review'||(s.task&&!s.task.done&&!s.task.replaced))&&s.draft&&s.to.length&&!running(s).length)out.push({p,s,label:'Draft',detail:s.title})
    }
    for(const n of b.notes||[])if(n.date&&n.date<=today()&&!n.done)out.push({p,n,label:'Due',detail:n.text})
  }
  const order=['Blocker','Failed','Approval','Review','Due','Reply','Draft']
  return out.sort((a,b)=>order.indexOf(a.label)-order.indexOf(b.label))
}


export function Growing({value,change,submit,label,placeholder=label,focus,disabled=false,inputRef}){
  const local=useRef(),ref=inputRef||local
  useLayoutEffect(()=>{
    const el=ref.current
    el.style.height='auto'
    el.style.height=el.scrollHeight+'px'
  },[value])
  return <textarea ref={ref} rows="1" aria-label={label} data-focus={focus||undefined} value={value} placeholder={placeholder}
    onInput={e=>change(e.target.value)} onKeyDown={e=>{
      if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing&&e.keyCode!==229){
        e.preventDefault()
        if(!e.repeat&&!disabled)submit()
      }
    }}/>
}
export function draft(rooms,id,name){
  return {id,name,value:rooms.books[id]?.[name]||'',change:value=>rooms.change(id,{[name]:value})}
}
export function profile(rooms,p,provider,account=projectAccount(rooms.accounts,p.id,provider)){
  return rooms.accounts?.profiles.find(a=>a.provider===provider&&a.id===account)
}
export function offline(rooms,p,provider,account){
  if(demo)return ''
  if(!native)return 'Open ArimaOps Desk to run tasks.'
  if(!p||p.kind==='research')return 'Choose a code project to start a task.'
  if(p.error)return p.error
  if(!rooms.providers.includes(provider))return provider+' is not installed.'
  if(rooms.accounts?.networkBlocked)return 'Network access is blocked. Open ArimaOps from Applications.'
  if(!rooms.accounts)return ''
  const a=profile(rooms,p,provider,account)
  if(a?.checking)return 'Checking '+provider+'…'
  if(a?.state==='signedIn')return ''
  return provider+({signedOut:' is signed out.',missing:' is not installed.',keyringBlocked:' needs access to your keyring.'}[a?.state]||' login needs checking.')
}
export function choiceFor(rooms,p){
  const saved=rooms.books[p.id]?.taskChoice
  return saved||{provider:agents.find(n=>!offline(rooms,p,n))||agents.find(n=>rooms.providers.includes(n))||'Codex',model:'',effort:''}
}

export function ModelChips({models,choice,change,account}){
  const {provider,model,effort}=choice
  const rows=account?.catalog||models[provider]||[],selected=rows.find(m=>m.id===model)
  const efforts=selected?.efforts||[]
  return <>
    <select aria-label="Model" title={selected?.label||model||'CLI default'} value={model} onChange={e=>change({...choice,model:e.target.value,effort:''})}>
      <option value="">CLI default</option>
      {account?.modelsLoading&&<option disabled>Loading models…</option>}
      {model&&!selected&&<option value={model}>{model}</option>}
      {rows.filter(m=>m.id).map(m=><option key={m.id} value={m.id}>{m.label}</option>)}
    </select>
    <select aria-label="Effort" value={effort} disabled={!efforts.length&&!effort} onChange={e=>change({...choice,effort:e.target.value})}>
      <option value="">{selected?.defaultEffort?'Default · '+selected.defaultEffort:'Effort'}</option>
      {effort&&!efforts.includes(effort)&&<option value={effort}>{effort}</option>}
      {efforts.map(v=><option key={v} value={v}>{v}</option>)}
    </select>
  </>
}
export function Chips({desk,p,choose,choice}){
  const {rooms,projects,models}=desk
  const saved=rooms.books[p.id]?.taskChoices||{},quick=taskTier(rooms.books[p.id]?.check)==='quick'
  const change=value=>rooms.change(p.id,{taskChoice:value,taskChoices:{...saved,[choice.provider]:choice,[value.provider]:value}},true)
  return <div class="chips">
    {choose?<select aria-label="Project" value={p.id} title={projectLabel(p)} onChange={e=>choose(e.target.value)}>
      {projects.filter(q=>q.kind!=='research'||q.id===p.id).map(q=><option key={q.id} value={q.id}>{projectLabel(q)}</option>)}
    </select>:<span class="truncate" title={projectLabel(p)}>{projectLabel(p)}</span>}
    <select aria-label="Agent" value={choice.provider} onChange={e=>change(saved[e.target.value]||{provider:e.target.value,model:'',effort:''})}>
      {agents.map(n=>{
        const a=profile(rooms,p,n)
        return <option value={n}>{n}{a?' · '+a.label:''}</option>
      })}
    </select>
    <ModelChips {...{choice,models,change}} account={profile(rooms,p,choice.provider)}/>
    {!choice.model&&!choice.effort&&<span title={quick?'A cheap model, because this project has a check to catch a miss.':'The agent\'s default model. A project check allows the cheaper Quick tier.'}>Auto · {quick?'Quick':'Standard'}</span>}
  </div>
}
export function Problem({desk,p,message}){
  return message?<div class="issue"><span role="status">{message}</span>
    {desk.rooms.accounts&&/signed out|login|keyring|installed/.test(message)&&<button class="quiet" onClick={()=>desk.accounts(p)}>{message.includes('signed out')?'Sign in':'Accounts'}</button>}</div>:null
}
export function Consent({desk}){
  const item=desk.consent
  return <Sheet title={'Let agents work in '+item.name+'?'} close={desk.cancel}>
    <p>They read files in this project and send what they need to their provider. Changes stay in a separate copy until you apply them.</p>
    <div class="end"><button class="quiet" data-focus onClick={desk.cancel}>Cancel</button><button class="primary" onClick={desk.allow}>Allow and start</button></div>
  </Sheet>
}

function TaskComposer({desk,p,choose}){
  const {rooms}=desk,slot=draft(rooms,p.id,'taskDraft'),key=p.id+'/taskDraft'
  const choice=choiceFor(rooms,p),message=offline(rooms,p,choice.provider)
  const busy=desk.waiting[key],limit=slot.value.length>16000
  const disabled=!!busy||!slot.value.trim()||limit||!!message
  function submit(){if(!disabled)desk.start(p,choice,slot,desk.route)}
  const copilot=choice.provider==='Copilot',suggest=!disabled&&!copilot&&suggestPlan(slot.value)
  return <div class="task-compose">
    <Growing label="What should we do?" value={slot.value} change={slot.change} {...{submit,disabled}}/>
    <div class="start-line"><Chips {...{desk,p,choose,choice}}/><Attachments key={p.id} rooms={rooms} id={p.id} value={slot.value} change={slot.change}/>
      <button class={'secondary plan-first'+(suggest?' suggested':'')} aria-label="Plan first" disabled={disabled||copilot} title={copilot?'Copilot can\'t plan. Choose Claude, Codex or Antigravity.':suggest?'Suggested: this asks to build several parts. One read-only planner call on the Deep tier splits it into up to five tasks.':'One read-only planner call on the Deep tier splits the request into up to five tasks.'}
        onClick={()=>desk.plan(p,choice,slot,desk.route)}>Plan first</button>
      <button class="primary" disabled={disabled} onClick={submit}>{busy?'Starting…':'Start'}<ArrowUp/></button></div>
    <Problem {...{desk,p,message}}/>
    {(limit||desk.errors[key])&&<p role="alert" class="amber">{limit?'Shorten the task to 16,000 characters.':desk.errors[key]}</p>}
    {desk.full&&!limit&&<small>Four tasks are working. This task will wait for a free slot.</small>}
  </div>
}

export function ProjectCheck({desk,p,r}){
  const {rooms}=desk,command=rooms.books[p.id]?.check||'',suggestion=r?.suggestedCheck||p.suggestedCheck
  const [editing,set]=useState(false),[text,type]=useState(command),input=useRef()
  useEffect(()=>{if(editing){input.current.focus();input.current.form.scrollIntoView({block:'nearest'})}},[editing])
  function save(value){
    rooms.change(p.id,{check:value.trim()},true)
    set(false)
    if(value.trim()&&r?.tree)desk.act('check',r)
  }
  return <div class="project-check">
    {editing?<form onSubmit={e=>{e.preventDefault();save(text)}}>
      <label>Project check<input ref={input} aria-label="Project check" value={text} onInput={e=>type(e.target.value)} placeholder="python3 -m unittest"/></label>
      <p>Runs in the private copy without network access after each turn. Only use commands you trust.</p>
      <div class="line">{suggestion&&<button type="button" class="quiet" onClick={()=>type(suggestion)}>Use {suggestion}</button>}
        <button type="button" class="quiet push" onClick={()=>set(false)}>Cancel</button><button class="secondary">{r?.tree?'Save and run':'Save check'}</button></div>
    </form>:<button class="quiet" aria-label="Edit project check" onClick={()=>{type(command);set(true)}}>
      Project check · <span class="truncate">{command||'Not set'}</span><ChevronDown/></button>}
    {!command&&!editing&&suggestion&&<button class="quiet cyan" onClick={()=>save(suggestion)}>{r?.tree?'Run':'Use'} {suggestion}</button>}
  </div>
}
export function Stop({desk,r}){
  const pending=desk.waiting[r.id]?.action==='stop'
  return <span class="stop-slot">{r.state==='working'&&!desk.cooling[r.id]&&<button class="secondary stop" title={'Stop '+r.goal} disabled={pending} onClick={()=>desk.act('stop',r)}><Square/>Stop</button>}</span>
}
export function RunRow({desk,r,dot,reply,review,inProject}){
  const p=desk.projects.find(p=>p.id===r.project)
  if(!p)return null
  const working=r.state==='working',step=lastStep(r),stuck=r.stuck,held=desk.cooling[r.id]
  const detail=working?(r.phase==='checking'?'Running the project check':step?.text||phaseText(r)):
    r.error||(r.planner?r.planned?.goal||'':r.files.length&&r.files.length+' file'+(r.files.length===1?'':'s')||r.turns.at(-1)?.reply||'')
  const open=()=>desk.visit(r)
  return <div class={'run-row'+(stuck?' stuck':'')} data-run={r.id}>
    <button class="run-summary" onClick={open} title={r.goal}>
      <strong class="truncate">{runTitle(r)}</strong>
      <span class="run-meta"><span class="truncate">{inProject?r.provider:projectLabel(p)+' · '+r.provider}</span>
        <span class={'truncate '+(r.state==='failed'?'red':group(r)==='Needs you'?'amber':working?'cyan':'')}>{runLabel(r,desk.byId)}</span>
        {working?<Elapsed at={r.turns.at(-1)?.at||r.created}/>:<time title={new Date(r.updated).toLocaleString()}>{age(r.updated)}</time>}</span>
      <span class="step-preview truncate">{detail}</span>
    </button>
    <div class="row-action">{working||held?<Stop {...{desk,r}}/>:r.state==='queued'?<button class="quiet" onClick={()=>desk.act('discard',r)}>Cancel</button>:<button class={canApply(r)?'secondary':'quiet'} onClick={open}>{actionLabel(r)}</button>}</div>
    {stuck&&<small class="amber">{r.provider} has {step.kind==='edit'?'made the same edit':'run the same command'} 4 times.</small>}
    {(dot||stuck)&&!held&&<div class="line row-extra">
      {dot&&canApply(r)&&<button class="quiet" onClick={()=>review(r)}>Apply</button>}
      <button class="quiet" onClick={()=>reply?reply(r):desk.visit(r,true)}>Reply</button>
    </div>}
    <Alternatives {...{desk,r,p}}/>
    {desk.errors[r.id]&&<small class="red">{desk.errors[r.id]}</small>}
  </div>
}
// The same request with another signed-in agent, when this one cannot run at all.
export function Alternatives({desk,r,p}){
  if(r.state!=='failed'||r.files.length||!/usage limit|not available|login required|unreachable|without an answer/i.test(r.error))return null
  const others=agents.filter(n=>n!==r.provider&&!offline(desk.rooms,p,n))
  const busy=desk.full||desk.waiting[p.id+'/retry_'+r.id]
  return !!others.length&&<div class="line row-extra">{others.map(n=><button key={n} class="quiet cyan" disabled={!!busy} onClick={()=>desk.retry(r,p,n,desk.route)}>Try with {n}</button>)}</div>
}
export const phaseText=r=>({preparing:'Preparing a copy',thinking:'Thinking',checking:'Running the check'})[r.phase]||'Working'
function age(at){
  const min=Math.max(0,Math.floor((Date.now()-at)/60000))
  return min<1?'Now':min<60?min+'m':min<1440?Math.floor(min/60)+'h':new Date(at).toLocaleDateString(undefined,{month:'short',day:'numeric'})
}
// On Home, the command center already shows runs that need you or are working, so only the rest is listed.
export function RunList({desk,p,skip=[]}){
  const [all,expand]=useState(false),[query,type]=useState(''),[search,show]=useState(false),finder=useRef()
  useEffect(()=>{if(search)finder.current.focus()},[search])
  const rows=desk.rows.filter(r=>!p||r.project===p.id)
  const list=ordered(rows.filter(r=>[r.goal,r.provider,desk.projects.find(q=>q.id===r.project)?.name].join(' ').toLowerCase().includes(query.toLowerCase()))
    .map(r=>desk.cooling[r.id]||r))
  return <div class="run-list">
    {rows.length>5&&<div class="task-search">{search?<label class="finder"><Search/><input ref={finder} aria-label="Search tasks" value={query} placeholder="Search all tasks" onInput={e=>type(e.target.value)} onKeyDown={e=>{if(e.key==='Escape'){type('');show(false)}}}/></label>:
      <IconButton label="Search tasks" action={()=>show(true)}><Search/></IconButton>}</div>}
    {!list.length&&<p class="no-tasks">{query?'No matching tasks.':'Your first task will appear here.'}</p>}
    {sections.filter(x=>!skip.includes(x)).map(section=>{
      const items=list.filter(r=>group(r)===section)
      const short=section==='Done'&&!all&&!query&&items.length>5
      return !!items.length&&<section key={section}><h2>{section} <small>{items.length}</small></h2>
        {(short?items.slice(0,5):items).map(item=><RunRow key={item.id} desk={desk} r={desk.byId[item.id]} inProject={!!p}/>)}
        {short&&<button class="quiet" onClick={()=>expand(true)}>Show all {items.length}</button>}</section>
    })}
  </div>
}
// One card per agent: sign-in state, the busiest saved usage window against the 80% reserve line, work running now, today's tokens.
function AgentCards({desk,current}){
  const {rooms,projects}=desk,now=Date.now(),midnight=new Date(now).setHours(0,0,0,0)
  const day=activity({...rooms.history,...rooms.books},'',(now-midnight)/864e5,now,desk.rows).rows
  const chats=projects.flatMap(q=>indicators(rooms.books[q.id]||{}).jobs)
  return <ul class="agent-cards" aria-label="Agents">{agents.map(name=>{
    const a=rooms.accounts?.profiles.find(x=>x.provider===name&&x.id===projectAccount(rooms.accounts,current?.id,name))
    const state=loginState(rooms,name,a),ok=state==='Signed in'
    const limits=(name==='Copilot'&&a?.id==='system'&&rooms.accounts?.copilot?.limits)||a?.limits
    const pct=ok?used(limits,now):null
    const busy=desk.rows.filter(r=>r.state==='working'&&r.provider===name).length+chats.filter(j=>j.by===name).length
    const mine=day.filter(r=>r.by===name),measured=mine.filter(r=>r.usage)
    const spent=mine.reduce((n,r)=>n+tokens(r.usage),0)
    return <li class="agent-card" key={name} data-agent={name}>
      <strong><i class={'spot '+(ok?'green':'amber')}/>{name}</strong>
      {ok||!rooms.accounts||!current?<small>{state}</small>:<button class="quiet" onClick={()=>desk.accounts(current)}>{state==='Signed out'?'Sign in':state}</button>}
      <UsageBar name={name} pct={pct}/>
      <small>{pct==null?'usage unknown':Math.round(pct)+'% used'+(pct>=80?' · held for reserve':'')}</small>
      <small class={busy?'cyan':''}>{busy?busy+' running':'idle'}</small>
      <small>{!mine.length?'0 today':measured.length?(measured.length<mine.length?'≈':'')+count(spent)+' tokens today':mine.length+' request'+(mine.length===1?'':'s')+' today'}</small>
    </li>
  })}</ul>
}
export function UsageBar({name,pct}){
  return <div class="usage-bar" role="img" aria-label={pct==null?name+' usage unknown':name+' '+Math.round(pct)+'% used, reserve starts at 80%'}>
    {pct!=null&&<span class={pct>=80?'hot':''} style={{width:Math.min(100,pct)+'%'}}/>}<i class="mark"/></div>
}
// The busiest open usage window of the agent account this project uses; null when signed out or never read.
export function agentUsage(rooms,p,name,now=Date.now()){
  const a=profile(rooms,p,name),limits=(name==='Copilot'&&a?.id==='system'&&rooms.accounts?.copilot?.limits)||a?.limits
  return a?.state==='signedIn'?used(limits,now):null
}
function Panel({title,n,children}){
  return <section class="cc-panel" aria-label={title}><div class="line"><h2>{title}</h2>{n!=null&&<small class="mono">{n}</small>}</div>{children}</section>
}

export function Home({desk,p,selected,choose,inspect,add,open,takeover,waiting=[],dispatch,visit,inbox}){
  const {projects,rooms}=desk
  const code=projects.filter(q=>q.kind!=='research')
  const current=p||code.find(q=>q.id===selected)||code[0]
  const first=!current&&native
  const digest=!p?dailyDigest(projects,rooms.books,desk.rows):null
  const share=!p?sends(rooms.books,new Date().setHours(0,0,0,0)):null
  const working=!p?desk.rows.filter(r=>r.state==='working'):[]
  const queued=!p?desk.rows.filter(r=>r.state==='queued'):[]
  const replies=!p?projects.flatMap(q=>indicators(rooms.books[q.id]||{}).jobs.map(j=>({...j,p:q}))):[]
  const list=!p&&<section class="project-list cc-panel">
    <div class="line"><h2>Projects</h2>{(desk.desktop||demo)&&<button class="quiet push" onClick={()=>add()}><Plus/>Add project</button>}</div>
    {projects.map(q=>{
      const [label,color]=q.failed&&!needs(q)?['Review failed','red']:q.running&&!needs(q)?['Reviewing','green']:states[classify(q)]
      return <div class="project-item" key={q.id}>
        <button class="mission-name" onClick={()=>open(q)}>{q.kind==='research'?<BookOpen/>:<Folder/>}<span class="truncate"><strong>{projectLabel(q)}</strong><small class="truncate">{[q.mission,q.branch,q.owner].filter(Boolean).join(' · ')}</small></span></button>
        <button class="detail" aria-label={'Inspect '+projectLabel(q)} onClick={()=>inspect(q)}><span class={'state '+color}>{label}</span><ChevronRight/></button>
      </div>
    })}
  </section>
  return <section class={'inner work-home'+(!p?' cc':'')}>
    {first?<div class="first-run">
      <h1>What would you like to build?</h1>
      <div class="line"><button class="primary" onClick={()=>add()}>Create project</button><button class="secondary" onClick={()=>post('open-project',projects[0].id)}>Open a folder</button></div>
      <ul class="agent-logins" aria-label="Agent sign-in">{agents.map(name=>{
        const state=loginState(rooms,name)
        return <li key={name}><i class={'spot '+(state==='Signed in'?'green':'amber')}/>{name}<small>{state}</small></li>
      })}</ul>
      {rooms.accounts&&<button class="quiet manage-logins" onClick={()=>desk.accounts(projects[0])}>Manage accounts</button>}
    </div>:<>
      {!p&&<header class="cc-head"><h1>Command center</h1><time>{new Date().toLocaleDateString(undefined,{weekday:'short',day:'numeric',month:'short'})}</time></header>}
      {!p&&<AgentCards desk={desk} current={current}/>}
      {current&&(native||demo)&&<TaskComposer desk={desk} p={current} choose={!p?choose:null}/>}
      {!p&&<div class="cc-grid">
        <Panel title="Needs you" n={waiting.length}>
          {waiting.slice(0,6).map((item,i)=>item.r?<RunRow key={item.r.id} desk={desk} r={item.r}/>:<button class="event" key={i} onClick={()=>dispatch(item)}>
            <strong>{item.p.name}<small class={['Blocker','Failed'].includes(item.label)?'amber':'cyan'}>{item.label}</small></strong>
            <span class="truncate">{item.detail}</span></button>)}
          {!waiting.length&&<p class="daily-empty">Nothing waiting. Reviews, failed replies and approvals appear here.</p>}
          {waiting.length>6&&<button class="quiet" onClick={inbox}>Show all {waiting.length}</button>}
        </Panel>
        <Panel title="Running" n={working.length+replies.length}>
          {working.map(r=><RunRow key={r.id} desk={desk} r={r}/>)}
          {replies.map((j,i)=><button class="event" key={j.session+j.batch+j.by+i} onClick={()=>visit(j.p.id,j.session)}>
            <strong>{j.p.name}<small class="cyan">Reply</small><Elapsed at={j.at}/></strong>
            <span class="truncate">{j.by} · {j.title}</span></button>)}
          {!!queued.length&&<><h3>Waiting <small class="mono">{queued.length}</small></h3>{queued.map(r=><RunRow key={r.id} desk={desk} r={r}/>)}</>}
          {!working.length&&!replies.length&&!queued.length&&<p class="daily-empty">Nothing running.</p>}
        </Panel>
        {digest&&(digest.yesterdayDone.length>0||digest.todayPending.length>0||projects.length>0)&&<section class="daily-brief" aria-label="Today">
          <div class="daily-brief-head">
            <div>
              <h2>Today</h2>
              <p class="daily-brief-sub">{share.total?share.quick+' of '+share.total+' sends were Quick.':'No chat sends yet today.'} Yesterday completed and today pending across all projects.</p>
            </div>
            {digest.nextPending&&takeover&&<button class="secondary" onClick={()=>takeover(digest.nextPending)}>
              <Play/> Prepare next pending
            </button>}
          </div>
          <div class="daily-brief-grid">
            <div class="daily-col">
              <div class="daily-col-head"><CheckCircle2/><strong>Yesterday completed</strong><span class="mono">{digest.yesterdayDone.length}</span></div>
              {!digest.yesterdayDone.length?<p class="daily-empty">Nothing completed yesterday.</p>:<ul>
                {digest.yesterdayDone.slice(0,5).map(item=><li key={item.kind+item.id}>
                  <span class="truncate"><strong>{item.projectName}</strong> · {item.title}</span>
                  {item.provider&&<small class="mono">{item.provider}</small>}
                </li>)}
              </ul>}
            </div>
            <div class="daily-col">
              <div class="daily-col-head"><Clock/><strong>Today pending</strong><span class="mono">{digest.todayPending.length}</span></div>
              {!digest.todayPending.length?<p class="daily-empty">All caught up for today.</p>:<ul>
                {digest.todayPending.slice(0,6).map(item=><li key={item.kind+item.id}>
                  <span class="truncate"><strong>{item.projectName}</strong> · {item.title}</span>
                  <small class={'prio-tag'+(item.state==='in_progress'?' prio-active':'')}>{item.state==='in_progress'?'active':item.state}</small>
                </li>)}
              </ul>}
            </div>
          </div>
        </section>}
        {list}
      </div>}
      {p&&<ProjectCheck desk={desk} p={p}/>}
      {(native||demo)&&<RunList desk={desk} p={p} skip={p?[]:['Needs you','Working','Waiting']}/>}</>}
    {first&&list}
  </section>
}
function loginState(rooms,name,a=rooms.accounts?.profiles.find(a=>a.provider===name&&a.id==='system')){
  if(a?.checking)return 'Checking…'
  return ({signedIn:'Signed in',signedOut:'Signed out',missing:'Not installed',keyringBlocked:'Keyring unavailable'})[a?.state]||(rooms.providers.includes(name)?'Not checked':'Not installed')
}
