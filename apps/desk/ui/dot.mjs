import {answer,explain} from './model.mjs'
import {needsReview,ordered,runLabel,lastStep,projectLabel} from './runs.mjs'

const aliases=new Map(Object.entries({
  'அடுத்து':'next','முதலில்':'next','நிலை':'status','இன்று':'status','தடை':'blocked','பிரச்சினை':'blocked',
  'மாற்றங்கள்':'changes','மாறியது':'changes','மாறியிருக்கு':'changes','முகவர்கள்':'agents','ஏஜென்ட்':'agents',
  'இயங்குகிறது':'agents','ஒப்புதல்':'approval','முடிவு':'approval','யார்':'owner','ஆராய்ச்சி':'research'
}))
const bare=/^(?:status|summary|updates?|briefing|attention|blockers?|blocked|conflicts?|approvals?|decisions?|owner|changes?|diff|agents?|reviewers?|running|tasks?|checks?|next|research|notebooks?|branch|commit id|version|projects|pending|failures?|all projects)$/
const question=/^(?:(?:what|which|who|where|how|when|why|whose|can|could|will|would|should|do|does|did|has|have|is|are|was|were|any)\b|என்ன|எது|எப்படி|யார்|ஏன்)|[?？]/i
const status=/^(?:(?:what|who|which)(?:'s| (?:is|are|has|was|were))?(?: (?:is|are|the|my|this|our|currently|still|any|project|projects|agents?|tasks?|files?|checks?|reviews?|tests?)){0,4} (?:status|next|first|changed|changes|modified|dirty|running|working|blocked|blocking|stuck|failed|failing|pending|waiting|happening|wrong|owns|assigned|active|needs? (?:me|you|attention|my attention|review|approval)|needs? to be reviewed|ready(?: for review)?|left|done|branch|version|approvals?|decisions?|conflicts?|blockers?|updates?|owner|doing)|what should i do (?:next|first)|who owns this|how (?:is it going|many (?:tasks|agents) are (?:running|working))|(?:are there |any )(?:any )?(?:updates|changes|conflicts|blockers|failures|approvals)|(?:is|are) (?:anything|it|this|there|any agents|any tasks) (?:working|running|done|blocked|ready|stuck|pending)|(?:show|give)(?: me)? (?:the )?(?:status|changes|diff|blockers|running tasks|pending approvals))$/
const clean=s=>s.trim().replace(/[.!?…。？！]+$/u,'').trim().toLowerCase().replace(/’/g,"'").replace(/\s+/g,' ')

export function namedProjects(text,projects){
  let q=' '+clean(text)+' '
  const names=new Set()
  for(const n of projects.map(p=>clean(p.name)).sort((a,b)=>b.length-a.length)){
    if(!n)continue
    const rest=q.replaceAll(' '+n+' ',' \0 ').replaceAll('@'+n+' ',' \0 ')
    if(rest!==q||q.startsWith(' '+n+':'))names.add(n)
    q=rest
  }
  return projects.filter(p=>names.has(clean(p.name)))
}
function statusText(q,projects){
  for(const p of projects){
    const name=clean(p.name)
    if(q===name)return 'status'
    if(q.startsWith(name+' ')||q.startsWith(name+':'))q=q.slice(name.length).replace(/^:?\s*/,'')
    else q=(' '+q+' ').replace(' '+name+' ',' ').trim()
  }
  q=q.replace(/ (?:in|for|on|of|about)(?: (?:this project|this|here|all projects))?$| here$| in this project$/,'').trim()
  const tamil=q.split(' ').filter(x=>!['என்ன','எது','எந்த','எப்படி','என்னென்ன'].includes(x))
  if(tamil.length&&tamil.every(x=>aliases.has(x)))return aliases.get(tamil.at(-1))
  return bare.test(q)||status.test(q)?q:''
}

export function classifyInput(text,{projects=[],focus=null}={}){
  const raw=text.trim(),q=clean(raw)
  if(!raw)return {kind:'empty'}
  const memory=/^(?:remember|keep for later|நினைவில் வை)\s+([\s\S]+)$/i.exec(raw)
  if(memory)return {kind:'remember',arg:memory[1]}
  const named=namedProjects(text,projects)
  if(text.length<=80&&!/(?:\s(?:and|then)\s|[,;\r\n])/i.test(text)){
    if(['stop','apply','undo'].includes(q))return {kind:q}
    const cmd=/^(open|new project)\s+(.+)$/i.exec(raw.replace(/[.!?…。？！]+$/u,''))
    if(cmd)return {kind:cmd[1].toLowerCase()==='open'?'open':'create',arg:cmd[2].trim()}
    if(named.some(p=>q.replace(/^(?:update|change|check) /,'')===clean(p.name)&&q!==clean(p.name)))
      return {kind:'choose',named}
    const topic=statusText(q,named)
    if(topic)return {kind:'status',topic,named}
  }
  if(question.test(raw)||/^(?:stop|undo|apply|approve|remember|new project|open|status|check|review)$/i.test(q))return {kind:'choose',named}
  return {kind:focus?'reply':'start',named}
}

export function statusAnswer(text,projects,current,stale,runs){
  const parsed=classifyInput(text,{projects})
  if(parsed.kind!=='status'||stale)return answer(text,projects,current,stale)
  const {topic,named}=parsed
  const scope=named.length?named:/\b(this|selected|here)\b/i.test(text)&&current?[current]:projects
  const local=answer(topic,scope,current,stale)
  const paths=/chang|diff|files|modified|dirty/.test(topic)
  const active=/working|running|agent|doing|active/.test(topic)
  let rows=ordered(runs.filter(r=>scope.some(p=>p.id===r.project)))
  if(/fail|blocked|stuck|wrong/.test(topic))rows=rows.filter(r=>r.state==='failed'||r.check?.ok===false)
  else if(/checks?/.test(topic))rows=rows.filter(r=>r.check)
  else if(paths)rows=rows.filter(r=>r.files.length)
  else if(active)rows=rows.filter(r=>r.state==='working')
  else if(/next|first|attention|need|waiting|pending|review|ready/.test(topic))rows=rows.filter(needsReview)
  else if(/done/.test(topic))rows=rows.filter(r=>['answered','applied'].includes(r.state))
  else if(/owner|owns|assigned|branch|version|commit|research|notebook|approval|decision|conflict/.test(topic))return local
  else if(!/tasks?/.test(topic))rows=rows.filter(r=>needsReview(r)||r.state==='working')
  if(/next|first/.test(topic))rows=rows.slice(0,1)
  const about=p=>({project:p.id,title:projectLabel(p),detail:p.error||(paths?
    p.files.slice(0,3).map(f=>f.path).join(', ')+(p.total>3?' and '+(p.total-3)+' more':''):explain(p)[0])})
  const items=paths?[
    ...scope.filter(p=>p.total).map(about),
    ...rows.filter(r=>r.state!=='applied').map(r=>({run:r.id,title:r.goal,detail:'Not applied yet · '+r.files.slice(0,3).map(f=>f.path).join(', ')}))]:
    rows.map(r=>({run:r.id,title:r.goal,detail:[projectLabel(scope.find(p=>p.id===r.project)),r.provider,
      r.state==='working'?lastStep(r)?.text||runLabel(r):runLabel(r)].join(' · ')}))
  if(!paths&&!active&&!/checks?|tasks?/.test(topic))items.push(...scope.filter(p=>local.links.includes(p.id)).map(about))
  if(!items.length&&named.length&&!active&&!paths&&!/fail|check|block/.test(topic))items.push(...scope.map(about))
  const none=active?'No agents are working.':paths?'No changes.':/tasks?|checks?/.test(topic)?'No matching tasks.':'Nothing needs you right now.'
  return {items,body:items.map(o=>o.title+'. '+o.detail).join('\n')||none}
}

// Free local rule for suggesting "Plan first": a new task that asks to create or build an app, site or
// feature, names several deliverables and no file path.
export function suggestPlan(text){
  const t=text.trim()
  if(classifyInput(t).kind!=='start'||t.length>4000)return false
  return /\b(create|build|make|scaffold|set up|develop|design)\b/i.test(t)&&
    /\b(app|application|site|website|web ?page|landing page|portfolio|feature|dashboard|game|api|service|tool|extension)s?\b/i.test(t)&&
    /,|;|\band\b|\n\s*(?:[-*•]|\d+[.)])\s/i.test(t)&&
    !/(?:^|[\s(`'"])(?:\.{0,2}\/)?[\w-]+(?:\/[\w.-]+)*\.[a-z][a-z0-9]{0,4}\b|\w\/\w/i.test(t)
}
