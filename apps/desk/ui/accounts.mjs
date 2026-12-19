export const providerName=name=>name==='Antigravity'?'Google · Antigravity':name==='Copilot'?'GitHub · Copilot':name
export const profileKey=(name,id='system')=>name+'/'+id
export const projectAccount=(data,id,name)=>data?.defaults?.[id]?.[name]||'system'
export function selection(data,id,recipients,overrides={}){
  return Object.fromEntries(recipients.map(name=>[name,overrides[name]||projectAccount(data,id,name)]))
}
export function activity(books,scope,days,now=Date.now()){
  const since=now-days*86400000
  const rows=Object.entries(books).filter(([id])=>!scope||id===scope)
    .flatMap(([id,book])=>(book.attempts||[]).map(a=>({...a,project:id})))
    .filter(a=>a.at>=since&&a.at<=now&&a.by).sort((a,b)=>b.at-a.at)
  function summarize(list){
    const times=list.filter(a=>Number.isFinite(a.ms)&&a.ms>=0)
    return {count:list.length,done:list.filter(a=>a.status==='done').length,
      failed:list.filter(a=>a.status==='failed').length,cancelled:list.filter(a=>a.status==='cancelled').length,
      limited:list.filter(a=>a.limited).length,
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
