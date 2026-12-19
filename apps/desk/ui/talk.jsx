import {useEffect,useRef,useState} from 'preact/hooks'
import {post} from './rooms.jsx'
import {statusAnswer} from './dot.mjs'

// An explicit, finite local conversation. Voice never enters the typed action parser.
export function Talk({rooms,projects,current,stale,runs,setTalking,append}){
  const active=useRef(null)
  const [stage,show]=useState('')
  const mic=rooms.voiceState
  const stop=()=>{
    const run=active.current
    if(!run)return
    clearTimeout(run.timer)
    active.current=null
    setTalking(false)
    show('')
    post('dictate',current.id,{start:false})
    post('speech',current.id,{text:'',lang:'en'})
  }
  const listen=()=>{
    if(!active.current||document.hidden||stale)return stop()
    active.current.phase='listen'
    show('Listening · '+(4-active.current.left)+'/3')
    post('dictate',current.id,{start:true})
  }
  function start(){
    if(active.current||mic.state!=='off'||rooms.speaking||stale)return
    setTalking(true)
    active.current={left:3,timer:setTimeout(stop,90000)}
    listen()
  }
  useEffect(()=>{
    window.addEventListener('blur',stop)
    document.addEventListener('visibilitychange',stop)
    return ()=>{
      window.removeEventListener('blur',stop)
      document.removeEventListener('visibilitychange',stop)
      stop()
    }
  },[current.id])
  useEffect(()=>{if(stale)stop()},[stale])
  useEffect(()=>{
    const run=active.current
    if(!run||run.phase!=='listen')return
    if(mic.state==='processing')show('Transcribing locally')
    if(mic.state!=='off')return
    const q=mic.text?.trim()
    if(!q||mic.error||/^(stop|cancel|நிறுத்து|போதும்|நிறுத்தவும்)[.!? ]*$/i.test(q)||/^\[.*\]$/.test(q))return stop()
    const result=statusAnswer(q,projects,current,stale,runs)
    append({q,...result})
    run.left--
    run.phase='waiting'
    show('Replying locally')
    post('speech',current.id,{text:result.body.slice(0,650),lang:'en'})
  },[mic])
  useEffect(()=>{
    const run=active.current
    if(!run)return
    if(rooms.speaking&&run.phase==='waiting')run.phase='speaking'
    else if(!rooms.speaking&&run.phase==='speaking'){
      if(run.left===0)return stop()
      listen()
    }
  },[rooms.speaking])
  return <div class="talk">
    <button class="secondary" disabled={!stage&&(stale||rooms.speaking||mic.state!=='off')} onClick={stage?stop:start}>
      {stage?'Stop conversation':'Talk to Dot'}</button>
    <p role="status">{stage||'Local status only · Tamil or English questions, English replies. Up to three 6-second recordings. Stops on silence, focus loss or after 90 seconds.'}</p>
  </div>
}
