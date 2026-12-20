export const providerName=name=>name==='Antigravity'?'Google · Antigravity':name==='Copilot'?'GitHub · Copilot':name
export const profileKey=(name,id='system')=>name+'/'+id
export const projectAccount=(data,id,name)=>data?.defaults?.[id]?.[name]||'system'
export function selection(data,id,recipients,overrides={}){
  return Object.fromEntries(recipients.map(name=>[name,overrides[name]||projectAccount(data,id,name)]))
}
// Each finished task turn counts as one request, like a chat attempt.
const turns=r=>r.turns.filter(t=>t.finished).map((t,i,all)=>{
  const bad=['failed','interrupted'].includes(t.outcome)
  return {by:r.provider,account:r.account,at:t.at,ms:t.finished-t.at,task:true,usage:t.usage,project:r.project,
    status:bad?'failed':t.outcome==='stopped'?'cancelled':'done',limited:bad&&i===all.length-1&&/^Usage limit reported/.test(r.error||'')}
})
export const tokens=u=>(u?.input||0)+(u?.output||0)
export function activity(books,scope,days,now=Date.now(),runs=[]){
  const since=now-days*86400000
  const rows=Object.entries(books).filter(([id])=>!scope||id===scope)
    .flatMap(([id,book])=>(book.attempts||[]).map(a=>({...a,project:id})))
    .concat(runs.filter(r=>!scope||r.project===scope).flatMap(turns))
    .filter(a=>a.at>=since&&a.at<=now&&a.by).sort((a,b)=>b.at-a.at)
  function summarize(list){
    const times=list.filter(a=>Number.isFinite(a.ms)&&a.ms>=0)
    return {count:list.length,done:list.filter(a=>a.status==='done').length,
      failed:list.filter(a=>a.status==='failed').length,cancelled:list.filter(a=>a.status==='cancelled').length,
      limited:list.filter(a=>a.limited).length,
      // Tokens are only the numbers the CLIs reported (input + output); requests without them add nothing.
      measured:list.filter(a=>a.usage).length,tokens:list.reduce((n,a)=>n+tokens(a.usage),0),
      hour5:list.filter(a=>a.at>=now-5*36e5).reduce((n,a)=>n+tokens(a.usage),0),
      mean:times.length?Math.round(times.reduce((total,a)=>total+a.ms,0)/times.length/100)/10:null}
  }
  const buckets=new Map()
  for(const row of rows){
    const k=profileKey(row.by,row.account)
    if(!buckets.has(k))buckets.set(k,[])
    buckets.get(k).push(row)
  }
  return {total:summarize(rows),rows,groups:new Map([...buckets].map(([k,v])=>[k,summarize(v)]))}
}
export const count=n=>n>=1e6?(n/1e6).toFixed(1)+'M':n>=1e3?Math.round(n/1e3)+'k':String(n)
// The busiest usage window still open in a saved reading, which the 20% reserve holds back at 80%.
export const used=(limits=[],now=Date.now())=>limits.filter(w=>Number.isFinite(w.used)&&(!w.reset||w.reset>now)).reduce((m,w)=>Math.max(m??0,w.used),null)
