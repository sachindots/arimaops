import {runTitle} from './runs.mjs'
import {useEffect,useRef,useState} from 'preact/hooks'
import {ArrowRight,Calendar,Check,ChevronRight,Lock,Plus,Search,Volume2,Square} from 'lucide-react'
import {Sheet} from './controls.jsx'
import {recent,uid} from './sessions.mjs'
import {post,samples,native,demo} from './rooms.jsx'
import {today} from './tasks.jsx'

export function Palette({projects,current,rooms,visit,open,close,tools,desk}){
  const [q,type]=useState(''),[sel,choose]=useState(0)
  const line=useRef()
  useEffect(()=>{line.current?.scrollIntoView({block:'nearest'})},[sel])
  useEffect(()=>{
    if(native&&current&&current.kind!=='research'&&!rooms.browser[current.id]?.files)post('tree',current.id)
  },[])
  const needle=q.trim().toLowerCase(),items=[]
  function add(kind,name,run,detail=''){
    if((kind+' '+name+' '+detail).toLowerCase().includes(needle))items.push({kind,name,run,detail})
  }
  add('Go','Home',()=>open(current,'home'))
  add('Go','Inbox',()=>tools('inbox'))
  add('Go','Ask Dot',()=>tools('dot'))
  if(current&&(native||demo)){
    add('Action','CSV bug-fix trial',()=>tools('exercise'))
    add('Action','Add project',()=>tools('add'))
    add('Action','Private memory',()=>tools('memory'),current.name)
    add('Action','New research project',()=>tools('new'))
    if(native)add('Action','Open terminal',()=>{close();post('terminal',current.id)},current.name)
  }
  for(const r of desk.rows)add('Task',runTitle(r),()=>desk.visit(r),projects.find(p=>p.id===r.project)?.name)
  for(const p of projects){
    add('Project',p.name,()=>open(p),p.mission||'')
    for(const s of recent(rooms.books[p.id])){
      add('Chat',s.title,()=>visit(p.id,s.id),p.name)
    }
  }
  if(needle)for(const p of projects){
    const paths=demo?Object.keys(samples[p.id]||{}):rooms.browser[p.id]?.files||[]
    for(const file of paths){
      if(items.length>=60)break
      add('File',file,()=>open(p,'files',file),p.name)
    }
  }
  const rows=items.slice(0,60)
  return <Sheet kind="palette" title="Quick open" close={close}>
    <label class="finder"><Search/><input data-focus aria-label="Quick open" placeholder="Projects, tasks, chats, files or actions" value={q}
      onInput={e=>{type(e.target.value);choose(0)}} onKeyDown={e=>{
        if(e.key==='Enter')rows[sel]?.run()
        if(['ArrowDown','ArrowUp'].includes(e.key)&&rows.length){
          e.preventDefault();choose((sel+(e.key==='ArrowDown'?1:-1)+rows.length)%rows.length)
        }
      }}/></label>
    <div class="options matches">{rows.map(({kind,name,detail,run},i)=><button ref={i===sel?line:null} class={i===sel?'picked':''} onClick={run}>
      <small>{kind}</small><span class="truncate">{name}</span><small class="push truncate">{detail}</small>
    </button>)}</div>
    <p>{!rows.length?'No matches. ':''}↑ ↓ to choose · Enter to open · Esc to close. File search covers indexed paths.</p>
  </Sheet>
}

export function Memory({p,rooms,close,seed}){
  const b=rooms.books[p.id]||{}
  const [text,type]=useState(seed||''),[date,schedule]=useState(''),[confirm,ask]=useState(null)
  const notes=b.notes||[]
  const save=items=>rooms.change(p.id,{notes:items},true)
  return <Sheet kind="memory" title="Private memory" close={close}>
    <p class="line"><Lock/>{p.name} · Stays local. A reminder appears in the inbox while ArimaOps is open.</p>
    <label>Keep for later<textarea rows="3" maxLength={4000} aria-label="Private memory" value={text} onInput={e=>type(e.target.value)} placeholder="An idea, question or follow-up…"/></label>
    <div class="line"><label class="line nowrap"><Calendar/>Remind me<input aria-label="Reminder date" type="date" value={date} onInput={e=>schedule(e.target.value)}/></label>
    <button class="primary push" disabled={!text.trim()} onClick={()=>{
      save([{id:uid(),text:text.trim(),date},...notes]);type('');schedule('')
    }}>Save privately</button></div>
    {notes.map(n=><section class="notice" key={n.id}><div class="prose">{n.text}</div>
      {n.date&&<small class={!n.done&&n.date<=today()?'amber':''}>{n.done?'Completed · ':''}{n.date}</small>}
      <div class="line">
        {n.date&&<button class="quiet" onClick={()=>save(notes.map(i=>i.id===n.id?{...i,done:!i.done}:i))}>{n.done?'Reopen':'Mark done'}</button>}
        {confirm===n.id?<><button class="secondary" onClick={()=>{
          rooms.change(p.id,{notes:notes.filter(i=>i.id!==n.id),decisions:[...(b.decisions||[]),{text:n.text,at:Date.now()}]},true);ask(null)
        }}>Confirm project decision</button><button class="quiet" onClick={()=>ask(null)}>Cancel</button></>:
          <button class="quiet" onClick={()=>ask(n.id)}>Promote to decision</button>}
        <button class="quiet push" onClick={()=>save(notes.filter(i=>i.id!==n.id))}>Remove</button>
      </div></section>)}
    {b.decisions?.length>0&&<><h3>Project decisions</h3><p>Choose a decision in Add context to share it.</p>
      {[...b.decisions].reverse().map(d=><div class="prose">{d.text}</div>)}</>}
  </Sheet>
}

export function Inbox({queue,dispatch,close,log,projects,visit,inspect}){
  return <Sheet title="Inbox" kind="drawer" close={close}>
    <p>Across all projects · {queue.length} waiting</p>
    {queue.map(item=><button class="event" onClick={()=>dispatch(item)}>
      <strong>{item.p.name}<small class={item.label==='Blocker'||item.label==='Failed'?'amber':'cyan'}>{item.label}</small></strong>
      <span class="truncate">{item.detail}</span></button>)}
    {!queue.length&&<div class="empty"><Check/>Nothing waiting. Drafts, approvals, reminders and unread replies will appear here.</div>}
    <h3>Activity</h3>
    {log.map(l=>{
      const p=projects.find(p=>p.id===l.id)
      return p&&<button class="event" onClick={()=>l.session?visit(p.id,l.session):inspect(p)}><strong>{p.name}<time>{new Date(l.at).toLocaleTimeString()}</time></strong>{l.description}</button>
    })}
    {!log.length&&<p>No activity since opening this window.</p>}
  </Sheet>
}

export function ReadBrief({current,queue,rooms}){
  const [lang,set]=useState('en')
  const speech=rooms.speaking
  useEffect(()=>()=>{if(native&&current&&rooms.voice)post('speech',current.id,{text:'',lang:'en'})},[])
  if(!native||!rooms.voice||!current)return null
  const n=queue.length,first=queue[0]
  const text=(lang==='ta'?'இன்று காத்திருக்கும் பணிகள் '+n+'. ':'Today you have '+n+' items waiting. ')+(first?first.label+'. '+first.p.name+'. '+first.detail.slice(0,170):'')
  return <div class="line readbrief"><button class="secondary" onClick={()=>post('speech',current.id,{lang,text:speech?'':text})}>{speech?<><Square/>Stop voice</>:<><Volume2/>Read briefing</>}</button>
    <select aria-label="Briefing language" value={lang} onChange={e=>set(e.target.value)}><option value="en">English</option><option value="ta">தமிழ்</option></select></div>
}
