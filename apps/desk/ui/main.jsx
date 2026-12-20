import {SetupPage} from './setup.jsx'
import {SettingsPage} from './settings.jsx'
import {BoardPage} from './board.jsx'
import {dailyDigest,linkGoalRun} from './board.mjs'
import {AddProject,TerminalPicker} from './workspace.jsx'
import {Talk} from './talk.jsx'
import {Assignment,Exercise} from './assignment.jsx'
import {render} from 'preact'
import {useState,useEffect,useRef,useLayoutEffect} from 'preact/hooks'
import {active,indicators,recent,uid} from './sessions.mjs'
import {demoState,states,needs,classify,explain,label,answer,codes,plural,attention,allowedView} from './model.mjs'
import {post,native,useRooms,focusProject,Code,Research,NewResearch,terminal,hideTerminal} from './rooms.jsx'
import {Home,queue,Consent,choiceFor,AGENTS} from './tasks.jsx'
import {Dot,DotPill} from './dot.jsx'
import {TaskPage} from './task.jsx'
import {useRuns} from './useRuns.jsx'
import {Inbox,Palette,Memory} from './desk.jsx'
import {Chat,AllChats} from './projects.jsx'
import {Sheet,IconButton,Elapsed} from './controls.jsx'
import {SquareTerminal,Inbox as Tray,Search,Folder,BookOpen,Plus,ArrowUp,ArrowUpRight,ChevronRight,GitBranch,PanelLeft,LayoutGrid,Files,Info,Settings2,TriangleAlert,Activity,X,Minus,Maximize2,Minimize2,SlidersHorizontal,FolderCog} from 'lucide-react'
import lion from './lion.svg'

const mode=document.documentElement.dataset.mode
const demo=mode==='demo', live=mode==='live'
const initial=demo?demoState():JSON.parse(document.getElementById('initial').textContent)
const desktop=native&&initial.workspaceControls
const blankWorkspace=desktop&&!initial.projects.length&&!Object.keys(initial.notebooks||{}).length
const modeName=native?'Ubuntu desktop':demo?'Sample workspace':live?'Live monitor':'Saved snapshot'
if(native&&!initial.projects.length&&!Object.keys(initial.notebooks).length){
  initial.notebooks.research_desk={title:'Research desk',mission:'Define your first question'}
}
const glyph=lion.replace(/<style>.*?<\/style>/,'').replace('<g>','<g fill="currentColor">')
const projectName=p=>p.name+(p.duplicate?' · '+p.id.slice(0,5):'')
function useFeed(){
  const [feed,setFeed]=useState(initial)
  const [stale,setStale]=useState(live&&Date.now()-initial.at>22000)
  const [log,setLog]=useState([])
  const previous=useRef(initial)
  function record(id,description,at=Date.now(),session=null){
    setLog(log=>[{id,description,at,session},...log].slice(0,60))
  }
  function accept(data){
    if(!Array.isArray(data?.projects)||(data.type!=='membership'&&(!data.projects.length||data.at<=previous.current.at)))return
    for(const p of data.projects){
      const old=previous.current.projects.find(o=>o.id===p.id)
      if(old&&(old.version!==p.version||old.error!==p.error)){
        record(p.id,p.error||(old.error?'Monitoring restored':old.conflicts&&!p.conflicts?'No unmerged paths remain':explain(p)[0]),data.at)
      }
    }
    previous.current=data
    setFeed(data);setStale(false)
  }
  useEffect(()=>{
    if(native){
      const timer=setInterval(()=>setStale(!!previous.current.projects.length&&Date.now()-previous.current.at>24000),4000)
      return ()=>clearInterval(timer)
    }
    if(!live)return
    window.arimaUpdate=accept
    let pending=null
    const tick=()=>{
      setStale(Date.now()-previous.current.at>22000)
      if(pending)return
      const tag=document.createElement('script')
      pending=tag
      tag.onload=tag.onerror=()=>{tag.remove();pending=null}
      tag.src='./monitor.js?v='+Date.now()
      document.head.appendChild(tag)
    }
    tick()
    const id=setInterval(tick,2200)
    return ()=>{clearInterval(id);pending?.remove();delete window.arimaUpdate}
  },[])
  function simulate(){
    const p=feed.projects[0]
    const next=p.conflicts?{...p,conflicts:0,modified:2,version:'resolved',files:p.files.map(f=>f.code==='UU'?{...f,code:'.M'}:f)}:initial.projects[0]
    accept({at:Math.max(feed.at+1,Date.now()),projects:[next,...feed.projects.slice(1)]})
  }
  return {feed,log,record,simulate,stale,accept,setStale}
}

const screen=demo?document.documentElement.dataset.screen||'':''
const manual=native||demo
const status=p=>p.failed&&!needs(p)?['Review failed','red']:p.running&&!needs(p)?['Running','green']:states[classify(p)]
const Mark=({p})=>p.kind==='research'?<BookOpen/>:<Folder/>
function State({p}){
  const [name,color]=status(p)
  return <span class={'state '+color}><i class="spot"/>{name}</span>
}
function Settings({p,rooms,close,record}){
  const b=rooms.books[p.id]||{}
  const opened=useRef([p.request,p.decision])
  const stale=opened.current[0]!==p.request||opened.current[1]!==p.decision
  const [form,set]=useState({mission:p.mission||'',owner:p.owner||'',request:p.request||'',instructions:b.instructions||'',ownerProfile:b.ownerProfile||''})
  const field=(name,title,n=100,long=false)=>{
    const input={value:form[name],maxLength:n,onInput:e=>set({...form,[name]:e.target.value})}
    return <label>{title}{long?<textarea rows={3} {...input}/>:<input {...input}/>}</label>
  }
  return <Sheet title={p.name+' · Settings'} close={close}>
    <form onSubmit={e=>{
      e.preventDefault()
      if(stale)return
      const {instructions,ownerProfile,...meta}=form
      if(form.request!==p.request)meta.decision=''
      rooms.change(p.id,{instructions,ownerProfile,meta:{...b.meta,...meta}},true)
      record(p.id,'Updated project settings')
      close()
    }}>
      {field('mission','Objective',180)}{field('owner','Project owner',64)}
      {field('request','Decision needed',800,true)}
      {field('instructions','Project instructions',6000,true)}
      {field('ownerProfile','Owner profile for agents',800,true)}
      <p>Profile and instructions stay in this project until you add them to a draft.</p>
      {stale&&<p role="alert" class="warning">A decision changed while you were editing. Copy any unsaved text and reopen settings.</p>}
      <div class="end"><button disabled={stale} class="primary">Save settings</button></div>
    </form>
  </Sheet>
}
function Jobs({p,visit}){
  return <div class="options jobs">
    {p.signals.attention.map(s=><button key={s.id} onClick={()=>visit(p.id,s.id)}><TriangleAlert class="red"/><span class="truncate">{s.title} · Review failed</span><ChevronRight class="push"/></button>)}
    {p.signals.jobs.map(m=><button key={m.batch+m.by} onClick={()=>visit(p.id,m.session)}><i class="spot green"/><span class="truncate">{m.by} · {m.title}</span><span class="push"><Elapsed at={m.at}/></span></button>)}
  </div>
}
function Evidence({p,rooms,close,visit,open,record,simulate,stale}){
  const [check,set]=useState(null)
  const file=p.files.find(f=>codes.has(f.code))
  const [issue,next]=explain(p)
  const valid=check&&check.request===p.request&&check.version===p.version&&!stale
  function decide(){
    if(!valid)return
    const decision=check.choice+' · '+check.request
    rooms.change(p.id,{meta:{...rooms.books[p.id]?.meta,decision,request:''}},true)
    record(p.id,decision)
    close()
  }
  return <Sheet kind="drawer" title={projectName(p)} close={close}>
    <State p={p}/>
    <h3>{issue}</h3><p>{next}</p>
    <Jobs p={p} visit={visit}/>
    {p.request&&classify(p)!=='review'&&<p>Also awaiting a decision · {p.request}</p>}
    {manual&&classify(p)==='review'&&(check?<div class="confirm">
      <strong>{check.choice}</strong><p>{valid?'This records your decision locally. No agent will run.':'The project changed or monitoring stopped. Review the latest request.'}</p>
      <div class="line"><button class="primary" disabled={!valid} onClick={decide}>Record decision</button><button class="quiet" onClick={()=>set(null)}>Cancel</button></div>
    </div>:<div class="line">{['Approve','Decline'].map(choice=><button class={choice==='Approve'?'primary':'secondary'} disabled={stale} onClick={()=>set({choice,request:p.request,version:p.version})}>{choice}</button>)}</div>)}
    {p.decision&&<p>Recorded locally · {p.decision}</p>}
    {p.branch&&<section class="paths-detail">
      <div class="line"><GitBranch/><span class="truncate">{p.branch}</span><code class="push">{p.head}</code></div>
      {p.files.map(f=><button disabled={!manual} key={f.path} onClick={()=>open(p,'files',f.path)}><code class={codes.has(f.code)?'red':''}>{f.path}</code><small>{label(f.code)}</small></button>)}
      {p.total>p.files.length&&<p>{p.total-p.files.length} more changes</p>}
    </section>}
    <div class="line footer-actions"><button class="secondary" onClick={()=>open(p,file&&manual?'files':'tasks',file?.path)}>{file&&manual?'Open conflict':'Open project'}<ArrowUpRight/></button>
      {demo&&p.id==='atlas'&&<button class="quiet" onClick={simulate}>{p.conflicts?'Simulate resolution':'Reset conflict'}</button>}</div>
  </Sheet>
}
const SETUP_KEY='arima_setup_done_v1'
const setupDone=()=>{try{return localStorage.getItem(SETUP_KEY)==='1'}catch{return false}}
const markSetupDone=()=>{try{localStorage.setItem(SETUP_KEY,'1')}catch{}}

function App(){
  const {feed,stale,accept,setStale,log,record,simulate}=useFeed()
  const bridge=useRef(),target=useRef(),surface=useRef(),lastEsc=useRef(),previous=useRef(),liveTicket=useRef('')
  const rooms=useRooms(initial,record,accept,setStale,bridge)
  const caps=initial.screenTools
  const items=[...feed.projects,...rooms.research]
  const projects=items.map(p=>{
    const signals=indicators(rooms.books[p.id])
    return {...p,...rooms.books[p.id]?.meta,signals,running:signals.jobs.length,failed:signals.attention.length,
      duplicate:items.some(x=>x.name===p.name&&x.id!==p.id)}
  })
  const first=['approval','check'].includes(screen)?'folio':['notebook','sources','report'].includes(screen)?'research_market':projects[0]?.id
  const entry=['files','terminal','preview'].includes(screen)?'files':
    ['branch','chat','compare','compose','agents','review','message','new-branch'].includes(screen)?'chat':
    ['sources','notebook','report','memory'].includes(screen)?'notebook':['tasks','settings'].includes(screen)?'tasks':
    ['chats','assignment'].includes(screen)?'chats':['task','check','working'].includes(screen)?'task':
    (blankWorkspace&&!setupDone()&&!screen)?'setup':'home'
  const [route,setRoute]=useState({id:first,view:entry,start:entry==='notebook'?screen:'',example:screen,
    run:screen==='working'?'sample0':screen==='check'?'sample2':'sample1'})
  const [modal,setModal]=useState(['evidence','approval'].includes(screen)?'evidence':
    ['new','settings','assignment','exercise','memory','palette','inbox','add'].includes(screen)?screen:'')
  const [dot,setDot]=useState(screen==='dot')
  const [seed,setSeed]=useState(null),[drawer,setDrawer]=useState(false)
  const [expanded,expand]=useState(entry==='home'||entry==='setup'?null:first)
  const [look,setInspect]=useState(first)
  const [collapsed,collapse]=useState(false),[narrow,resize]=useState(window.innerWidth<=920)
  const [position,place]=useState(()=>Object.values(rooms.books).map(b=>b.dotPosition).filter(Boolean).sort((a,b)=>b.at-a.at)[0]?.side||'center')
  const [maximized,setMaximized]=useState(false)
  const [avatar,setAvatarState]=useState(()=>initial.avatar||{corner:'br',size:'medium',colour:'ice',words:false,voice:'Kore'})
  const [extensions,setExtensions]=useState(()=>initial.extensions||{skills:[],plugins:[],mcp:[]})
  const [liveDot,setLiveDot]=useState(()=>({active:false,phase:'',status:'',error:'',liveKey:!!caps?.liveKey,feed:[],lastReply:'',avatarShown:false}))
  const [,tick]=useState(0)
  const current=projects.find(p=>p.id===route.id)||projects[0],key=current?.id
  const inspected=projects.find(p=>p.id===look)||current
  const view=current?allowedView(route.view,current):(['setup','settings'].includes(route.view)?route.view:'home')
  const closed=narrow||view==='files'||collapsed
  const s=current&&active(rooms.books[key])
  const desk=useRuns(initial,rooms,bridge,(item,r)=>{
    const linked=item.slot.goal&&linkGoalRun(rooms.get(item.id).board,item.slot.goal,r.id)
    if(linked)rooms.change(item.id,{board:linked},true)
    // A model picked for one big task must not carry over to the next small one.
    if(item.slot.name==='taskDraft'&&(item.packet.model||item.packet.effort))rooms.change(item.id,{taskChoice:{provider:item.packet.provider,model:'',effort:''}},true)
    if(route===item.origin&&!dot&&!modal&&!drawer)visitRun(r)
  },()=>setDot(true))
  const waiting=queue(projects,rooms.books,desk.rows)
  const run=view==='task'&&desk.byId[route.run]?.project===key?desk.byId[route.run]:null
  const close=()=>{setModal('');setDrawer(false);setSeed(null);setDot(false)}
  function open(p,v,start=''){
    const id=p?.id
    if(native&&key&&(key!==id||v==='home'))hideTerminal(key)
    if(!v)v=p.kind==='research'?'notebook':'tasks'
    if(v==='tasks'||v==='notebook')expand(id)
    previous.current=null
    setRoute({view:v,id,start})
    close()
  }
  function visitRun(r,focusReply=false){
    if(!r||!projects.some(p=>p.id===r.project))return
    if(native&&key!==r.project)hideTerminal(key)
    if(view!=='task')previous.current={route:view==='home'||view==='tasks'?route:{view:'tasks',id:r.project},top:surface.current?.scrollTop||0}
    setRoute({view:'task',id:r.project,run:r.id,focusReply})
    close()
  }
  function back(){
    const prev=previous.current
    previous.current=null
    setRoute(prev?.route||{view:'tasks',id:key})
    requestAnimationFrame(()=>{if(surface.current)surface.current.scrollTop=prev?.top||0})
  }
  function move(side,save){
    place(side)
    if(save&&key&&manual)rooms.change(key,{dotPosition:{side,at:Date.now()}},true)
  }
  function tool(p,kind,draft){
    if(kind==='dot'||kind==='studio'){close();setDot(true);return}
    if(kind==='about'){
      if(route.view!=='settings')previous.current={route,top:surface.current?.scrollTop||0}
      close();setRoute({id:p?.id||key,view:'settings',section:draft?.section||'General'});return
    }
    if(p&&key!==p.id&&!['inbox','add'].includes(kind))open(p)
    setDot(false);setDrawer(false);setSeed(draft||null);setModal(kind)
    if(kind==='add')rooms.setError('')
  }
  const add=()=>tool(current,'add')
  const inspect=p=>{setDot(false);setInspect(p.id);setModal('evidence')}
  const go=(v,start='')=>open(current,v,start)
  const visit=(id,sid)=>{rooms.select(id,sid);open(projects.find(p=>p.id===id),'chat')}
  function dispatch({p,s,n,r}){
    if(r)return visitRun(r)
    if(n)return tool(p,'memory')
    if(s)return visit(p.id,s.id)
    inspect(p)
  }
  Object.assign(desk,{projects,rooms,route,desktop,stale,visit:visitRun,full:desk.rows.filter(r=>r.state==='working').length>=4,
    accounts:p=>tool(p,'about',{section:'Accounts'}),
    sampleProject:name=>{
      const id=uid(),p={id,name,branch:'main',files:[],conflicts:0,total:0,version:id}
      rooms.receive({type:'membership',opened:true,book:{},id,at:Date.now(),projects:[...feed.projects,p],runs:desk.rows})
    }})
  rooms.visible.current=view==='chat'&&!modal&&!drawer&&!dot?key+'/'+s.id:null
  useEffect(()=>{if(key)focusProject(key)},[key])
  useEffect(()=>{
    const timer=setInterval(()=>tick(i=>i+1),60000)
    const resizeWindow=()=>{resize(window.innerWidth<=920);setDrawer(false)}
    window.addEventListener('resize',resizeWindow)
    return ()=>{clearInterval(timer);window.removeEventListener('resize',resizeWindow)}
  },[])
  useLayoutEffect(()=>{
    lastEsc.current=null
    if(surface.current)surface.current.scrollTop=0
    if(route.focus)surface.current?.querySelector?.('textarea')?.focus()
    else if(!dot&&!modal&&!route.focusReply)surface.current?.focus?.({preventScroll:true})
  },[route])
  useEffect(()=>{
    const read=()=>{if(!document.hidden&&rooms.visible.current&&s?.unread)rooms.select(key,s.id)}
    read()
    window.addEventListener('visibilitychange',read)
    return ()=>window.removeEventListener('visibilitychange',read)
  },[s?.id,s?.unread,modal,drawer,view,dot])
  useEffect(()=>{
    const event=rooms.membership
    if(!event)return
    if(event.opened){
      const added=projects.find(p=>p.id===event.id)
      if(added){
        if(seed?.task){rooms.change(added.id,{taskDraft:seed.task},true);if(!seed.research)rooms.change(key,{dotDraft:''},true)}
        record(added.id,'Project opened');open(added);setRoute({id:added.id,view:'tasks',focus:true})}
    }else if(route.id===event.id)open(projects[0],'home')
  },[rooms.membership])
  useEffect(()=>{if(view==='task'&&!run)back()},[run,view])
  useEffect(()=>{
    const onStudio=({detail:e})=>{
      if(typeof e.liveKey==='boolean')setLiveDot(old=>({...old,liveKey:e.liveKey}))
      if(!liveTicket.current||liveTicket.current!==e.ticket)return
      if(e.arimaops_request){
        const req=e.arimaops_request
        const targetProj=projects.find(q=>req.project&&q.name.toLowerCase().includes(req.project.toLowerCase()))||current
        if(req.action==='takeover'){
          const digest=dailyDigest(projects,rooms.books,desk.rows)
          const item=digest.nextPending
          const proj=(item&&projects.find(q=>q.id===item.project))||targetProj
          if(proj&&item){
            const provider=AGENTS.includes(req.agent||item.provider)?(req.agent||item.provider):choiceFor(rooms,proj).provider
            const prompt=item.kind==='goal'?item.title:`Continue and resolve: ${item.title}`
            const slot={id:proj.id,name:'dotDraft',value:prompt,change:()=>{}}
            desk.start(proj,{provider,model:'',effort:''},slot,'dot')
          }
        }else if(targetProj&&req.prompt){
          const provider=AGENTS.includes(req.agent)?req.agent:choiceFor(rooms,targetProj).provider
          const slot={id:targetProj.id,name:'dotDraft',value:req.prompt,change:()=>{}}
          desk.start(targetProj,{provider,model:'',effort:''},slot,'dot')
        }
      }
      setLiveDot(old=>{
        const feed=[...old.feed]
        if(e.you)feed.push({who:'you',text:e.you})
        if(e.step)feed.push({who:'step',text:e.step})
        if(e.reply)feed.push({who:'d',text:e.reply})
        if(e.she)feed.push({who:'d',text:e.she})
        return {
          ...old,
          active:!e.end,
          phase:e.end?'':(e.phase||old.phase),
          status:e.end?'':(e.status||old.status),
          error:e.error||(e.end?'':old.error),
          lastReply:e.she||e.reply||old.lastReply,
          avatarShown:e.end?false:(e.phase?true:old.avatarShown),
          feed:feed.slice(-60)
        }
      })
      if(e.end)liveTicket.current=''
    }
    const onAvatar=({detail:e})=>{if(e.avatar)setAvatarState(e.avatar)}
    const onExt=({detail:e})=>{if(e.extensions)setExtensions(e.extensions)}
    const onWin=({detail:e})=>{if(typeof e.maximized==='boolean')setMaximized(e.maximized)}
    window.addEventListener('arima-studio',onStudio)
    window.addEventListener('arima-avatar',onAvatar)
    window.addEventListener('arima-extensions',onExt)
    window.addEventListener('arima-window',onWin)
    return ()=>{
      window.removeEventListener('arima-studio',onStudio)
      window.removeEventListener('arima-avatar',onAvatar)
      window.removeEventListener('arima-extensions',onExt)
      window.removeEventListener('arima-window',onWin)
    }
  },[projects,current])
  const liveActions={
    start:()=>{
      if(liveTicket.current)return
      const id=uid()
      liveTicket.current=id
      setLiveDot(old=>({...old,active:true,phase:'sharing',status:'Starting Live Dot…',error:'',feed:[],avatarShown:true}))
      post('studio',key||'dot',{ticket:id,op:'live_start'})
    },
    stop:()=>{post('studio',key||'dot',{op:'stop'});setLiveDot(old=>({...old,status:'Stopping…'}))},
    speak:()=>post('studio',key||'dot',{op:'live_talk'}),
    ask:words=>{
      setLiveDot(old=>({...old,feed:[...old.feed,{who:'you',text:words}].slice(-60)}))
      post('studio',key||'dot',{op:'live_ask',words})
    },
    setKey:()=>{
      const id=uid()
      liveTicket.current=id
      post('studio',key||'dot',{ticket:id,op:'live_key'})
    },
    toggleAvatar:()=>{
      setLiveDot(old=>{
        const next=!old.avatarShown
        post('studio',key||'dot',{op:next?'avatar_show':'avatar_hide'})
        return {...old,avatarShown:next}
      })
    }
  }
  const setAvatar=(patch,show=false)=>{
    setAvatarState(old=>({...old,...patch}))
    post('studio',key||'dot',{op:'avatar_set',patch,show})
  }
  const sendExt=payload=>post('extensions',key||'dot',payload)
  const openFolder=desktop?()=>post('open-project',key||'dot'):null
  useEffect(()=>{
    function cancel(){lastEsc.current=null}
    function keys(e){
      if(e.isComposing||e.repeat)return
      if(e.key!=='Escape')cancel()
      if((e.ctrlKey||e.metaKey)&&e.shiftKey&&e.key.toLowerCase()==='d'&&manual&&!document.querySelector('dialog[open]')){
        e.preventDefault();setDot(true);return
      }
      if(e.ctrlKey&&(e.code==='Space'||e.key===' ')){
        e.preventDefault()
        if(!desk.consent)setDot(!dot)
      }else if(e.key==='Escape'&&!desk.consent){
        // A fast second Esc can arrive before the closed panel re-renders. Check it first.
        const first=lastEsc.current
        cancel()
        if(first&&Date.now()-first.at<=1000){
          e.preventDefault();e.stopPropagation();desk.stopTurn(first.id,first.turn)
        }else if(dot){
          e.preventDefault();e.stopPropagation()
          const row=target.current
          if(row)lastEsc.current={id:row.id,turn:row.turns.length,at:Date.now()}
          setDot(false)
        }
      }else if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){
        e.preventDefault()
        if(!document.querySelector?.('dialog[open]'))setModal('palette')
      }
    }
    window.addEventListener('keydown',keys,true)
    window.addEventListener('blur',cancel)
    window.addEventListener('pointerdown',cancel,true)
    return ()=>{window.removeEventListener('keydown',keys,true);window.removeEventListener('blur',cancel);window.removeEventListener('pointerdown',cancel,true)}
  })
  const [toast,notify]=useState(null)
  useEffect(()=>{
    if(!desk.notice)return
    notify(desk.notice)
    const timer=setTimeout(()=>notify(null),4500)
    return ()=>clearTimeout(timer)
  },[desk.notice])
  const palette=()=>tool(current,'palette')
  const about=()=>tool(current,'about')
  const rail=<>
    <button class={'navlink'+(view==='home'?' current':'')} onClick={()=>go('home')}><LayoutGrid/>Home</button>
    {(!setupDone()||view==='setup')&&<button class={'navlink'+(view==='setup'?' current':'')} onClick={()=>{setDrawer(false);setRoute({id:key,view:'setup'})}}><SlidersHorizontal/>Setup</button>}
    <button class={'navlink'+(view==='settings'?' current':'')} onClick={()=>{
      if(route.view!=='settings')previous.current={route,top:surface.current?.scrollTop||0}
      setDrawer(false);setRoute({id:key,view:'settings',section:'General'})
    }}><Settings2/>Settings</button>
    {narrow&&<button class="navlink" onClick={palette}><Search/>Quick open</button>}
    <div class="rail-head">Projects{manual&&<IconButton label="Add a project" action={add} extra="push"><Plus/></IconButton>}</div>
    <nav class="project-index">{projects.map(p=>{
      const latest=recent(rooms.books[p.id]).slice(0,5),show=expanded===p.id
      return <div key={p.id}><div class="projectrow"><button class={'navlink'+(p.id===key&&view!=='home'?' current':'')} title={projectName(p)} onClick={()=>{expand(p.id);open(p)}}>
      <Mark p={p}/><span class="truncate">{projectName(p)}</span>
      {attention(p)||p.running||p.signals.unread?<i class={'spot push '+(attention(p)?'amber':p.running?'green':'cyan')}
        aria-label={attention(p)?'Needs attention':p.running?'Running':'Unread'}/>:null}
    </button>
      {!!latest.length&&<button aria-label={(show?'Collapse':'Expand')+' chats for '+projectName(p)} aria-expanded={show} class="icon" onClick={()=>expand(show?null:p.id)}><ChevronRight/></button>}
      </div>
      {show&&!!latest.length&&<div class="recents">{latest.map(c=><button key={c.id} class={'navlink'+(key===p.id&&view==='chat'&&s.id===c.id?' current':'')} onClick={()=>visit(p.id,c.id)}><span class="truncate">{c.title}</span>{c.unread&&<i class="spot cyan"/>}</button>)}<button class="navlink" onClick={()=>{setDrawer(false);open(p,'chats')}}>All chats…</button></div>}
    </div>})}</nav>
    {rooms.phone!=='off'&&<button class="quiet green" onClick={about}>Phone sharing active</button>}
  </>
  const props={p:current,rooms,go,visit,stale,inspect,memory:()=>tool(current,'memory'),prepare:data=>tool(current,'assignment',data),
    fromResearch:task=>tool(current,'add',{task,research:true}),screen:route.example,start:route.start,plan:()=>tool(current,'assignment')}
  const tabs=current?.kind==='research'?[['board','Board'],['chats','Chats'],['notebook','Notes']]:[['tasks','Tasks'],['board','Board'],['chats','Chats'],['files','Files'],['notebook','Notes']]
  const menu=<IconButton label={closed?'Show projects':'Collapse sidebar'} action={()=>narrow||view==='files'?setDrawer(true):collapse(!collapsed)}><PanelLeft/></IconButton>
  const isChromePage=['home','setup','settings'].includes(view)
  const dragWindow=e=>{
    if(!desktop||e.button!==0)return
    if(e.target.closest('button,input,select,a,.dot-pill'))return
    if(e.detail===2)post('window',key||'dot',{op:'maximize'})
    else post('window',key||'dot',{op:'drag'})
  }
  const takeoverPending=item=>{
    if(!item)return
    const proj=projects.find(q=>q.id===item.project)||current
    if(!proj)return
    if(proj.kind==='research'){open(proj,'board');return}
    // Fill the task composer instead of starting a paid run in one click.
    const provider=AGENTS.includes(item.provider)?item.provider:choiceFor(rooms,proj).provider
    rooms.change(proj.id,{taskDraft:item.kind==='goal'?item.title:`Continue and resolve: ${item.title}`,taskChoice:{provider,model:'',effort:''}},true)
    setRoute({id:proj.id,view:'home'})
  }
  return <div class="app">
    <header class={'titlebar dock-'+position+(desktop?' frameless':'')} onPointerDown={dragWindow}>
      <div class="brand">{menu}{!narrow&&<><span dangerouslySetInnerHTML={{__html:glyph}}/>ArimaOps</>}</div>
      <DotPill desk={desk} count={waiting.length} toggle={()=>setDot(!dot)} position={position} move={move} liveDot={liveDot}/>
      <div class="utilities">
        <button class="icon" aria-label="Inbox" title="Inbox" onClick={()=>tool(current,'inbox')}><Tray/>{!!waiting.length&&<b>{waiting.length}</b>}</button>
        {!narrow&&<><IconButton label="Quick open" action={palette}><Search/></IconButton>
          <IconButton label={desktop?'Workspace settings':modeName} action={about}>{desktop?<Settings2/>:<Info/>}</IconButton></>}
        {desktop&&<div class="win-controls">
          <button class="icon win-btn" aria-label="Minimize window" onClick={()=>post('window',key||'dot',{op:'minimize'})}><Minus/></button>
          <button class="icon win-btn" aria-label={maximized?'Restore window':'Maximize window'} onClick={()=>post('window',key||'dot',{op:'maximize'})}>{maximized?<Minimize2/>:<Maximize2/>}</button>
          <button class="icon win-btn win-close" aria-label="Close window" onClick={()=>post('window',key||'dot',{op:'close'})}><X/></button>
        </div>}
      </div>
    </header>
    <div class="workspace">
    {!closed&&<aside class="rail">{rail}</aside>}
    <main>
      {/* Inside a chat the back button returns to Chats, which shows the tabs. */}
      {!isChromePage&&view!=='chat'&&<div class="topbar">
        <button class="project-title truncate" onClick={()=>open(current)}>{projectName(current)}</button>
        <nav class="underline">{tabs.map(([v,text])=><button class={v===(view==='chat'?'chats':view==='task'?'tasks':view)?'on':''} onClick={()=>go(v)} key={v}>{text}</button>)}</nav>
        <div class="push line">
          {desktop&&<button class="quiet terminal-button" aria-label="Project terminal" title="Project terminal and agents" onClick={()=>setModal('terminals')}><SquareTerminal/><span>Terminal</span></button>}
          {manual&&<IconButton label="Project settings" action={()=>setModal('settings')}><FolderCog/></IconButton>}
        </div>
      </div>}
      {stale&&<div role="alert" class="warning">Monitor disconnected · Last known status</div>}
      {rooms.error&&modal!=='add'&&<div role="alert" class="warning line">{rooms.error}<IconButton extra="push" label="Dismiss error" action={()=>rooms.setError('')}><X/></IconButton></div>}
      <div ref={surface} tabIndex="-1" class={'surface '+view+'-view'}>
        {view==='setup'?<SetupPage {...{projects,current,rooms,caps,liveDot,avatar,setAvatar,extensions,sendExt,add,openFolder}} setLiveKey={liveActions.setKey} startLive={liveActions.start} finish={()=>{markSetupDone();setRoute({id:key,view:'home'})}}/>:
          view==='settings'?<SettingsPage key={route.section||'General'} runs={desk.rows} {...{projects,current,rooms,caps,liveDot,avatar,setAvatar,extensions,sendExt,add,openFolder}} section={route.section} setLiveKey={liveActions.setKey} startLive={liveActions.start} openSetup={()=>setRoute({id:key,view:'setup'})} close={back}/>:
          view==='home'||view==='tasks'?<Home key={view==='home'?'home':key} desk={desk} p={view==='tasks'?current:null} selected={key} choose={id=>setRoute({id,view:'home'})} takeover={takeoverPending} waiting={waiting} {...{inspect,open,add,visit,dispatch}} inbox={()=>tool(current,'inbox')}/>:
          view==='board'?<BoardPage key={key} p={current} rooms={rooms} desk={desk} openRun={visitRun}/>:
          view==='task'?run&&<TaskPage key={run.id} desk={desk} r={run} p={current} back={back} focusReply={route.focusReply}/>:
          view==='chats'?<AllChats key={key} {...props}/>:view==='chat'?<Chat key={key+s.id} {...props}/>:
          view==='files'?<Code key={key+route.start} {...props}/>:<Research key={key+route.start} {...props}/>}
      </div>
    </main>
    </div>
    {toast&&!dot&&desk.byId[toast.id]&&toast.id!==run?.id&&<div class="receipt" role="status"><button class="truncate" onClick={()=>visitRun(desk.byId[toast.id])}>{toast.body}</button>{desk.byId[toast.id].canUndo&&view!=='task'&&<button class="quiet" onClick={()=>desk.act('undo',desk.byId[toast.id])}>Undo</button>}<IconButton label="Dismiss" action={()=>notify(null)}><X/></IconButton></div>}
    {drawer&&<Sheet title="Navigation" kind="mobile-rail" close={close}><div class="rail">{rail}</div></Sheet>}
    {modal==='inbox'&&<Inbox queue={waiting} {...{dispatch,close,log,projects,visit,inspect}}/>}
    {modal==='memory'&&current&&<Memory p={current} rooms={rooms} seed={seed?.body} close={close}/>}
    {modal==='palette'&&<Palette {...{desk,projects,current,rooms,visit,open,close}} tools={kind=>tool(current,kind)}/>}
    {modal==='assignment'&&current&&<Assignment seed={seed} p={current} rooms={rooms} close={close} go={go}/>}
    {modal==='exercise'&&current&&<Exercise p={current} rooms={rooms} close={close}/>}
    {modal==='evidence'&&inspected&&<Evidence key={inspected.id} p={inspected} {...{rooms,visit,open,record,close,stale,simulate}}/>}
    {modal==='new'&&<NewResearch cancel={close} create={title=>open({id:rooms.create(title)},'notebook','brief')}/>}
    {modal==='settings'&&current&&<Settings p={current} {...{rooms,close,record}}/>}
    {modal==='add'&&<AddProject {...{desk,rooms,current,close,seed}} research={()=>setModal('new')}/>}
    {desktop&&modal==='terminals'&&<TerminalPicker {...{rooms,current,close}}/>}
    {!desktop&&modal==='about'&&<Sheet title={modeName} close={close}>
      <p>{demo?'All projects and replies here are fictional. Refresh to reset. No services are contacted.':'Open ArimaOps Desk for live tasks and terminals.'}</p>
    </Sheet>}
    {dot&&current&&<Dot {...{desk,current,position,move,target,tool,open,caps,liveDot,liveActions}} focus={run} queue={waiting} close={()=>setDot(false)}/>}
    {desk.consent&&<Consent desk={desk}/>}
  </div>
}
render(<App/>,document.getElementById('app'))
