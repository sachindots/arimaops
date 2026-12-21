import {useState,useEffect} from 'preact/hooks'
import {Sheet} from './controls.jsx'
import {AGENTS,UsageBar,agentUsage,choiceFor} from './tasks.jsx'
import {planGoals} from './board.mjs'
import {uid} from './sessions.mjs'
import {parseQuestion} from './replies.mjs'

// A planner question is text or an A2UI ChoicePicker; the strict chat parser decides whether buttons show.
const ask=q=>typeof q==='string'?{label:q,options:[]}:parseQuestion(JSON.stringify(q))||{label:String(q?.label||'Question'),options:[]}

const TIERS=[['quick','Quick'],['standard','Standard'],['deep','Deep']]
// Planner runs whose cards go to the Board once Rust has created their runs.
const toBoard=new Set()

// The planner's tasks start as one normal task with the original request: the plan was only one task, or the user chose so.
export function asOneTask(desk,p,r){
  desk.start(p,choiceFor(desk.rooms,p),{id:p.id,name:'plan_'+r.id,value:r.goal},desk.route,r)
}
export function useBoardCopy(desk,p,r){
  useEffect(()=>{
    if(!r.workers?.length||!toBoard.has(r.id))return
    toBoard.delete(r.id)
    desk.rooms.change(p.id,{board:planGoals(desk.rooms.get(p.id).board,r.planned.cards,r.workers,uid)},true)
  },[r.workers?.length])
}

export function PlanSheet({desk,p,r,close}){
  const {rooms}=desk,plan=r.planned,current=rooms.books[p.id]?.check||''
  const [cards,edit]=useState(()=>plan.cards.map(c=>({...c,owns:c.owns.join(', ')})))
  const [useCheck,choose]=useState(!current&&!!plan.check),[board,setBoard]=useState(false)
  const [answers,answer]=useState(()=>plan.questions.map(()=>''))
  const asks=plan.questions.map(ask),reply=(i,v)=>answer(answers.map((a,j)=>j===i?v:a))
  // Questions without tasks change the file layout, so the planner runs again. With tasks, answers join the decisions.
  const blocking=!!asks.length&&!plan.cards.length
  const looks=plan.looks||[],[look,pick]=useState(0),[design,setDesign]=useState(looks[0]?.brief||'')
  const busy=!!desk.waiting[r.id]||!!desk.waiting[p.id+'/plan_'+r.id],err=desk.errors[r.id]
  const set=(i,k,v)=>edit(cards.map((c,j)=>j===i?{...c,[k]:v}:c))
  const owns=c=>c.owns.split(',').map(x=>x.trim()).filter(Boolean)
  const ready=cards.every(c=>c.title.trim()&&c.brief.trim()&&owns(c).length)&&(!plan.looks?.length||!!design.trim())
  function run(){
    if(board)toBoard.add(r.id)
    const kept=looks.length?[{name:looks[look].name,brief:design}]:[]
    const decided=asks.map((q,i)=>answers[i].trim()&&(q.label+' → '+answers[i].trim()).slice(0,600)).filter(Boolean)
    desk.act('plan',r,null,{plan:{...plan,questions:[],decisions:[...plan.decisions,...decided],looks:kept,cards:cards.map(c=>({...c,owns:owns(c)}))},useCheck})
  }
  function replan(){
    const text=r.goal+'\n\nAnswers to your questions:\n'+asks.map((q,i)=>q.label+'\n'+(answers[i].trim()||'No preference.')).join('\n')
    desk.plan(p,{provider:r.provider},{id:p.id,name:'plan_'+r.id,value:text},desk.route,r)
    close()
  }
  const used=AGENTS.filter(n=>cards.some(c=>c.agent===n))
  return <Sheet title={'Plan · '+(plan.goal||r.goal).slice(0,80)} close={close} kind="plan-sheet">
    {!!asks.length&&<section aria-label="Questions">
      <p>{blocking?'The planner needs answers before it can split the work.':'Answer now, or skip a question and the planner\'s assumption stands.'}</p>
      {asks.map((q,i)=><div key={i} class="agent-question">
        <strong>{q.label}</strong>
        {!!q.options.length&&<div class="line">{q.options.map(o=><button key={o.value} class="secondary" aria-pressed={answers[i]===o.label}
          onClick={()=>reply(i,answers[i]===o.label?'':o.label)}>{o.label}</button>)}</div>}
        <input aria-label={'Answer · '+q.label} placeholder={q.options.length?'Or type your own answer':'Your answer'} maxLength={200} value={answers[i]} onInput={e=>reply(i,e.target.value)}/>
      </div>)}
    </section>}
    {!!plan.assumptions.length&&<><strong>Assumptions</strong><ul>{plan.assumptions.map((x,i)=><li key={i}>{x}</li>)}</ul></>}
    {!!plan.decisions.length&&<><strong>Decisions</strong><small> · every task gets these</small><ul>{plan.decisions.map((x,i)=><li key={i}>{x}</li>)}</ul></>}
    {!!looks.length&&!blocking&&<fieldset class="plan-looks"><legend>Look</legend><small>Every task builds this design.</small>
      <div class="looks">{looks.map((l,i)=><label key={i} class={'look'+(i===look?' on':'')}><input type="radio" name="look" checked={i===look} onChange={()=>{pick(i);setDesign(l.brief)}}/>{l.name}</label>)}</div>
      <textarea aria-label="Design brief" maxLength={800} value={design} onInput={e=>setDesign(e.target.value)}/>
    </fieldset>}
    {plan.check&&<p>Proposed check · <code>{plan.check}</code></p>}
    {plan.check&&!current&&<label class="line"><input type="checkbox" checked={useCheck} onChange={e=>choose(e.target.checked)}/>Use this check for the project</label>}
    {current&&<p>Project check stays · <code>{current}</code></p>}
    {cards.map((c,i)=><div class="plan-card" key={c.id}>
      <div class="line"><strong>{c.id}</strong>
        <input aria-label={'Task '+c.id+' title'} maxLength={80} value={c.title} onInput={e=>set(i,'title',e.target.value)}/>
        <select aria-label={'Task '+c.id+' agent'} value={c.agent} onChange={e=>set(i,'agent',e.target.value)}>{AGENTS.map(n=><option key={n} value={n}>{n}</option>)}</select>
        <select aria-label={'Task '+c.id+' tier'} value={c.tier} onChange={e=>set(i,'tier',e.target.value)}>{TIERS.map(([v,l])=><option key={v} value={v}>{l}</option>)}</select></div>
      <textarea aria-label={'Task '+c.id+' brief'} maxLength={4000} value={c.brief} onInput={e=>set(i,'brief',e.target.value)}/>
      <label>Changes only<input aria-label={'Task '+c.id+' changes'} value={c.owns} onInput={e=>set(i,'owns',e.target.value)}/></label>
      <small>{c.after.length?'Waits for '+c.after.join(', ')+' to be applied · ':''}Done when {c.acceptance}</small>
    </div>)}
    {!blocking&&<>
      <div class="plan-usage">{used.map(n=>{
        const pct=agentUsage(rooms,p,n),k=cards.filter(c=>c.agent===n).length
        return <div key={n}><UsageBar name={n} pct={pct}/><small>{n} · {pct==null?'usage unknown':Math.round(pct)+'%'} · +{k} run{k===1?'':'s'}</small></div>
      })}</div>
      <p>Usual: {cards.length} run{cards.length===1?'':'s'} after this planner call. Worst case: {cards.length*3} runs, because each task may retry once and then move up one tier.</p>
      <label class="line"><input type="checkbox" checked={board} onChange={e=>setBoard(e.target.checked)}/>Add to board</label>
    </>}
    {err&&<p class="warning" role="alert">{err}</p>}
    <div class="end"><button class="quiet" onClick={close}>Cancel</button>
      <button class="secondary" disabled={busy} onClick={()=>{asOneTask(desk,p,r);close()}}>Run as one task</button>
      {blocking?<button class="primary" disabled={busy} onClick={replan}>Re-plan with answers</button>:
        <button class="primary" disabled={busy||!ready} onClick={run}>{busy?'Starting…':'Run plan'}</button>}</div>
  </Sheet>
}
