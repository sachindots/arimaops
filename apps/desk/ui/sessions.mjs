// Project notes and sources are shared locally. Messages, jobs and consent stay per chat.
import {formats} from './replies.mjs'
export const uid=()=>Date.now().toString(36)+Math.random().toString(36).slice(2,10)
export function session(title='New chat',parent=null,id=uid(),draft=''){
  return {id,title,parent,draft,messages:[],updated:Date.now(),to:[],unread:false}
}
export function upgrade(book={}){
  if(book.sessions?.length)return book
  const {messages=[],draft='',...rest}=book
  const first=session(messages.length?'Original discussion':'New chat',null,'main',draft)
  first.messages=messages
  first.unread=messages.some(failed)
  first.unreadFailure=first.unread
  first.updated=0
  return {...rest,current:first.id,sessions:[first]}
}
export function active(book){
  const b=upgrade(book)
  return b.sessions.find(s=>s.id===b.current)||b.sessions[0]
}
export function replaceSession(book,id,fn){
  const b=upgrade(book)
  return {...b,sessions:b.sessions.map(s=>s.id===id?fn(s):s)}
}
export function switchSession(book,id){
  const b=upgrade(book)
  if(!b.sessions.some(s=>s.id===id))return b
  return {...replaceSession(b,id,s=>({...s,unread:false,unreadFailure:false})),current:id}
}
export function createSession(book,item){
  const b=upgrade(book)
  if(item.parent&&!b.sessions.some(s=>s.id===item.parent))throw Error('Parent chat unavailable')
  const initial=b.sessions[0]
  const empty=b.sessions.length===1&&initial.id==='main'&&!initial.messages.length&&!initial.draft&&!initial.updated&&!item.parent
  return {...b,current:item.id,sessions:[...(empty?[]:b.sessions),item]}
}
export const running=s=>s.messages.filter(m=>m.status==='pending')
export const failed=m=>['failed','interrupted'].includes(m.status)
export function recent(book){
  const sessions=upgrade(book).sessions
  const parents=new Set(sessions.map(s=>s.parent))
  return sessions.filter(s=>s.updated||s.messages.length||s.draft||s.parent||parents.has(s.id))
    .sort((a,b)=>b.updated-a.updated)
}
export function tree(book,query='',filter='all'){
  const list=recent(book),children=new Map()
  for(const s of list){
    const key=s.parent||null
    if(!children.has(key))children.set(key,[])
    children.get(key).push(s)
  }
  const q=query.trim().toLowerCase(),seen=new Set()
  function descend(parent,depth){
    return (children.get(parent)||[]).flatMap(s=>{
      if(seen.has(s.id))return []
      seen.add(s.id)
      const nested=descend(s.id,depth+1)
      const ok=(!q||s.title.toLowerCase().includes(q)||s.messages.some(m=>m.text.toLowerCase().includes(q)))&&
        (filter==='all'||(filter==='running'&&running(s).length)||(filter==='unread'&&s.unread))
      return ok||nested.length?[{s,depth},...nested]:[]
    })
  }
  return descend(null,0)
}
export function append(s,items){
  const messages=[...s.messages,...items]
  // Keep every unfinished request and its prompt, even in long conversations.
  const jobs=new Set(messages.filter(m=>m.status==='pending').map(m=>m.batch))
  const keep=messages.filter((m,i)=>i>=messages.length-100||jobs.has(m.batch))
  const first=items.find(m=>m.by==='You'&&m.to!=='Local note')
  // Reply-format instructions are added to the draft but never name the chat.
  const named=first&&Object.values(formats).reduce((t,f)=>t.split(f).join(''),first.text).replace(/\s+/g,' ').trim().slice(0,64)
  const title=s.title==='New chat'&&named?named:s.title
  return {...s,title,updated:Date.now(),messages:keep}
}
export const attached=text=>/^(Reference document|Project instructions) · /m.test(text)
export const TIERS=['quick','standard','deep']
// A free local rule: short plain asks are Quick, long or fix/review/research work is Deep.
export function tierOf(text,routeTask,hasAttachment){
  if(text.length>4000||['fix','review','research'].includes(routeTask))return 'deep'
  return text.length<=400&&!text.includes('```')&&!hasAttachment?'quick':'standard'
}
// Task length says little, so a cheap tier needs a project check to catch a bad attempt.
export const taskTier=check=>check?'quick':'standard'
export function sent(book,event){
  const sid=event.session
  return replaceSession(book,sid,s=>{
    if(s.messages.some(m=>m.batch===event.batch))return s
    const at=Date.now()
    const messages=[{by:'You',...(s.retryOf&&s.fresh&&event.to.length===1?{retryOf:s.retryOf}:{}),...(event.tier?{tier:event.tier}:{}),text:event.body,to:event.to.join(' + '),batch:event.batch,at},
      ...event.to.map(by=>({by,model:event.models?.[by],account:event.accounts?.[by]||'system',accountLabel:event.labels?.[by],status:'pending',route:event.route||null,text:'Waiting for a response…',at,batch:event.batch}))]
    if(event.judge)messages.push({by:'Judge',judge:event.judge,account:event.accounts?.[event.judge],accountLabel:event.judge,at,batch:event.batch,text:'Waiting for all answers…',status:'pending'})
    return {...append(s,messages),retryOf:null,tier:null,draft:s.draft===event.body?'':s.draft}
  })
}
export function reply(book,event,visible=false){
  return replaceSession(book,event.session,s=>{
    const slot=s.messages.findIndex(m=>m.status==='pending'&&m.by===event.provider&&m.batch===event.batch)
    if(slot<0)return s
    const messages=s.messages.slice()
    messages[slot]={...messages[slot],status:event.status,text:event.text,finished:Date.now(),...(event.usage?{usage:event.usage}:{})}
    return {...s,messages,updated:Date.now(),unread:!visible||s.unread,unreadFailure:!!s.unreadFailure||(!visible&&failed(event))}
  })
}
export function indicators(book){
  const chats=recent(book)
  const jobs=chats.flatMap(s=>running(s).map(m=>({session:s.id,title:s.title,...m})))
  const attention=chats.filter(s=>s.unread&&s.unreadFailure)
  return {jobs,attention,unread:chats.filter(s=>s.unread).length}
}
export function context(s){
  return s.messages.filter(m=>m.to!=='Local note'&&(!m.status||m.status==='done')).slice(-6).map(m=>m.by+': '+m.text).join('\n\n')
}

// Match replies to the request that actually produced them. Do not combine independent turns.
export function setsOfReplies(messages){
  const groups=new Map()
  for(const message of messages){
    if(!message.batch)continue
    if(!groups.has(message.batch))groups.set(message.batch,{batch:message.batch,answers:[]})
    const group=groups.get(message.batch)
    if(message.by==='You'){group.question=message.text;if(message.retryOf)group.retryOf=message.retryOf}
    else if(message.judge)group.judge=message
    else group.answers.push(message)
  }
  // Preserve the transcript and the original question. Only replace a failed slot on an explicit retry.
  for(const retry of groups.values()){
    const original=groups.get(retry.retryOf)
    if(!original||original.question!==retry.question||original.answers.length<2||retry.answers.length!==1)continue
    const answer=retry.answers[0]
    const slot=original.answers.findIndex(m=>m.by===answer.by&&['failed','interrupted','cancelled'].includes(m.status))
    if(slot>=0)original.answers[slot]=answer
  }
  return [...groups.values()].filter(g=>g.question&&g.answers.length>=2)
}

// A draft-only edit crosses the desktop bridge without any message history.
export function delta(old={},book){
  const fields={},chats={},drafts={}
  for(const [name,value] of Object.entries(book)){
    if(name!=='sessions'&&old[name]!==value)fields[name]=value
  }
  const prior=new Map((old.sessions||[]).map(s=>[s.id,s]))
  for(const s of book.sessions||[]){
    const prev=prior.get(s.id)
    prior.delete(s.id)
    if(prev===s)continue
    const {draft='',...row}=s
    if(!prev||Object.keys(row).some(k=>prev[k]!==row[k]))chats[s.id]=row
    if(!prev||prev.draft!==draft)drafts[s.id]=draft
  }
  return {fields,chats,drafts,removed:[...prior.keys()]}
}

export function continuity(s){
  if(s.to?.length!==1||s.route?.task==='review')return ''
  const who=s.to[0]
  const pairs=[]
  for(const m of s.messages){
    if(!m.batch||m.to!==who||m.by!=='You'||attached(m.text))continue
    const reply=s.messages.find(a=>a.batch===m.batch&&a.by===who&&a.status==='done'&&(a.account||'system')===(s.accounts?.[who]||'system'))
    if(!reply)continue
    const exchange='You\n'+m.text+'\n\n'+who+'\n'+reply.text
    pairs.push(exchange)
  }
  const selected=[]
  for(const pair of pairs.slice(-2).reverse()){
    if([pair,...selected].join('\n\n').length>5000)break
    selected.unshift(pair)
  }
  return selected.join('\n\n')
}
export function outgoing(s){
  const history=!s.fresh&&continuity(s)
  return history?'Previous conversation (background only)\n'+history+'\n\nCurrent request\n'+s.draft:s.draft
}
const agentNames={claude:'Claude',codex:'Codex',agy:'Antigravity',antigravity:'Antigravity',copilot:'Copilot'}
const names='claude|codex|agy|antigravity|copilot'
// A whole leading run of tags (`@claude @codex `) picks the recipients; the text after it is the message.
export const mention=new RegExp('^(?:@(?:'+names+')(?:\\s+|$))+','i')
export function tagged(text){
  const run=mention.exec(text)
  if(!run||!/\s$/.test(run[0]))return {draft:text}
  const to=[...new Set([...run[0].matchAll(/@(\w+)/g)].map(m=>agentNames[m[1].toLowerCase()]))]
  return {to,draft:text.slice(run[0].length)}
}
// A tag after the first word stays plain text. These are the agents it names that are not recipients yet.
export function mentioned(text,to=[]){
  const rest=text.slice(mention.exec(text)?.[0].length||0)
  return [...new Set([...rest.matchAll(new RegExp('(?<![\\w@])@('+names+')(?![\\w-])','gi'))].map(m=>agentNames[m[1].toLowerCase()]))].filter(n=>!to.includes(n))
}
// The saved `to` is the old "A + B" string or a list; Local notes were never sent to anyone.
export const sentTo=m=>m.to&&m.to!=='Local note'?[].concat(m.to).join(' + ').split(' + ').join(' · '):''
// Characters ÷ 4 for every request: one per recipient, plus the combined review.
export const estimate=(chars,agents,judge)=>Math.round(chars/4*(agents+(judge?1:0)))
export function sends(books,since){
  const mine=Object.values(books).flatMap(b=>upgrade(b).sessions.flatMap(s=>s.messages)).filter(m=>m.by==='You'&&m.batch&&m.at>=since)
  return {total:mine.length,quick:mine.filter(m=>m.tier==='quick').length}
}
export function titleFor(goal,book){
  const base=goal.trim().split('\n')[0].slice(0,64).trim()
  const names=new Set((book?.sessions||[]).map(s=>s.title))
  let title=base,n=2
  while(names.has(title))title=base+' · '+n++
  return title
}
