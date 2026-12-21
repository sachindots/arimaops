import {endQuestion} from './replies.mjs'
export function seedRuns(seed){
  return reduceRuns({byId:{},gone:{},diffs:{},models:seed.models||{},allowed:{},names:{}},{...seed,type:'membership'})
}

export function reduceRuns(state,event){
  const {type,run}=event
  if(type==='models')return {...state,models:event.data}
  if(type==='membership'){
    const projects=event.projects.map(p=>p.id)
    const attached=([id,r])=>projects.includes(r.project)
    const byId=Object.fromEntries(Object.entries(state.byId).filter(attached))
    const diffs=Object.fromEntries(Object.entries(state.diffs).filter(([id])=>byId[id]))
    const allowed=Object.fromEntries(event.projects.map(p=>[p.id,p.agentsAllowed]))
    const names=Object.fromEntries(event.projects.map(p=>[p.id,p.name]))
    return (event.runs||[]).reduce((s,r)=>reduceRuns(s,{type:'run',run:r}),{...state,projects,byId,diffs,allowed,names})
  }
  if(type==='agents-allowed'&&state.projects.includes(event.id))return {...state,allowed:{...state.allowed,[event.id]:true}}
  if(type==='run-gone'){
    const byId={...state.byId},diffs={...state.diffs}
    delete byId[run]
    delete diffs[run]
    return {...state,byId,diffs,gone:{...state.gone,[run]:true}}
  }
  if(type==='run-diff'){
    const current=state.byId[run]
    if(!current||current.state==='working'||current.tree!==event.tree)return state
    return {...state,diffs:{...state.diffs,[run]:event}}
  }
  if(type!=='run'||!run?.id||state.gone[run.id]||!state.projects.includes(run.project)||!Number.isInteger(run.rev))return state
  const old=state.byId[run.id]
  if(old&&(old.project!==run.project||old.rev>=run.rev))return state
  const diffs={...state.diffs}
  if(run.state==='working'||old?.tree!==run.tree)delete diffs[run.id]
  return {...state,byId:{...state.byId,[run.id]:run},diffs}
}

export const canApply=r=>!!r?.files.length&&!!r.tree&&['review','failed','stopped','interrupted'].includes(r.state)
// A finished plan waits for the user until it runs; a plan run that changed files outside its card waits too.
export const planReady=r=>!!r.planner&&r.state==='answered'&&!!r.planned&&!r.workers?.length
// The latest reply ends with an A2UI question for the person.
export const asks=r=>['answered','review'].includes(r.state)&&!!endQuestion(r.turns?.at(-1)?.reply).question
export const needsReview=r=>['review','failed','interrupted'].includes(r.state)||asks(r)||planReady(r)||r.state==='stopped'&&r.files.length>0||['answered','applied'].includes(r.state)&&r.check?.ok===false&&r.canUndo!==false
export const group=r=>r.state==='working'?'Working':r.state==='queued'?'Waiting':needsReview(r)?'Needs you':'Done'
export const lastStep=r=>r.steps.at(-1)?.turn===r.turns.length-1?r.steps.at(-1):null

export function phase(r){
  if(r.phase==='checking')return 'Checking'
  if(r.phase==='preparing')return 'Preparing'
  const s=lastStep(r)
  if(s?.kind==='edit')return 'Editing '+s.text.replace(/^Edited /,'').split('/').at(-1)
  if(s?.kind==='command')return /test|pytest|unittest|jest|vitest/i.test(s.text)?'Running tests':'Running a command'
  return s?.kind==='search'?'Searching':'Thinking'
}
// "Codex is at 84% of a usage window…" becomes "Held · Codex at 84%"; any other reason is shown as saved.
const heldLabel=why=>{const m=why.match(/^(\w+) is at (\d+)%/);return 'Held · '+(m?m[1]+' at '+m[2]+'%':why)}
export function runLabel(r,byId){
  if(r.state==='queued'){
    const open=(r.after||[]).filter(id=>!byId||byId[id]?.state!=='applied').length
    return open?'Waiting for '+open+' to be applied':r.held?heldLabel(r.held):'Queued · 4 tasks working'
  }
  if(r.state==='working')return phase(r)
  if(r.state==='stopped')return 'Stopped. '+(r.files.length?r.files.length+' file'+(r.files.length===1?'':'s')+' kept. ':'')+'Nothing was applied.'
  if(planReady(r))return r.planned.questions?.length?'Plan has questions':'Plan ready · '+r.planned.cards.length+' task'+(r.planned.cards.length===1?'':'s')
  if(r.planner&&r.workers?.length)return 'Plan started · '+r.workers.length+' task'+(r.workers.length===1?'':'s')
  if(asks(r))return 'Has a question'
  if(r.check?.ok===false&&['answered','review'].includes(r.state))return 'Check failed'
  if(r.outOfScope?.length&&r.state==='review')return 'Out of scope · '+r.outOfScope.length+' file'+(r.outOfScope.length===1?'':'s')
  if(r.check?.ok===false&&r.state==='applied')return 'Applied · check failed'
  return {review:'Needs review',answered:'Answered',applied:'Applied',failed:'Failed',interrupted:'Interrupted'}[r.state]
}
// The first sentence of the prompt, so rows stay short and tell tasks apart.
export const runTitle=r=>{if(r.title)return r.title;const line=r.goal.trim().split('\n')[0],end=line.search(/[.!?](\s|$)/);const s=end>0?line.slice(0,end):line;return s.length>60?s.slice(0,59).trimEnd()+'…':s}
export const projectLabel=p=>p.name+(p.duplicate?' · '+p.id.slice(0,5):'')
export const sections=['Needs you','Working','Waiting','Done']
export function ordered(rows){
  return rows.slice().sort((a,b)=>sections.indexOf(group(a))-sections.indexOf(group(b))||
    (['working','queued'].includes(a.state)?a.created-b.created:b.updated-a.updated)||a.id.localeCompare(b.id))
}
export const actionLabel=r=>r.state==='working'?'Stop':r.state==='queued'?'Cancel':canApply(r)?'Review':['interrupted','stopped'].includes(r.state)?'Continue':'Open'
export const matchingReview=(r,p,review)=>!!p&&!!r&&r.id===review.id&&r.project===p.id&&r.rev===review.rev&&r.tree===review.tree&&p.version===review.version&&!p.error
// Pages a person can look at before applying: changed HTML files, or index.html when only styles or scripts changed.
export function pages(r){
  const live=r.files.filter(f=>f.change!=='deleted').map(f=>f.path)
  const html=live.filter(f=>/\.html?$/i.test(f)).sort((a,b)=>(b==='index.html')-(a==='index.html'))
  return (html.length?html:live.some(f=>/\.(css|js|mjs)$/i.test(f))?['index.html']:[]).slice(0,3)
}
