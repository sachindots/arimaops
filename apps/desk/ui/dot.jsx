import {useState,useRef,useEffect,useLayoutEffect} from 'preact/hooks'
import {Mic,Minus,Square,KeyRound,Eye,EyeOff,Send} from 'lucide-react'
import {IconButton} from './controls.jsx'
import {ReadBrief} from './desk.jsx'
import {Talk} from './talk.jsx'
import {post,demo} from './rooms.jsx'
import {classifyInput,statusAnswer} from './dot.mjs'
import {phase,canApply,needsReview,projectLabel,matchingReview,ordered} from './runs.mjs'
import {Chips,choiceFor,draft,Growing,Problem,RunRow,offline} from './tasks.jsx'
import {ChangeReview,CheckResult,Excluded,useDiff} from './task.jsx'

const LIVE_LABEL={
  sharing:'Sharing screen…',
  listening:'Listening…',
  thinking:'Thinking…',
  speaking:'Speaking…',
  working:'Working on screen…',
  ready:'Paused'
}

export function DotPill({desk,toggle,position,move,liveDot}){
  const drag=useRef(null),working=desk.rows.filter(r=>r.state==='working'),count=desk.rows.filter(needsReview).length
  const liveLabel=liveDot?.active?(LIVE_LABEL[liveDot.phase]||'Live'):''
  const summary=liveLabel||(working.length===1?phase(working[0]):working.length?working.length+' working':count?count+(count===1?' needs you':' need you'):'Dot')
  return <button class={'dot-pill'+(liveDot?.active?' live-on':'')} aria-label="Open Dot" aria-keyshortcuts="Control+Space" title={summary+' · Ctrl+Space'}
    onPointerDown={e=>{drag.current={x:e.clientX};e.currentTarget.setPointerCapture(e.pointerId)}}
    onPointerMove={e=>{if(drag.current&&Math.abs(e.clientX-drag.current.x)>6){
      drag.current.moved=true
      const x=e.clientX/window.innerWidth
      move(x<.33?'left':x>.67?'right':'center',false)
    }}}
    onPointerCancel={()=>{drag.current=null;move(position,true)}}
    onPointerUp={()=>{if(drag.current?.moved)move(position,true)}}
    onClick={e=>{if(!e.detail||!drag.current?.moved)toggle();drag.current=null}}>
    <span aria-hidden="true" class="bot"><span><i/><i/></span></span><span class="truncate">{summary}</span>
  </button>
}

function InlineReview({desk,review,dismiss,reopen}){
  const r=desk.byId[review.id],p=desk.projects.find(q=>q.id===r?.project)
  const valid=matchingReview(r,p,review)&&!desk.stale&&canApply(r)
  const diff=useDiff(desk,valid?r:null)
  return <section class="inline-review">
    {valid?<><h3>{r.goal}</h3>
      <ChangeReview files={r.files} diff={diff} compact/>
      <Excluded r={r}/><CheckResult check={r.check}/>
      {desk.errors[r.id]&&<p class="red" role="alert">{desk.errors[r.id]}</p>}
      <button class="primary" disabled={!diff||!!desk.waiting[r.id]} onClick={()=>{desk.act('apply',r);dismiss()}}>Apply to {projectLabel(p)}</button>
    </>:<><p class="warning">The result changed. Review it again.</p>
      {r&&canApply(r)&&p&&<button class="quiet" onClick={()=>reopen(r)}>Review again</button>}</>}
    <button class="quiet" onClick={dismiss}>Dismiss</button>
  </section>
}

export function Dot({desk,current,focus,close,target,position,move,tool,open,queue,caps,liveDot,liveActions}){
  const {projects,rooms,rows,byId}=desk
  const [selection,select]=useState(focus?.project||current.id),[pinned,pin]=useState(focus?.id)
  const [result,show]=useState(null),[review,setReview]=useState(null),[choose,setChoose]=useState(false)
  const [talking,setTalking]=useState(false),[explicit,force]=useState(false),[liveDraft,setLiveDraft]=useState('')
  const dialog=useRef(),input=useRef(),dictating=useRef(null)
  const r=byId[pinned],base=projects.find(p=>p.id===(r?.project||selection))||current
  const slot=draft(rooms,base.id,r?'dot_'+r.id:'dotDraft'),key=slot.id+'/'+slot.name
  const intent=classifyInput(slot.value,{projects,focus:r})
  const named=intent.named||[]
  const multi=named.length>1&&!explicit
  const p=!r&&named.length===1&&['start','choose'].includes(intent.kind)?named[0]:base
  const choice=choiceFor(rooms,p)
  const kind=explicit&&slot.value.trim()?r?'reply':'start':intent.kind
  const local=!['start','reply','choose','empty'].includes(kind)
  const message=local?'':offline(rooms,p,r?.provider||choice.provider,r?.account)
  const pending=desk.waiting[r?.id||key]
  const busy=!!pending&&pending.action!=='diff'&&!local
  const blocked=!local&&(message||desk.full&&r?.state!=='working'||slot.value.length>16000)
  const disabled=busy||!slot.value.trim()||!!blocked&&kind!=='choose'
  const voice=rooms.voiceState
  const list=ordered(rows.map(row=>desk.cooling[row.id]||row)).filter(row=>needsReview(row)||row.state==='working').map(row=>byId[row.id])
  const featured=r||list.find(row=>row.state==='working')
  target.current=featured?.state==='working'?featured:null
  const noted=byId[desk.notice?.id]
  const receipt=noted&&(desk.notice.source?desk.notice.source===key&&noted.state==='working':true)?desk.notice:null
  useLayoutEffect(()=>{
    const d=dialog.current
    d.showModal()
    input.current.focus()
    return ()=>{d.close?.();target.current=null}
  },[])
  useEffect(()=>{
    if(!r&&pinned){pin(null);show({body:'This task is no longer available.'})}
  },[r,pinned])
  useEffect(()=>{
    if(voice.state==='off'&&dictating.current){
      const dest=dictating.current
      if(voice.text)dest.change([rooms.get(dest.id)[dest.name],voice.text].filter(Boolean).join(' '))
      dictating.current=null
    }
  },[voice])
  useEffect(()=>{
    function cancel(){
      if(dictating.current){dictating.current=null;post('dictate',base.id,{start:false})}
    }
    window.addEventListener('blur',cancel)
    return ()=>{window.removeEventListener('blur',cancel);cancel()}
  },[key])
  function reset(){
    show(null);setChoose(false);setReview(null);force(false)
    if(receipt)desk.say(null)
  }
  function switchTo(id,run){
    reset();select(id);pin(run);input.current.focus()
  }
  function inspect(row){
    const project=projects.find(q=>q.id===row.project)
    setReview({id:row.id,tree:row.tree,version:project.version,rev:row.rev})
    show(null)
  }
  function pick(row,action){
    const live=byId[row.id]
    if(!live||action==='stop'&&(live.state!=='working'||live.turns.length!==row.turns.length)){
      show({body:'This task changed. Choose again.'})
      return
    }
    if(action==='apply')inspect(row)
    else if(action==='open')desk.visit(row)
    else {
      desk.act(action,row)
      show({body:(action==='stop'?'Stopping ':'Undoing changes to ')+row.goal})
    }
  }
  function submit(){
    if(disabled)return
    if(multi&&!local||kind==='choose'){setChoose(true);return}
    if(!local){
      reset()
      if(r)desk.act('reply',r,slot)
      else desk.start(p,choice,slot,'dot')
      return
    }
    const text=slot.value
    reset()
    if(['remember','create'].includes(kind)){
      slot.change('')
      return kind==='create'?tool(base,'add',{name:intent.arg}):tool(base,'memory',{body:intent.arg})
    }
    if(kind==='status'){
      show({q:text,...statusAnswer(text,projects,base,desk.stale,rows)})
    }else if(kind==='open'){
      const name=intent.arg.toLowerCase()
      let matches=[...projects,...rows].filter(o=>(o.goal||o.name).toLowerCase()===name)
      if(!matches.length)matches=rows.filter(o=>o.goal.toLowerCase().includes(name))
      if(matches.length===1){slot.change('');return matches[0].goal?desk.visit(matches[0]):open(matches[0])}
      if(!matches.length){show({body:'No matching project or task.'});setChoose(true);return}
      show({body:'Which one?',options:matches,action:kind})
    }else{
      const eligible=rows.filter(o=>kind==='stop'?o.state==='working':kind==='apply'?canApply(o):o.state==='applied'&&o.canUndo)
      const matches=r?eligible.filter(o=>o.id===r.id):eligible
      if(matches.length===1)pick(matches[0],kind)
      else show({body:matches.length?'Which task?':'No matching task to '+kind+'.',options:matches,action:kind})
    }
    slot.change('')
  }
  const label=busy?pending.action==='reply'?'Changing direction…':'Starting…':multi&&!local||kind==='choose'?'Choose action':
    ({start:'Start as a task',reply:'Reply',empty:r?'Reply':'Start',open:'Open',apply:'Review changes',undo:'Undo',stop:'Stop',remember:'Keep for later',create:'New project',status:'Ask'})[kind]
  const reply=row=>switchTo(row.project,row.id)
  const rowProps={desk,dot:true,reply,review:inspect}
  return <dialog class={'dot-panel '+position} ref={dialog} aria-label="Dot" onCancel={e=>{e.preventDefault();close()}} onClick={e=>{
    if(e.target===dialog.current){
      const b=dialog.current.getBoundingClientRect()
      if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)close()
    }
  }}>
    <div class="line dot-head"><h2>Dot</h2>
      {liveDot?.active&&<span class="dot-live-badge">{LIVE_LABEL[liveDot.phase]||'Live'}</span>}
      <select aria-label="Dot position" class="push" value={position} onChange={e=>move(e.target.value,true)}>
        <option value="left">Top left</option><option value="center">Top centre</option><option value="right">Top right</option>
      </select>
      <IconButton label="Minimise Dot" action={close}><Minus/></IconButton>
    </div>
    {caps?.live&&<section class="dot-live-box">
      {!liveDot?.active?<div class="line wrap">
        <button type="button" class="primary" disabled={!liveDot?.liveKey} onClick={liveActions.start}><Mic/>Start Live Dot</button>
        {!liveDot?.liveKey&&<button type="button" class="secondary" onClick={liveActions.setKey}><KeyRound/>Set Gemini key</button>}
        <button type="button" class="quiet push" aria-label="Show or hide Dot avatar" onClick={liveActions.toggleAvatar}>{liveDot?.avatarShown?<><EyeOff/>Hide avatar</>:<><Eye/>Avatar</>}</button>
      </div>:<>
        <div class="line wrap">
          <div class={'ss-phase'+(liveDot.phase==='listening'?' active':'')} role="status"><i aria-hidden="true"/><span>{LIVE_LABEL[liveDot.phase]||liveDot.status||'Live session active'}</span></div>
          {liveDot.phase==='ready'&&<button type="button" class="primary" onClick={liveActions.speak}><Mic/>Speak</button>}
          <button type="button" class="secondary red" onClick={liveActions.stop}><Square/>Stop Dot</button>
          <button type="button" class="quiet push" aria-label="Show or hide Dot avatar" onClick={liveActions.toggleAvatar}>{liveDot.avatarShown?<EyeOff/>:<Eye/>}</button>
        </div>
        <form class="ss-live-input" onSubmit={e=>{e.preventDefault();const w=liveDraft.trim();if(!w)return;setLiveDraft('');liveActions.ask(w)}}>
          <input type="text" maxLength={1600} aria-label="Live message for Dot" placeholder="Or type to live Dot…" value={liveDraft} onInput={e=>setLiveDraft(e.target.value)}/>
          <button type="submit" class="secondary" disabled={!liveDraft.trim()} aria-label="Send to live Dot"><Send/>Send</button>
        </form>
      </>}
      {liveDot?.error&&<small class="red" role="alert">{liveDot.error}</small>}
      {!!liveDot?.feed?.length&&<ol class="ss-feed dot-live-feed">{liveDot.feed.slice(-12).map((item,i)=><li key={i} class={'who-'+item.who}><b>{item.who==='you'?'You':item.who==='d'?'Dot':'Step'}</b><span>{item.text}</span></li>)}</ol>}
    </section>}
    <div class="dot-entry">
      {r&&<div class="line"><strong class="truncate">Reply to {r.goal}</strong><button class="quiet push" onClick={()=>switchTo(base.id)}>New task</button></div>}
      <Growing inputRef={input} label="Ask Dot" placeholder={r?'Ask for changes…':'Ask about work or start a task…'} value={slot.value}
        change={v=>{reset();slot.change(v)}} submit={submit} disabled={disabled}/>
      {!r?<Chips desk={desk} p={p} choice={choice} choose={id=>switchTo(id)}/>:<small>{projectLabel(base)} · {r.provider} · {r.model||'CLI default'}</small>}
      <div class="line dot-submit">
        {rooms.mic&&!caps?.live&&!talking&&<IconButton label={voice.state==='off'?'Dictate locally':'Stop dictation'} action={()=>{
          const start=voice.state==='off'
          dictating.current=start?slot:null
          post('dictate',base.id,{start})
        }}>{voice.state==='off'?<Mic/>:<Square/>}</IconButton>}
        <small>{voice.state!=='off'?voice.state:local?'Local command':kind==='choose'?'Choose before sending':r?'Same task':'New task'}</small>
        <button class="primary push" disabled={disabled} onClick={submit}>{label}</button>
      </div>
      {voice.error&&<small role="alert">{voice.error}</small>}
      {choose&&<div class="options">
        {multi&&named.map(q=><button onClick={()=>{
          if(q.id!==base.id&&rooms.get(q.id).dotDraft)return show({body:'There is already a draft in '+q.name+'. Open it with the project selector.'})
          if(q.id!==base.id){rooms.change(q.id,{dotDraft:slot.value});slot.change('')}
          switchTo(q.id);force(true)
        }}>{projectLabel(q)}</button>)}
        <button onClick={()=>{setChoose(false);force(true);input.current.focus()}}>{r?'Reply to this task':'Start as a task'} · {projectLabel(p)}</button>
        <button onClick={()=>setChoose(false)}>Dismiss</button>
      </div>}
      <Problem desk={desk} p={p} message={message}/>
      {!local&&p.kind==='research'&&<button class="secondary" onClick={()=>tool(base,'add',{task:slot.value})}>Add project</button>}
      {blocked&&!message&&<p class="amber">{desk.full?'Four tasks are working.':'Shorten your request to 16,000 characters.'}</p>}
      {desk.errors[r?.id||key]&&<p role="alert" class="red">{desk.errors[r?.id||key]}</p>}
    </div>
    <div class="dot-body">
      {review&&<InlineReview {...{desk,review}} dismiss={()=>setReview(null)} reopen={inspect}/>}
      {receipt&&<div class="line dot-receipt" role="status"><button class="quiet cyan truncate" onClick={()=>desk.visit(noted)}>{receipt.body}</button>
        {noted.canUndo&&<button class="secondary push" onClick={()=>desk.act('undo',noted)}>Undo</button>}</div>}
      {result&&<section class="dot-answer" role="status">
        {result.q&&<strong>{result.q}</strong>}{!result.items?.length&&<p>{result.body}</p>}
        {result.items?.filter(o=>o.run?byId[o.run]:projects.some(q=>q.id===o.project)).map(o=><button class="answer-row" onClick={()=>o.run?desk.visit(byId[o.run]):open(projects.find(q=>q.id===o.project))}>
          <strong class="truncate">{o.title}</strong><small>{o.detail}</small></button>)}
        {result.options?.filter(o=>o.goal?byId[o.id]:projects.some(q=>q.id===o.id)).map(o=><button class="quiet" onClick={()=>o.goal?pick(o,result.action):open(o)}>{o.goal?o.goal+' · '+projects.find(q=>q.id===o.project)?.name:projectLabel(o)}</button>)}
      </section>}
      {featured&&<RunRow {...rowProps} r={featured}/>}
      {list.filter(row=>row!==featured).map(row=><RunRow key={row.id} {...rowProps} r={row}/>)}
      {!list.length&&!featured&&!result&&<p>No tasks waiting. Try “What changed?”</p>}
      {!!queue.length&&<button class="quiet" onClick={()=>tool(base,'inbox')}>Inbox · {queue.length} waiting</button>}
      {rooms.voice&&!!queue.length&&<ReadBrief current={base} queue={queue} rooms={rooms}/>}
      {rooms.mic&&!caps?.live&&rooms.voice&&<Talk rooms={rooms} projects={projects} current={base} runs={rows} stale={desk.stale} setTalking={setTalking} append={show}/>}
      {demo&&<p>Sample workspace · No agents contacted.</p>}
    </div>
  </dialog>
}
