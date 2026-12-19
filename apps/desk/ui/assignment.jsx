import {useState} from 'preact/hooks'
import {ArrowRight,CheckCircle2,FlaskConical,ShieldCheck} from 'lucide-react'
import {Sheet} from './controls.jsx'
import catalog from '../routes.json'
import {suggested,outcomes} from './selection.mjs'
import {titleFor} from './sessions.mjs'
import {demo,native,terminal} from './rooms.jsx'

import {taskPacket,trimRepeats} from './brief.mjs'
const cards=ARIMA_CARDS
export function Assignment({p,rooms,close,go,seed}){
  const [task,setTask]=useState(seed?.workflow||(p.kind==='research'?'research':'fix'))
  const [reply,paste]=useState('')
  const [skill,selectSkill]=useState('')
  const [saved,restore]=useState(null)
  const [label,nameSkill]=useState('')
  const [instructions,writeSkill]=useState('')
  const skills=rooms.books[p.id]?.skills||[]
  const [manual,choose]=useState('')
  const [benchmark,annotate]=useState(null)
  const [body,setBody]=useState(seed?.body||'')
  const compact=trimRepeats(body)
  const [check,setCheck]=useState('')
  const [playbook,usePlaybook]=useState(true)
  const books={...rooms.history,...rooms.books}
  const attempts=Object.values(books).flatMap(b=>b.attempts||[]).sort((a,b)=>b.at-a.at)
  const limited=host=>attempts.find(a=>a.by===host&&a.status!=='cancelled')?.limited
  const hosts=rooms.providers
  const pick=suggested(catalog,task,books,hosts.filter(host=>!limited(host)&&(!(seed?.parent||seed?.replace)||host!==seed.owner)))
  const key=manual||pick||catalog.tasks[task].find(k=>hosts.includes(catalog.models[k].host))||catalog.tasks[task][0]
  const model=catalog.models[key]
  const card=cards[task]
  const benchKey=task+'-'+key
  const notes=rooms.books[p.id]?.benchmarks||{}
  const prior=outcomes(books,task,key)
  const available=!model.manual&&hosts.includes(model.host)&&!!(manual||pick)
  const packet=taskPacket(body,check,playbook&&card.body,skills.find(x=>x.name===skill)?.text)
  function importResponse(){
    if(!model.manual||!body.trim()||!reply.trim()||packet.length>16000)return
    rooms.createChat(p.id,titleFor('Antigravity · '+body,rooms.books[p.id]),seed?.parent||null,'',[],null,
      seed?.parent?null:{goal:body.trim().split('\n')[0].slice(0,180),check:check.trim(),workflow:task,manualOwner:model.host},
      seed?.replace,{text:reply.trim(),by:model.host,brief:packet})
    close()
    go('chat')
  }
  const make=()=>{
    if(!body.trim()||!available||packet.length>16000)return
    rooms.createChat(p.id,titleFor((seed?.parent?'Review · ':'')+body,rooms.books[p.id]),seed?.parent||null,packet,[model.host],{key,task},seed?.parent?null:{goal:body.trim().split('\n')[0].slice(0,180),check:check.trim(),workflow:task},seed?.replace)
    close()
    go('chat')
  }
  return <Sheet kind="assignment" title={seed?.parent?"Second opinion":seed?.replace?"Agent fit":"Draft with a playbook"} close={close}>
    <p>{p.name} · One recipient, fresh chat. Nothing is sent until you approve the text.</p>
    {(seed?.parent||seed?.replace)&&<p>{seed?.parent?'Only the task goal is prefilled. Add evidence you choose. The original discussion stays private.':'Current owner · '+seed.owner+'. Choosing a new owner prepares a separate task. The old draft stays in its chat.'}</p>}
    <label>Workflow<select disabled={!!seed?.parent} aria-label="Workflow" value={task} onChange={e=>{annotate(null);choose('');setTask(e.target.value)}}>
      {Object.keys(catalog.tasks).map(t=><option key={t} value={t}>{cards[t].title}</option>)}
    </select></label>
    <label>Agent and model<select key={task} aria-label="Agent and model" value={key} onChange={e=>{annotate(null);choose(e.target.value)}}>
      {catalog.tasks[task].map(k=>{
        const a=catalog.models[k]
        return <option key={k} value={k}>{a.host} · {a.label}{a.effort?' · '+a.effort:''}{a.manual?' · manual':!hosts.includes(a.host)?' · unavailable':limited(a.host)?' · last request limited':k===pick?' · suggested':''}</option>
      })}
    </select></label>
    {!pick&&!manual&&hosts.length>0&&<button class="quiet" onClick={()=>choose(key)}>No strong fit · Choose {model.label} manually</button>}
    <p class="route-note">{prior.n?prior.wins+' of '+prior.n+' rated answers verified with little rework. ':''}
      {prior.n<5?'Limited history. ':''}{key===pick&&prior.n<5?(task==='draft'&&key==='haiku'?'A light model for a short, reversible draft.':'Suggested by task type. '):''}
      {model.manual?'Use the prepared brief manually in Antigravity.':!hosts.includes(model.host)?'CLI unavailable.':!available?'Choose a profile to proceed.':demo?'Example only. No provider will run.':'Model access depends on your account. No automatic fallback.'}</p>
    <label>Task and selected evidence<textarea aria-label="Task and evidence" rows="4" value={body} placeholder="Include the goal, constraints and how to check the result." onInput={e=>{setBody(e.target.value);restore(null)}}/></label>
    {saved!==null?<button class="quiet" onClick={()=>{setBody(saved);restore(null)}}>Undo · {saved.length-body.length} characters removed</button>:
      compact!==body&&<button class="quiet" onClick={()=>{restore(body);setBody(compact)}}>Remove consecutive duplicate lines · save {body.length-compact.length} characters</button>}
    <label>Acceptance check<textarea rows="2" aria-label="Acceptance check" value={check} placeholder="What would prove the result is correct?" onInput={e=>setCheck(e.target.value)}/></label>
    <label class="line"><input type="checkbox" checked={playbook} onChange={e=>usePlaybook(e.target.checked)}/>Include the {card.title} playbook</label>
    <details><summary>Project skills · {skill||'None included'}</summary>
      <p>Choose instructions for this draft only. Skills are local text. No scripts or tools run.</p>
      {!!skills.length&&<label>Attach skill<select aria-label="Attach skill" value={skill} onChange={e=>selectSkill(e.target.value)}>
        <option value="">None</option>{skills.map(x=><option key={x.name} value={x.name}>{x.name}</option>)}</select></label>}
      {skill&&<button class="quiet" onClick={()=>{rooms.change(p.id,{skills:skills.filter(x=>x.name!==skill)},true);selectSkill('')}}>Remove saved skill</button>}
      <label>Name<input aria-label="Skill name" maxLength={64} value={label} placeholder="Check research sources" onInput={e=>nameSkill(e.target.value)}/></label>
      <label>Instructions<textarea rows="3" maxLength={4000} aria-label="Skill instructions" value={instructions} placeholder="Paste reviewed instructions from a SKILL.md file" onInput={e=>writeSkill(e.target.value)}/></label>
      <button class="secondary" disabled={!label.trim()||!instructions.trim()||skills.length>=32||skills.some(x=>x.name.toLowerCase()===label.trim().toLowerCase())}
        onClick={()=>{
          rooms.change(p.id,{skills:[...skills,{name:label.trim(),text:instructions.trim()}]},true)
          nameSkill('');writeSkill('')
        }}>Save locally</button>
      {skills.length>=32&&<p>Remove a saved skill before adding more.</p>}
    </details>
    <details open={!!seed?.replace}><summary>Compare models · local history</summary>
      {catalog.tasks[task].map(k=>{
        const a=catalog.models[k],r=outcomes(books,task,k)
        const past=attempts.filter(t=>t.key===k&&t.task===task&&t.status!=='cancelled')
        const failed=past.filter(t=>t.status==='failed').length
        return <p class="line">{a.label}{!!past.length&&<small>{failed} failed of {past.length} · avg {Math.round(past.reduce((n,t)=>n+t.ms,0)/past.length/1000)}s</small>}<span class="push">{a.manual?'Manual':!hosts.includes(a.host)?'Unavailable':r.n?r.wins+' / '+r.n+' accepted':'No ratings'}</span></p>})}
      <p>Quality uses your ratings. Timing and failures use recent attempts. Remaining quota is unknown. A limit warning stays until a new attempt reports otherwise.</p>
      <label>Benchmark note · {model.label}
        <textarea key={benchKey} rows="2" aria-label="Benchmark note" placeholder="Score, exact model version, test setup, date and source" value={benchmark??notes[benchKey]??''} onInput={e=>annotate(e.target.value)}/>
      </label>
      <button class="quiet" disabled={!benchmark?.trim()} onClick={()=>{rooms.change(p.id,{benchmarks:{...notes,[benchKey]:benchmark.trim()}},true);annotate(null)}}>Save reference</button>
      {notes[benchKey]&&<button class="quiet" onClick={()=>{const n={...notes};delete n[benchKey];rooms.change(p.id,{benchmarks:n},true);annotate(null)}}>Remove reference</button>}
      <p>Local reference only. Kept separate from ratings and outgoing text.</p>
    </details>
    <details open><summary>Exact draft · {packet.length.toLocaleString()} characters</summary>
      <textarea aria-label="Exact draft" readOnly rows="5" value={packet} onFocus={e=>e.target.select?.()}/></details>
    {model.manual&&<label>Manual reply from {model.host}<textarea aria-label="Manual reply" rows="4" value={reply} maxLength={24000} placeholder="Paste a response to keep it with this exact brief" onInput={e=>paste(e.target.value)}/></label>}
    {model.manual&&native&&p.kind!=='research'&&<p>Select the draft and copy it into your own Antigravity session. Manual terminals use your account permissions. <button class="quiet" onClick={()=>terminal(p.id)}>Open terminal</button></p>}
    <p class="line"><ShieldCheck/>Text only. No tools, plugins, prior chat or implicit files.</p>
    {packet.length>16000&&<p class="warning">Shorten the draft to 16,000 characters.</p>}
    <div class="end"><button class="quiet" onClick={close}>Cancel</button>
      {model.manual?<button class="primary" disabled={!body.trim()||!reply.trim()||packet.length>16000} onClick={importResponse}>Save imported reply</button>:
      <button class="primary" disabled={!body.trim()||!available||packet.length>16000} onClick={make}>{seed?.replace?'Reassign to '+model.host:'Open private draft'} <ArrowRight/></button>}</div>
  </Sheet>
}

export function Exercise({rooms,p,close}){
  const [agent,choose]=useState("")
  const t=rooms.exercise
  const ready=t?.status==='ready'
  const run=ticket=>rooms.runExercise(p.id,ticket,ticket?null:agent)
  return <Sheet kind="assignment trial" title="CSV bug-fix trial" close={close}>
    <p>{demo?'Saved output of an offline test run. Choose Replay to see the evidence.':'Reproduces the failure, then checks a repair in temporary folders. Choose a local fixture or approve one agent request for the bundled sample.'}</p>
    <h3>Keep the header on an empty export</h3>
    <p>The header must arrive before the first row. Fields containing commas must remain quoted.</p>
    {!demo&&!ready&&t?.status!=='running'&&<label>Source of repair<select aria-label="Repair source" value={agent} onChange={e=>choose(e.target.value)}>
      <option value="">Bundled repair · offline</option>
      {rooms.providers.filter(n=>['Claude','Codex','Copilot'].includes(n)).map(name=><option value={name}>{name} · propose CSV operations</option>)}
    </select></label>}
    {t?.status==='running'&&<div class="line"><p role="status">Waiting for the repair and checks…</p><button class="quiet" onClick={()=>rooms.stopTrial(p.id)}>Stop trial</button></div>}
    {t?.status==='blocked'&&<p role="alert" class="warning">Stopped · {t.error} No automatic retry.</p>}
    {ready&&<>
      <div class="failure">{t.provider||'Fixture'} · Reproduced · {t.before}</div>
      {t.checks.map(s=><div key={s} class="line"><CheckCircle2 class="green"/>{s}</div>)}
      <small>Sample only · {t.base.slice(0,8)} → {t.candidate.slice(0,8)} · Checks {t.tests.slice(0,8)}</small>
      <pre aria-label="Tested diff">{t.diff.trimEnd().split('\n').map((line,i)=><span key={i} class={line.startsWith('+')?'green':line.startsWith('-')?'red':''}>{line+'\n'}</span>)}</pre>
      <p>Acceptance changes only the temporary exercise. It never affects the open project or your agent scores.</p>
    </>}
    {t?.status==='accepted'&&<p role="status" class="green">Sample accepted · {t.version.slice(0,8)}. Your projects are unchanged.</p>}
    <div class="end"><button class="quiet" onClick={close}>Close</button>
      {ready&&!demo&&<button class="quiet" onClick={()=>rooms.resetTrial()}>New attempt</button>}
      {ready?<button class="primary" onClick={()=>run(t.ticket||'sample')}>Accept sample diff</button>:
        <button class="primary" disabled={t?.status==='running'} onClick={()=>run()}><FlaskConical/>{demo?'Replay checks':agent?'Review request':'Run local checks'}</button>}
    </div>
  </Sheet>
}
