import {useEffect,useRef,useState} from 'preact/hooks'
import {post,demo} from './rooms.jsx'
import {reduceRuns,seedRuns,ordered,canApply} from './runs.mjs'
import {sampleRuns,simulateRun} from './demo.mjs'
import {uid,taskTier} from './sessions.mjs'

export function useRuns(seed,rooms,bridge,onStart,summon){
  const [state,set]=useState(()=>seedRuns(demo?{...seed,runs:sampleRuns()}:seed))
  const latest=useRef(state),pending=useRef({}),timers=useRef({})
  const [waiting,show]=useState({}),[errors,report]=useState({}),[cooling,cool]=useState({})
  const [consent,ask]=useState(null),[notice,say]=useState(null)
  const [folder,setFolder]=useState(null)
  const [parent,remember]=useState(seed.projectFolder||'')
  function lock(key,value){
    const next={...pending.current}
    if(value)next[key]=value
    else delete next[key]
    pending.current=next
    show(next)
  }
  function error(key,message){
    report(prev=>({...prev,[key]:message}))
  }
  function clear(slot){
    if(slot&&rooms.get(slot.id)[slot.name]===slot.value)rooms.change(slot.id,{[slot.name]:''},true)
  }
  function send(packet){
    if(demo)[simulateRun(packet,latest.current.byId[packet.run])].flat().forEach(receive)
    else post(packet.type,packet.id,packet)
  }
  function receive(e){
    if(e.type==='dot'){summon();return true}
    if(e.type==='folder'){setFolder(e);return true}
    if(e.type==='error'){
      const key=e.run||Object.keys(pending.current).find(k=>{
        const task=pending.current[k]
        return task.request&&task.request===e.request||task.allow&&e.id===task.id
      })
      if(!key)return !!e.request
      const r=latest.current.byId[key],item=pending.current[key]
      if(e.id&&e.id!==(r?.project||item?.id))return true
      lock(key,null)
      error(key,e.message)
      return true
    }
    if(!['membership','run','run-gone','run-diff','models','agents-allowed'].includes(e.type))return false
    const before=latest.current,next=reduceRuns(before,e)
    if(next!==before){latest.current=next;set(next)}
    if(e.type==='membership'){
      if(!e.opened)for(const [key,item] of Object.entries(pending.current))if(item.id===e.id)lock(key,null)
      return false
    }
    if(e.type==='agents-allowed'){
      for(const [key,item] of Object.entries(pending.current))if(item.allow&&item.id===e.id){
        lock(key,{...item,allow:false})
        send(item.packet)
      }
    }
    if(e.type==='run-gone'){
      lock(e.run,null)
      const old=before.byId[e.run]
      if(old)rooms.change(old.project,{['reply_'+old.id]:'',['dot_'+old.id]:''},true)
    }
    if(e.type==='run-diff'&&pending.current[e.run]?.action==='diff'){
      if(next!==before)lock(e.run,null)
      else if(pending.current[e.run].tree===e.tree){
        lock(e.run,null)
        act('diff',next.byId[e.run])
      }
    }
    if(e.type!=='run')return true
    const r=e.run,old=before.byId[r.id]
    if(!next.byId[r.id]||next.byId[r.id].project!==r.project)return true
    if(e.request){
      const entry=Object.entries(pending.current).find(([,p])=>p.request===e.request&&p.id===r.project)
      if(entry){
        const [key,item]=entry
        lock(key,null)
        clear(item.slot)
        say({id:r.id,body:(r.state==='queued'?'Queued in ':'Started in ')+item.name+' with '+r.provider,source:key})
        onStart(item,next.byId[r.id])
        const old=item.replaces
        if(old&&!old.files.length&&!old.leftOut?.length){
          const book=rooms.get(old.project)
          if(!book['reply_'+old.id]&&!book['dot_'+old.id])act('discard',old)
        }
      }
    }
    if(next===before)return true
    const item=pending.current[r.id]
    if(item){
      if(item.action==='reply'){
        if(r.turns.length>item.turns){
          clear(item.slot)
          lock(r.id,null)
        }
      }else if(item.action==='stop'){
        if(r.state!=='working'){
          lock(r.id,null)
          if(r.state==='stopped')say({id:r.id,body:'Stopped '+r.goal})
        }
      }else if(item.action!=='diff'||r.state==='working'){
        lock(r.id,null)
        const name=next.names[r.project]
        if(item.action==='apply'&&r.state==='applied')say({id:r.id,body:'Applied to '+name})
        if(item.action==='undo'&&r.state==='review')say({id:r.id,body:'Undone. '+name+' is back as it was.'})
      }
    }
    if(old?.state==='working'&&r.state!=='working'){
      cool(prev=>({...prev,[r.id]:old}))
      clearTimeout(timers.current[r.id])
      timers.current[r.id]=setTimeout(()=>cool(prev=>{
        const updates={...prev}
        delete updates[r.id]
        return updates
      }),600)
    }
    if((r.state==='applied'||old?.state==='applied'&&r.state==='review')&&r.files.length)rooms.invalidate(r.project)
    return true
  }
  bridge.current=receive
  useEffect(()=>{
    const timer=demo&&setInterval(()=>{
      for(const r of Object.values(latest.current.byId))if(r.state==='working')receive(simulateRun({type:'tick'},r))
    },1800)
    return ()=>{clearInterval(timer);Object.values(timers.current).forEach(clearTimeout)}
  },[])
  // A planner run uses only the agent: Rust runs it read-only on the Deep tier.
  function start(p,choice,slot,origin,replaces,planner=false){
    const key=slot.id+'/'+slot.name
    if(!p||pending.current[key]||!slot.value.trim()||!latest.current.projects.includes(p.id))return
    const request=uid(),text=slot.value.trim(),packet=planner?{type:'run-planner',id:p.id,text,provider:choice.provider,request}:
      {type:'run-start',id:p.id,text,...choice,tier:taskTier(rooms.get(p.id)?.check),request}
    error(key,'')
    const item={name:p.name,id:p.id,request,slot,origin,packet,key,replaces}
    if(!demo&&!(state.allowed[p.id]||p.agentsAllowed))ask(item)
    else {lock(key,item);send(packet)}
  }
  function allow(){
    const item=consent
    ask(null)
    if(!item||!latest.current.projects.includes(item.id)||pending.current[item.key])return
    lock(item.key,{...item,allow:true})
    post('allow-agents',item.id)
  }
  function act(action,r,slot,options={}){
    const now=latest.current.byId[r?.id]
    if(action==='stop'&&now?.turns.length===r?.turns.length)r=now
    // Live updates must never swallow a Stop. Everything else acts on exactly what was shown.
    if(!r||now?.rev!==r.rev||action==='stop'&&r.state!=='working')return
    const {id:run,project:id}=r,active=pending.current[run]
    // Replies and project checks can start while their read-only diff is loading.
    if(active&&!(action==='stop'&&active.action==='reply')&&!(['reply','check'].includes(action)&&active.action==='diff'))return
    if(action==='apply'&&!canApply(r)||action==='undo'&&!r.canUndo)return
    if(action==='diff'&&(r.state==='working'||!r.files.length))return
    lock(run,{action,id,slot,turns:r.turns.length,tree:r.tree})
    error(run,'')
    send({type:'run-'+action,id,run,...(['apply','discard','undo','commit'].includes(action)?{rev:r.rev}:{}),
      ...(action==='stop'?{turn:r.turns.length}:{}),...(['apply','commit'].includes(action)?{tree:r.tree}:{}),
      ...(slot?{text:slot.value.trim()}:{}),...options})
  }
  function retry(r,p,provider,origin){
    rooms.change(p.id,{taskChoice:{provider,model:'',effort:''}},true)
    start(p,{provider,model:'',effort:''},{id:p.id,name:'retry_'+r.id,value:r.goal},origin,r)
  }
  function stopTurn(id,turn){
    const r=latest.current.byId[id]
    if(r?.turns.length===turn)act('stop',r)
  }
  const rows=ordered(Object.values(state.byId))
  const plan=(p,choice,slot,origin,replaces)=>start(p,choice,slot,origin,replaces,true)
  return {...state,rows,act,start,plan,retry,stopTurn,waiting,errors,cooling,allow,consent,cancel:()=>ask(null),notice,say,folder,parent,remember}
}
