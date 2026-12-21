import {Attachments} from './attachments.jsx'
import {demo,post} from './rooms.jsx'
import {useState,useEffect,useLayoutEffect,useRef} from 'preact/hooks'
import {memo} from 'preact/compat'
import {ArrowLeft,ArrowDown,ArrowUp,Check,ExternalLink,Minus,X} from 'lucide-react'
import {Sheet,Elapsed} from './controls.jsx'
import {Markdown} from './markdown.jsx'
import {Alternatives,draft,Growing,Stop,ModelChips,offline,profile,Problem,phaseText,ProjectCheck} from './tasks.jsx'
import {runLabel,canApply,projectLabel,lastStep,runTitle,planReady,pages} from './runs.mjs'
import {PlanSheet,useBoardCopy} from './plan.jsx'
import {endQuestion} from './replies.mjs'

function Pages({r,p}){
  const list=pages(r)
  if(!list.length||demo)return null
  return <div class="line"><span>Preview</span>{list.map(f=><button key={f} class="secondary" onClick={()=>post('page-preview',p.id,{run:r.id,file:f})}><ExternalLink/>{f}</button>)}</div>
}
// A reply may end with an A2UI choice. Only the latest turn can answer it, and a choice drafts the reply.
function Reply({text,answer}){
  const {text:prose,question}=endQuestion(text)
  return <>{prose&&<Markdown text={prose}/>}
    {question&&<div class="agent-question">
      <strong>{question.label}</strong>
      <div class="line">{question.options.map(o=><button key={o.value} class="secondary" disabled={!answer}
        onClick={()=>answer(question.label+'\nAnswer · '+o.label)}>{o.label}</button>)}</div>
      <small>{answer?'Choose to draft a reply, or type your own answer.':'Answered in a later turn.'}</small>
    </div>}</>
}
function Timeline({r,answer}){
  const [shown,set]=useState({})
  // A read plan shows as its goal; the sheet holds the rest. An unreadable reply stays visible.
  const planned=r.planner&&r.planned
  return <ol class="timeline">{r.turns.map((turn,i)=>{
    const active=r.state==='working'&&i===r.turns.length-1&&!turn.finished
    const steps=r.steps.filter(s=>s.turn===i&&!(s.kind==='message'&&(s.text===turn.reply||planned&&s.text.includes('"cards"'))))
    const short=!active&&steps.length>3&&!shown[i]
    return <li key={i}>
      <div class="instruction">{turn.text}</div>
      {short&&<button class="quiet" onClick={()=>set({...shown,[i]:true})}>Show all {steps.length} steps</button>}
      {(short?steps.slice(-3):steps).map(s=>{
        const stopped=s.ok===null&&!active
        // A heredoc command can carry a whole file; show its first line until asked.
        const [head,...more]=s.text.split('\n'),open=shown['s'+s.id]||!more.length
        const limit=s.kind==='message'&&/usage limit|hit your .{0,20}limit|rate limit|quota/i.test(s.text)
        return <div key={s.id} class={'step '+(s.ok===false?'red':limit?'amber':'')}>
          {s.kind==='message'?<i class={'spot '+(limit?'amber':'muted')}/>:s.ok===true?<Check/>:s.ok===false?<X/>:stopped?<Minus/>:<i class="spot cyan"/>}
          <span>{open?s.text:head}{!open&&<button class="quiet step-more" onClick={()=>set({...shown,['s'+s.id]:true})}>+{more.length} lines</button>}{stopped?' · Stopped':s.ok===false?' · Failed':''}</span>
        </div>
      })}
      {turn.actualModel&&<small>Answered by {turn.actualModel}</small>}
      {turn.reply&&(planned?<p>Plan · {r.planned.goal}</p>:<Reply text={turn.reply} answer={i===r.turns.length-1&&!active?answer:null}/>)}
      {turn.outcome==='stopped'&&i<r.turns.length-1&&<small>Stopped</small>}
    </li>
  })}</ol>
}

export function CheckResult({check}){
  if(!check)return <p class="check-result">No check run</p>
  return <details class="check-result" open={check.ok!==true}>
    <summary><strong class={check.ok?'green':'amber'}>{check.ok?'Check passed':check.ok===false?'Check failed':'Check could not run'}</strong> · <code>{check.command}</code></summary>
    <pre tabIndex="0">{check.output||'No output'}</pre>
  </details>
}

const Patch=memo(function Patch({data}){
  if(data==null)return <p>Diff unavailable for this file.</p>
  if(/^GIT binary patch$/m.test(data))return <p>Binary file · No text preview</p>
  const start=data.search(/^@@/m)
  if(start<0)return <p>No text changes. Only the name or mode changed.</p>
  return <pre class="patch" tabIndex="0">{data.slice(start).trimEnd().split('\n').map((line,i)=>
    <span key={i} class={line.startsWith('@@')?'hunk':line.startsWith('+')?'insert':line.startsWith('-')?'remove':''}>{line+'\n'}</span>)}</pre>
})
export const ChangeReview=memo(function ChangeReview({files,diff,compact=false}){
  const parts=diff?.diff.split(/(?=^diff --git )/m)
  return <section class="changes">
    <h2>Changes <small>{files.length}</small></h2>
    {diff?.truncated&&<p class="warning">Diff truncated at 400 KB. Applying includes all files, even changes outside this preview.</p>}
    {files.map((f,i)=><details key={f.path} open={!compact&&i===0}>
      <summary><span>{f.path}</span> <small>{f.change}</small> <code class="green">+{f.added}</code> <code class="red">−{f.removed}</code></summary>
      {diff?<Patch data={parts[i]}/>:<p>Loading changes…</p>}
    </details>)}
  </section>
})
export function Excluded({r}){
  return r.leftOut?.length?<div class="warning">Not included: {r.leftOut.join(', ')}<br/>Safety rules exclude protected files and caches from the result.</div>:null
}
export function useDiff(desk,r){
  const diff=desk.diffs[r?.id]
  useEffect(()=>{
    if(r&&r.state!=='working'&&r.files.length&&!diff)desk.act('diff',r)
  },[r?.id,r?.tree,r?.state])
  return diff
}
export function TaskPage({desk,p,r,back,focusReply}){
  const {rooms,waiting,errors,act}=desk
  const working=r.state==='working',applied=r.state==='applied',failed=r.check?.ok===false
  const pending=waiting[r.id],err=errors[r.id],diff=useDiff(desk,r)
  const slot=draft(rooms,p.id,'reply_'+r.id)
  const [discard,set]=useState(false),[override,choose]=useState(null)
  const [commit,prepareCommit]=useState(null)
  const [selection,select]=useState(null)
  const skipping=selection?.rev===r.rev?selection.paths:null
  const scroll=useRef(),follow=useRef(r.state==='working'),input=useRef(),[jump,show]=useState(false)
  const evaluates=/\b(eval(uat(e|ion))?|benchmark|score)\b/i.test(r.goal)||r.files.some(f=>/(^|[/_.-])(eval|benchmark|holdout)([_.-]|$)/i.test(f.path))
  const sameAuthor=evaluates&&desk.rows.some(other=>other.project===r.project&&other.provider===r.provider&&
    (other.id===r.id||other.state==='applied')&&other.files.some(f=>/(^|[/_.-])(simulator|generate|generator)([_.\/-]|$)/i.test(f.path)))
  const offlineText=offline(rooms,p,r.provider,r.account)
  const disabled=!!pending&&pending.action!=='diff'||!!offlineText||!slot.value.trim()||slot.value.length>16000||!working&&desk.full
  const choice=override||{model:r.model,effort:r.effort,provider:r.provider}
  const stop=waiting[r.id]?.action==='stop'
  function reply(){
    if(disabled)return
    act('reply',r,slot,override?{model:choice.model,effort:choice.effort}:{})
    follow.current=true
  }
  function bottom(){const el=scroll.current;el.scrollTop=el.scrollHeight;follow.current=true;show(false)}
  useLayoutEffect(()=>{
    if(follow.current)bottom()
    else show(true)
  },[r.rev,diff])
  useEffect(()=>{if(focusReply)input.current?.focus()},[])
  const [planOpen,openPlan]=useState(true)
  useBoardCopy(desk,p,r)
  // A one-task plan with no new check to approve skips the sheet, but still runs from its card so the worker gets the decisions.
  const one=planReady(r)&&!r.planned.questions.length&&!r.planned.looks?.length&&r.planned.cards.length===1&&(!r.planned.check||r.planned.check===(rooms.books[p.id]?.check||''))
  useEffect(()=>{if(one)desk.act('plan',r,null,{plan:r.planned,useCheck:false})},[one])
  const replan=()=>desk.plan(p,{provider:r.provider},{id:p.id,name:'plan_'+r.id,value:r.goal},desk.route,r)
  const continues=!!r.plan&&desk.rows.some(x=>x.state==='queued'&&x.after?.includes(r.id))
  if(r.state==='queued')return <section class="task-page">
    <header class="task-head task-width">
      <button class="quiet" onClick={back}><ArrowLeft/>Back to tasks</button>
      <h1 title={r.goal}>{runTitle(r)}</h1>
      <div class="task-status"><strong role="status" class="cyan">{runLabel(r,desk.byId)}</strong><span>{r.provider} · {profile(rooms,p,r.provider,r.account)?.label||r.account}</span></div>
    </header>
    <div class="task-scroll task-width"><p>{r.goal}</p><p>This task starts by itself when it can. Cancelling removes it.</p>
      <div class="line"><button class="secondary" disabled={!!pending} onClick={()=>act('discard',r)}>Cancel task</button></div></div>
  </section>
  const last=r.turns.at(-1)
  const elapsed=Math.max(0,Math.round(((last.finished||r.updated)-last.at)/1000))
  return <section class="task-page">
    <header class="task-head task-width">
      <button class="quiet" onClick={back}><ArrowLeft/>Back to tasks</button>
      <Stop {...{desk,r}}/>
      <h1 title={r.goal}>{runTitle(r)}</h1>
      <div class="task-status"><strong role="status" class={working?'cyan':r.state==='failed'?'red':applied&&!failed?'green':'amber'}>{stop?'Stopping…':working?phaseText(r):applied?'Applied to '+projectLabel(p)+(failed?' · check failed':''):runLabel(r,desk.byId)}</strong>
        <span>{r.provider} · {profile(rooms,p,r.provider,r.account)?.label||r.account} · {r.model||'CLI default'}{r.effort&&' · '+r.effort}</span>
        {working?<Elapsed at={last.finished?r.updated:last.at}/>:<time>{Math.floor(elapsed/60)}:{String(elapsed%60).padStart(2,'0')}</time>}
      </div>
    </header>
    <div class="task-scroll" tabIndex="0" ref={scroll} onScroll={e=>{
      const el=e.currentTarget
      follow.current=el.scrollHeight-el.clientHeight-el.scrollTop<48
      if(follow.current)show(false)
    }}>
      <div class="task-width">
        <Timeline r={r} answer={t=>{slot.change(t);input.current?.focus()}}/>
        {r.stuck&&<p class="warning">{r.provider} has {lastStep(r).kind==='edit'?'made the same edit':'run the same command'} 4 times.</p>}
        {!working&&<>
          {r.error&&<p class="warning" role="alert">{r.error}</p>}
          {r.planner&&r.state==='failed'&&<div class="line"><button class="primary" disabled={!!desk.waiting[p.id+'/plan_'+r.id]} onClick={replan}>Retry</button></div>}
          {planReady(r)&&!one&&<div class="line"><button class="primary" onClick={()=>openPlan(true)}>Review plan</button></div>}
          {!!r.workers?.length&&<section class="changes"><h2>Plan tasks <small>{r.workers.length}</small></h2>
            {r.workers.map(id=>desk.byId[id]).filter(Boolean).map(x=><button key={x.id} class="quiet line" onClick={()=>desk.visit(x)}><span class="truncate">{runTitle(x)}</span><small>{runLabel(x,desk.byId)}</small></button>)}</section>}
          {!!r.outOfScope?.length&&!applied&&<p class="warning" role="alert">Changed outside this task's files: {r.outOfScope.join(', ')}. Check these before applying.</p>}
          <Alternatives {...{desk,r,p}}/>
          {r.state==='interrupted'&&<p>Interrupted when ArimaOps closed. Reply to continue in this copy.</p>}
          <Excluded r={r}/>
          {!!r.skipped?.length&&<p class="warning">Left in the private copy · {r.skipped.join(', ')}. A follow-up can include these files again.</p>}
          {!!r.files.length&&<ChangeReview files={r.files} diff={diff}/>}
          <Pages r={r} p={p}/>
          {sameAuthor&&<p class="warning">{r.provider} also changed a simulator or generator in this project. Check whether the evaluation uses independent data before citing the score.</p>}
          <CheckResult check={r.check}/>
          <div class="line check-tools"><ProjectCheck desk={desk} p={p} r={applied?null:r}/>
            {!applied&&r.tree&&rooms.books[p.id]?.check&&<button class="quiet" disabled={!!pending||desk.full} onClick={()=>act('check',r)}>Run check</button>}</div>
        </>}
      </div>
    </div>
    <footer class="task-footer task-width">
      {jump&&<button class="latest secondary" onClick={bottom}><ArrowDown/>Latest</button>}
      {err&&<div class="warning" role="alert">{err}{!diff&&!!r.files.length&&<button class="quiet" onClick={()=>act('diff',r)}>Retry diff</button>}</div>}
      {!working&&<div class="line task-buttons">
        {canApply(r)&&<button class={failed||r.state!=='review'?'secondary':'primary'} disabled={!diff||!!pending||!!p.error||desk.stale} onClick={()=>act('apply',r)}>
          {pending?.action==='apply'?'Applying…':failed?'Apply anyway · Check failed':continues?'Apply and continue':'Apply to project'}</button>}
        {canApply(r)&&r.files.length>1&&!demo&&<button class="secondary" disabled={!diff||!!pending||!!p.error||desk.stale}
          onClick={()=>select({rev:r.rev,paths:[]})}>Choose files</button>}
        {failed&&!applied&&<button class="primary" onClick={()=>{
          if(!/^fix the check/i.test(slot.value))slot.change('Fix the check'+(slot.value?'\n'+slot.value:''))
          input.current.focus()
        }}>Fix the check</button>}
        {applied&&r.canUndo&&<><button class="secondary" disabled={!!pending||desk.stale||!!p.error} onClick={()=>act('undo',r)}>Undo</button><small>Continuing removes Undo.</small></>}
        {applied&&r.canUndo&&r.canCommit&&!demo&&<button class="secondary" disabled={!!pending||desk.stale||!!p.error} onClick={()=>prepareCommit({rev:r.rev,message:''})}>Commit…</button>}
        {applied&&r.commit&&<small>Committed · {r.commit.slice(0,10)}</small>}
        <button class="quiet push" disabled={!!pending} onClick={()=>set(r.rev)}>Discard</button>
      </div>}
      {r.state==='failed'&&<div class="chips"><ModelChips models={desk.models} choice={choice} change={choose} account={profile(rooms,p,r.provider,r.account)}/></div>}
      <div class="reply-line">
        <Attachments compact key={r.id} rooms={rooms} id={p.id} value={slot.value} change={slot.change}/>
        <Growing label="Ask for changes…" value={slot.value} change={slot.change} submit={reply} disabled={disabled} inputRef={input}/>
        <button class={['failed','stopped','interrupted'].includes(r.state)?'primary':'secondary'} disabled={disabled} onClick={reply}>{working?'Reply':['failed','stopped','interrupted'].includes(r.state)?'Continue':'Reply'}<ArrowUp/></button>
      </div>
      <Problem desk={desk} p={p} message={offlineText}/>
      {pending?.action==='reply'&&<p role="status">{working?'Changing direction…':'Sending…'}</p>}
      {slot.value.length>16000&&<small class="amber">Shorten the reply to 16,000 characters.</small>}
      {!working&&desk.full&&<small>Four tasks are working. Wait for one to finish.</small>}
    </footer>
    {commit?.rev===r.rev&&<Sheet title="Commit applied files?" close={()=>prepareCommit(null)}>
      <p>Create a local, unsigned Git commit in {projectLabel(p)} with your Git identity. No push. This ends Undo. For signed commits or hooks, use Git directly.</p>
      <p>Requires a clean starting tree, no staged changes and the exact applied files.</p>
      <ul>{r.files.map(f=><li key={f.path}>{f.path}</li>)}</ul>
      <label>Commit message<input data-focus value={commit.message} maxLength={160} onInput={e=>prepareCommit({...commit,message:e.target.value})}/></label>
      <div class="end"><button class="quiet" onClick={()=>prepareCommit(null)}>Cancel</button>
        <button class="primary" disabled={!commit.message.trim()||!!pending||desk.stale||!!p.error}
          onClick={()=>{prepareCommit(null);act('commit',r,null,{message:commit.message.trim()})}}>Create local commit</button></div>
    </Sheet>}
    {skipping&&<Sheet title="Choose files to apply" close={()=>select(null)}>
      <p>Uncheck conflicting files to leave them in the private copy. Any previous check covered the full copy. The selection is unchecked.</p>
      {failed&&<p class="warning">The full check failed.</p>}
      {err&&<p class="warning">{err}</p>}
      {r.files.map(({path,change})=><label key={path} class="line">
        <input type="checkbox" checked={!skipping.includes(path)} onChange={e=>select({rev:r.rev,paths:e.target.checked?skipping.filter(n=>n!==path):[...skipping,path]})}/>
        <span style="overflow-wrap:anywhere">{path} · {change}</span></label>)}
      <div class="end"><button class="quiet" onClick={()=>select(null)}>Cancel</button>
        <button class="primary" disabled={!skipping.length||skipping.length===r.files.length||!!pending||!!p.error||desk.stale}
          onClick={()=>{select(null);act('apply',r,null,{skip:skipping})}}>Apply selected · {r.files.length-skipping.length}</button></div>
    </Sheet>}
    {planOpen&&planReady(r)&&!one&&<PlanSheet desk={desk} p={p} r={r} close={()=>openPlan(false)}/>}
    {discard===r.rev&&<Sheet title="Discard this task?" close={()=>set(false)}><p>Remove this task, its private copy and any unsent replies. Applied changes stay in the project.</p>
      <div class="end"><button data-focus class="quiet" onClick={()=>set(false)}>Cancel</button>
        <button class="secondary" disabled={working||!!pending} onClick={()=>{set(false);act('discard',r)}}>Discard task</button></div></Sheet>}
  </section>
}
