import {uid} from './sessions.mjs'

const patches={
  csv:['src/export/csv.ts','  return cells.join(",") + "\\n"','  return cells.map(quote).join(",") + "\\n"'],
  form:['app/contact/page.tsx','    <textarea name="message" />','    <textarea name="message" required />'],
  docs:['README.md','# Field Notes','# Field Notes · Setup']
}
export function sampleDiff(r){
  const [path,a,b]=patches[r.sample]
  return 'diff --git a/'+path+' b/'+path+'\n--- a/'+path+'\n+++ b/'+path+'\n@@ -1 +1 @@\n-'+a+'\n+'+b
}
function finish(r,state,reply,failed=false){
  const now=Date.now(),done=state==='review'||state==='applied'
  const turns=r.turns.slice()
  if(!turns.at(-1).finished)turns[turns.length-1]={...turns.at(-1),finished:now,outcome:state,reply}
  return {...r,turns,state,phase:'',canUndo:state==='applied',
    files:done?[{path:patches[r.sample][0],change:'modified',added:1,removed:1}]:[],tree:uid(),
    check:done?{command:'npm test',ok:!failed,at:now,output:failed?'FAIL contact.test.tsx\nExpected the error message to remain visible.':'12 tests passed in 0.8s'}:null}
}
function start(p,id=uid()){
  const now=Date.now()
  return {id,rev:1,project:p.id,provider:p.provider,model:p.model,effort:p.effort,account:'system',goal:p.text,created:now,updated:now,
    state:'working',phase:'preparing',sample:p.id==='folio'?'form':p.id==='atlas'?'csv':'docs',
    error:'',steps:[],files:[],tree:'',leftOut:[],check:null,turns:[{text:p.text,at:now,reply:''}]}
}
export function sampleRuns(){
  return [
    ['atlas','Keep CSV exports streaming','working','Codex'],
    ['atlas','Quote CSV fields containing commas','review','Claude','Updated **csv.ts** to escape each field before joining the row.'],
    ['folio','Require a message on the contact form','review','Codex','Added the required field. The retry case still needs attention.',true],
    ['docs','Clarify the setup guide','applied','Claude','Updated the setup heading.'],
    ['memory','Explain how recent decisions are ranked','answered','Codex','Decisions are sorted by date, newest first.'],
    ['nova','Check the tablet navigation labels','answered','Claude','All four labels match the desktop navigation.']
  ].map(([id,text,state,provider,reply,failed],i)=>{
    const r=start({id,text,provider,model:'',effort:''},'sample'+i)
    r.turns[0].at=r.created=r.updated-=i*360000
    if(!i)return r
    if(state!=='answered')r.steps.push({id:uid(),turn:0,text:'Edited '+patches[r.sample][0],ok:true,kind:'edit'})
    const result=finish(r,state,reply,failed)
    result.turns[0].finished=r.updated+43000
    return result
  })
}
export function simulateRun(packet,r){
  const {type,request,run}=packet
  if(type==='run-start')return {type:'run',request,run:start(packet)}
  if(type==='run-gone'||type==='run-discard')return {type:'run-gone',run}
  if(type==='run-diff')return {type,run,tree:r.tree,diff:sampleDiff(r)}
  let next
  if(type==='run-stop')next=finish(r,'stopped','')
  if(type==='run-apply'||type==='run-undo')next={...r,state:type==='run-apply'?'applied':'review',canUndo:type==='run-apply'}
  if(type==='run-reply'||type==='run-check'){
    const turns=r.turns.map(t=>t.finished?t:{...t,finished:Date.now(),outcome:'stopped'})
    if(packet.text)turns.push({text:packet.text,at:Date.now(),reply:''})
    next={...r,turns,state:'working',phase:packet.text?'thinking':'checking',check:null,canUndo:false}
  }
  if(type==='tick'){
    const turn=r.turns.length-1,n=r.steps.filter(s=>s.turn===turn).length
    const path=patches[r.sample][0]
    const stages=[['search','Searched for imports'],['note','Read '+path],['edit','Edited '+path],['command','Ran npm test']]
    if(r.phase==='checking')next=finish(r,'review','Updated `'+path+'`. Ready for review.')
    else{
      const [kind,text]=stages[n%4]
      const steps=[...r.steps,{id:uid(),turn,kind,text,ok:true,at:Date.now()}].slice(-200)
      next={...r,steps,phase:n>=(r.id==='sample0'&&!turn?35:3)?'checking':'thinking'}
    }
  }
  return {type:'run',run:{...next,rev:r.rev+1,updated:Date.now()}}
}
