import {useEffect,useState} from 'preact/hooks'
import {Check,RefreshCw,Plus,ArrowUpRight,Trash2,UserRound} from 'lucide-react'
import {post} from './rooms.jsx'
import {activity,count,profileKey,projectAccount,providerName,tokens} from './accounts.mjs'

const states={keyringBlocked:'Keyring unavailable',signedIn:'Signed in',signedOut:'Signed out',unchecked:'Not checked',unknown:'Couldn’t verify',missing:'CLI missing'}
const status=p=>p.checking?'Checking…':states[p.state]||states.unknown
const when=time=>new Date(time).toLocaleString([],{month:'short',day:'numeric',hour:'2-digit',minute:'2-digit'})
const act=(id,op,p,extra={})=>post('account',id,{op,provider:p?.provider,profile:p?.id,...extra})

export function AccountPicker({data,id,to,choices,change,configure,format,routed,limited}){
  if(!data?.profiles?.length||!to.length)return null
  return <div class="send-as">
    <span><UserRound/>Send as</span>
    {to.map(name=>{
      const options=data.profiles.filter(p=>p.provider===name)
      const selected=options.find(p=>p.id===choices[name])
      const def=projectAccount(data,id,name)
      return <label key={name}>{to.length>1&&name}
        {options.length>1||!selected?<select aria-label={name+' account for this request'} value={choices[name]}
            onChange={e=>change(name,e.target.value)}>
          {!selected&&<option disabled value={choices[name]}>Select account</option>}
          {options.map(p=><option value={p.id} key={p.id}>{p.label}{p.id===def?' · default':''}</option>)}
        </select>:<b>{selected.label}</b>}
        {!routed&&data.models?.[id]?.[name]&&<small class="model-id">{data.models[id][name]}</small>}
        {def!==choices[name]&&<small class="cyan">Once</small>}
        {selected&&(limited?.(name)?<small class="amber">Limited</small>:<small class={selected.state==='signedIn'&&!selected.checking?'green':'amber'}>{status(selected)}</small>)}
      </label>
    })}
    <button class="quiet push" onClick={format}>Reply format</button>
    <button class="quiet" onClick={configure}>Manage accounts</button>
  </div>
}

const setup={
  Claude:{cli:'claude',methods:{browser:'Claude subscription',sso:'Organization SSO',console:'Anthropic Console · API billing'},
    storage:'Separate Claude configuration, sessions and login.'},
  Codex:{cli:'codex',methods:{browser:'ChatGPT in browser',device:'Device code'},
    storage:'Separate Codex home with file-based credentials.'},
  Copilot:{cli:'copilot',methods:{browser:'GitHub in browser',device:'GitHub device code'},
    storage:'Separate Copilot home and sessions. The CLI uses the desktop credential store when available.'},
  Antigravity:{cli:'agy',methods:{browser:'Google in browser',manual:'Copy link and enter code'},
    storage:'Google tokens stay in a private file in this profile, separate from the desktop keyring.'}
}

function AgentSetting({name,current,data}){
  const model=data.models?.[current.id]?.[name]||''
  const [draft,setDraft]=useState(model)
  const profiles=data.profiles.filter(p=>p.provider===name)
  const profile=profiles.find(p=>p.id===projectAccount(data,current.id,name))
  const version=data.versions?.[name]
  return <form class="account-group" onSubmit={e=>{
    e.preventDefault()
    act(current.id,'model',{provider:name},{model:draft.trim()})
  }}>
    <div class="line"><strong>{providerName(name)}</strong><small>{setup[name].cli} {version}</small>
      <small class="push truncate">{profile?.label} · {profile?status(profile):'Unavailable'}</small></div>
    <label class="model-field">Chat model
      <input value={draft} aria-label={name+' chat model'} placeholder="CLI default" maxLength={96}
        onInput={e=>setDraft(e.target.value)}/>
      <button type="submit" class="secondary" aria-label={'Save '+name+' model'} disabled={draft.trim()===model}>Save</button>
    </label>
    {model&&<small class="model-id">Saved · {model}</small>}
  </form>
}

export function Agents({current,rooms}){
  const data=rooms.accounts
  return <>
    <h2>Agents for {current.name}</h2>
    <p>Use the exact model ID your CLI accepts. Clear and save to use its default. A task assignment takes priority.</p>
    {Object.keys(setup).map(name=><AgentSetting key={JSON.stringify([current.id,name,data.models?.[current.id]?.[name]])}
      {...{name,current,data}}/>)}
    <footer>These choices apply to managed chats and comparisons. Native terminals use their own settings. ArimaOps never retries with another model.</footer>
  </>
}

function AccountGroup({name,profiles,current,data}){
  const [adding,setAdding]=useState(false),[label,setLabel]=useState('')
  const [method,setMethod]=useState('browser')
  const def=projectAccount(data,current.id,name)
  const missing=profiles[0]?.state==='missing'
  const {cli,methods,storage}=setup[name]
  const version=data.versions?.[name]
  const duplicate=profiles.some(p=>p.label.toLowerCase()===label.trim().toLowerCase())
  useEffect(()=>{setAdding(false);setLabel('')},[profiles.length])
  return <section class="account-group">
    <div class="line"><strong>{providerName(name)}</strong>
      <small>{cli}{version?' '+version:''}</small>
      {!missing&&<button class="quiet push" disabled={data.networkBlocked} aria-label={'Add '+name+' account'} onClick={()=>setAdding(!adding)}><Plus/>Add account</button>}
    </div>
    {!missing&&(adding||profiles.some(p=>!['signedIn','keyringBlocked','missing'].includes(p.state)))&&
      <label class="signin-method">Sign-in method
        <select aria-label={name+' sign-in method'} value={method} onChange={e=>setMethod(e.target.value)}>
          {Object.entries(methods).map(([value,label])=><option value={value}>{label}</option>)}
        </select>
      </label>}
    {adding&&<form class="new-account" onSubmit={e=>{
      e.preventDefault()
      if(!duplicate&&label.trim())act(current.id,'add',{provider:name},{label:label.trim(),method})
    }}>
      <label>Account name<input autoFocus aria-label={name+' account name'} maxLength="32" value={label} placeholder="Work or Personal" onInput={e=>setLabel(e.target.value)}/></label>
      {duplicate?<p class="amber">Choose a different name for this provider.</p>:<p>{storage} Your default stays the same.</p>}
      <div class="end"><button type="button" class="quiet" onClick={()=>setAdding(false)}>Cancel</button>
        <button disabled={!label.trim()||duplicate||data.networkBlocked} class="primary">Create and sign in</button></div>
    </form>}
    {profiles.map(p=><div class="account-row" key={p.id}>
      <span class="identity"><b>{p.label}{p.login&&" · "+p.login}</b>
        <small title={p.checked?'Checked '+when(p.checked):''}><i class={'spot '+(p.state==='signedIn'?'green':'amber')}/>{status(p)}</small>
      </span>
      <div class="line controls">
        {def===p.id?<small class="cyan"><Check/>Default</small>:p.state==='signedIn'&&
          <button class="quiet" disabled={p.checking} aria-label={'Use '+name+' '+p.label+' by default'} onClick={()=>act(current.id,'default',p)}>Use by default</button>}
        {!missing&&(name==='Copilot'&&p.state==='signedIn'&&['gh-cli','env'].includes(p.authType)?
          <small>{p.authType==='gh-cli'?'Managed by gh':'Environment login'}</small>:p.state==='signedIn'?<button class="quiet" disabled={p.checking} aria-label={'Sign out of '+name+' '+p.label}
          onClick={()=>act(current.id,'logout',p)}>Sign out</button>:
          ['keyringBlocked','unknown','unchecked'].includes(p.state)?
            <button class="secondary" disabled={p.checking} onClick={()=>act(current.id,'check',p)}>Check again</button>:
            <button class="secondary" disabled={p.checking||data.networkBlocked} aria-label={'Sign in to '+name+' '+p.label}
              onClick={()=>act(current.id,'login',p,{method})}>Sign in<ArrowUpRight/></button>)}
      </div>
      {p.id!=='system'&&<button class="icon" aria-label={'Remove '+name+' '+p.label} disabled={p.checking} onClick={()=>act(current.id,'forget',p)}><Trash2/></button>}
      {p.state==='keyringBlocked'&&<small class="account-help amber">The CLI cannot read your desktop keyring. Check from an unlocked session or add a separate account.</small>}
      {p.state==='unknown'&&<small class="account-help amber">The CLI did not confirm a login. Check the installation before trying again.</small>}
    </div>)}
    {missing&&<p>Install <code>{cli}</code> and restart ArimaOps.</p>}
  </section>
}

export function Accounts({current,rooms}){
  const data=rooms.accounts,profiles=data?.profiles||[]
  return <>
    <div class="line"><h2>Provider logins</h2>
      <button class="quiet push" disabled={profiles.some(p=>p.checking)} onClick={()=>act(current.id,'refresh')}><RefreshCw/>Check logins</button></div>
    <p>System uses your CLI login. Defaults apply to <strong>{current.name}</strong>. You can switch for one request in chat.</p>
    {data.networkBlocked&&<p role="alert" class="warning">Network sockets are blocked in this session. Open ArimaOps from Applications to sign in or send. Local work remains available.</p>}
    {[...new Set(profiles.map(p=>p.provider))].map(n=><AccountGroup key={n} name={n} profiles={profiles.filter(p=>p.provider===n)} current={current} data={data}/>)}
    <footer>Sign-in status comes from the CLI. It does not verify network access or available quota. Enter codes only in the provider window.</footer>
  </>
}

function Quota({p,id,counts,github}){
  const cli=p.provider==='Claude',google=p.provider==='Antigravity'
  const account=p
  if(github)p={...p,...github,label:[github.login,github.plan].filter(Boolean).join(' · ')||'GitHub',checking:github.checking}
  return <section class="account-group limits">
    <div class="line"><strong>{p.provider} · {p.label}</strong><small class="push">{counts?.count||0} requests</small></div>
    {counts&&<small>{counts.done} answered · {counts.failed} failed · {counts.cancelled} stopped{counts.mean!==null?' · '+counts.mean+'s avg':''}{counts.measured>0&&' · '+measure(counts)}</small>}
    {github&&<small>System · {status(account)}{account.login&&' · '+account.login}. Limits use the active GitHub CLI login.</small>}
    {github?.login&&account.login&&github.login.toLowerCase()!==account.login.toLowerCase()&&
      <p class="warning">These limits belong to {github.login}. The agent uses {account.login}.</p>}
    {p.limits?.map((w,i)=><div key={i} class="quota">
      <div class="line"><span>{w.label}</span><b class={'push '+(w.used>=90?'amber':'')}>{w.used}% used</b></div>
      <progress max="100" value={w.used} aria-label={w.label+' used'}/>
      {w.reset&&<small>{w.reset<=Date.now()?'Reset time passed · refresh':'Resets '+when(w.reset)}</small>}
    </div>)}
    {!!p.unlimited?.length&&<small>{p.unlimited.join(' and ')} · unlimited</small>}
    {p.error&&<p class="warning">{p.error}</p>}
    <div class="line controls">
      <small>{p.checking?'Checking…':!github&&p.state!=='signedIn'?status(p):
        cli?'Type /usage in the CLI':p.limits?.length||p.unlimited?.length?'Checked '+when(p.updated):p.updated?'Limits unavailable':'Limits not checked'}</small>
      {(github||p.state==='signedIn')&&!p.checking&&<>
        {!cli&&<button class="quiet push" disabled={p.checking} onClick={()=>act(id,'limits',p)}>Read limits</button>}
        {(cli||google)&&<button class={'quiet'+(cli?' push':'')} disabled={p.checking} onClick={()=>act(id,'native-usage',p)}>Open CLI<ArrowUpRight/></button>}
      </>}
    </div>
  </section>
}

const measure=c=>c?.measured?count(c.tokens)+' tokens measured'+(c.hour5?' · '+count(c.hour5)+' in the last 5 hours':''):''
export function Usage({current,rooms,runs}){
  const [days,setDays]=useState(7),[scope,setScope]=useState('')
  const {total:t,rows,groups}=activity({...rooms.history,...rooms.books},scope,days,Date.now(),runs)
  const profiles=rooms.accounts?.profiles||[]
  return <>
    <div class="line usage-filters">
      <select aria-label="Usage projects" value={scope} onChange={e=>setScope(e.target.value)}>
        <option value="">All projects</option><option value={current.id}>{current.name}</option>
      </select>
      <select aria-label="Usage period" value={days} onChange={e=>setDays(Number(e.target.value))}>
        <option value="1">Last 24 hours</option><option value="7">Last 7 days</option><option value="30">Last 30 days</option>
      </select>
    </div>
    <div class="usage-totals">{[[t.count,'Requests'],[t.done,'Answered'],[t.failed,'Failed'],[t.limited,'Limited']].map(([n,title])=>
      <div key={title}><b>{n}</b><small>{title}</small></div>)}</div>
    {t.count>0&&<small>{t.cancelled} stopped{t.mean!==null?' · '+t.mean+'s average duration':''}{t.measured>0&&' · '+measure(t)}</small>}
    <p>The last 250 chat attempts per project, plus every finished task turn. Tokens are shown only where the agent reported them. Limited requests count as failures. Terminals and trials are excluded.</p>
    <h2>Subscription limits</h2><p>Provider limits cover the whole account. Reading them may contact the provider.</p>
    {profiles.map(p=><Quota key={profileKey(p.provider,p.id)} id={current.id} p={p}
      github={p.provider==='Copilot'&&p.id==='system'&&rooms.accounts?.copilot}
      counts={groups.get(profileKey(p.provider,p.id))}/> )}
    <h2>Recent requests</h2>
    {!rows.length&&<p>No managed requests in this period.</p>}
    {rows.slice(0,8).map((row,i)=><div class="line setting-row" key={i}>
      <span class="truncate">{row.by} · {row.task?'Task':row.accountLabel||'System'}{row.usage&&' · '+count(tokens(row.usage))+' tokens'}</span>
      <small class="push">{when(row.at)}</small><small class={row.status==='done'?'green':'amber'}>{row.limited?'Limited':row.status}</small>
    </div>)}
  </>
}
