import {useState} from 'preact/hooks'
import {FolderOpen,Plus,KeyRound,Sparkles,Plug,BookOpen,RefreshCw,Check,ArrowRight,Mic,Eye,EyeOff,Trash2} from 'lucide-react'
import {Accounts} from './accounts.jsx'
import {post} from './rooms.jsx'

const CORNERS=[['tl','Top left'],['tr','Top right'],['bl','Bottom left'],['br','Bottom right']]
const SIZES=[['small','Small'],['medium','Medium'],['large','Large']]
const COLOURS=[['ice','Ice blue','#4cc9ff,#1f6dff'],['film','Amber & teal','#ff9a4d,#17a9d8'],['mint','Mint','#3dffc8,#1a86f0'],['gold','Gold','#ffcf6b,#ff6a2c']]
const VOICES=[['Kore','Kore','Firm, clear'],['Aoede','Aoede','Breezy'],['Leda','Leda','Youthful'],['Sulafat','Sulafat','Warm']]

export function AvatarControls({avatar,setAvatar,caps,liveDot,onStartLive}){
  const update=(patch,show=false)=>{
    setAvatar(patch,show)
  }
  return <div class="avatar-panel">
    <div class="line wrap">
      <button type="button" class="secondary" onClick={()=>post('studio','dot',{op:'avatar_show'})}><Eye/>Show Dot avatar</button>
      <button type="button" class="quiet" onClick={()=>post('studio','dot',{op:'avatar_hide'})}><EyeOff/>Hide</button>
      {caps?.live&&onStartLive&&<button type="button" class="primary push" disabled={!liveDot?.liveKey} onClick={onStartLive}><Mic/>Start Live Dot</button>}
    </div>
    <p>{caps?.avatar?'Transparent click-through hologram overlay with live lip-sync, moods and subtitles.':'Stage the D presence binary alongside ArimaOps to show the hologram overlay.'}</p>
    <div class="setting-grid">
      <div class="field-block"><span>Screen corner</span><div class="seg">{CORNERS.map(([v,l])=><button type="button" key={v} aria-pressed={(avatar.corner||'br')===v} onClick={()=>update({corner:v},true)}>{l}</button>)}</div></div>
      <div class="field-block"><span>Avatar size</span><div class="seg">{SIZES.map(([v,l])=><button type="button" key={v} aria-pressed={(avatar.size||'medium')===v} onClick={()=>update({size:v},true)}>{l}</button>)}</div></div>
      <div class="field-block"><span>Light colour</span><div class="swatch-row">{COLOURS.map(([v,l,g])=><button type="button" key={v} class="swatch" aria-label={l} aria-pressed={(avatar.colour||'ice')===v} style={{background:'linear-gradient(135deg,'+g+')'}} onClick={()=>update({colour:v},true)}/>)}</div></div>
      <div class="field-block"><span>Voice (Gemini Live)</span><div class="seg">{VOICES.map(([v,l])=><button type="button" key={v} aria-pressed={(avatar.voice||'Kore')===v} onClick={()=>update({voice:v},false)}>{l}</button>)}</div></div>
    </div>
    <label class="toggle-line"><input type="checkbox" checked={!!avatar.words} onChange={e=>update({words:e.target.checked},true)}/>Show live subtitles under Dot</label>
  </div>
}

export function ExtensionsPanel({extensions,sendExt,compact=false}){
  const [sName,setSName]=useState(''),[sDesc,setSDesc]=useState(''),[sText,setSText]=useState('')
  const [mName,setMName]=useState(''),[mKind,setMKind]=useState('stdio'),[mTarget,setMTarget]=useState(''),[mArgs,setMArgs]=useState('[]')
  const [err,setErr]=useState('')
  const skills=extensions?.skills||[],plugins=extensions?.plugins||[],mcp=extensions?.mcp||[]
  function addMcp(e){
    e.preventDefault()
    try{
      const args=mKind==='stdio'?JSON.parse(mArgs||'[]'):[]
      if(!Array.isArray(args))throw new Error('Arguments must be a JSON array.')
      setErr('')
      sendExt({op:'add_mcp',name:mName.trim(),transport:mKind,target:mTarget.trim(),args})
      setMName('');setMTarget('');setMArgs('[]')
    }catch(ex){setErr(ex.message)}
  }
  return <div class="ext-panel">
    <div class="line">
      <p>Auto-discovered from <code>~/.agents</code>, <code>~/.claude</code>, <code>~/.codex</code> and <code>~/.gemini</code>. Credentials and secrets are never read.</p>
      <button type="button" class="secondary push" onClick={()=>sendExt({op:'scan'})}><RefreshCw/>Re-scan</button>
    </div>
    {err&&<p class="warning" role="alert">{err}</p>}
    <section class="ext-group">
      <h3><BookOpen/>Skills ({skills.filter(s=>s.enabled).length}/{skills.length} active)</h3>
      {!skills.length&&<p>No local skills discovered yet.</p>}
      <div class="ext-list">{skills.map(s=><div class="ext-row" key={s.id}>
        <label class="toggle-line"><input type="checkbox" checked={!!s.enabled} onChange={e=>sendExt({op:'toggle_skill',id:s.id,enabled:e.target.checked})}/>
          <span><strong>{s.name}</strong><small>{s.source}{s.description?' · '+s.description:''}</small></span></label>
        {s.custom&&<button type="button" class="icon" aria-label={'Remove skill '+s.name} onClick={()=>sendExt({op:'remove_skill',name:s.name})}><Trash2/></button>}
      </div>)}</div>
      {!compact&&<form class="ext-add" onSubmit={e=>{e.preventDefault();if(!sName.trim()||!sText.trim())return;sendExt({op:'add_skill',name:sName.trim(),description:sDesc.trim(),text:sText.trim()});setSName('');setSDesc('');setSText('')}}>
        <div class="ext-fields"><input placeholder="Skill name" maxLength={64} value={sName} onInput={e=>setSName(e.target.value)}/>
          <input placeholder="Short description (optional)" maxLength={200} value={sDesc} onInput={e=>setSDesc(e.target.value)}/></div>
        <textarea rows="2" placeholder="Instructions for Dot…" maxLength={4000} value={sText} onInput={e=>setSText(e.target.value)}/>
        <div><button type="submit" class="secondary" disabled={!sName.trim()||!sText.trim()}><Plus/>Add skill</button></div>
      </form>}
    </section>
    <section class="ext-group">
      <h3><Plug/>MCP servers ({mcp.filter(m=>m.enabled).length}/{mcp.length} enabled for Dot)</h3>
      {!mcp.length&&<p>No MCP servers discovered yet.</p>}
      <div class="ext-list">{mcp.map(m=><div class="ext-row" key={m.id}>
        <label class="toggle-line"><input type="checkbox" checked={!!m.enabled} onChange={e=>sendExt({op:'toggle_mcp',id:m.id,enabled:e.target.checked})}/>
          <span><strong>{m.name}</strong><small>{m.source} · {m.transport} · {m.target}</small></span></label>
        {m.custom&&<button type="button" class="icon" aria-label={'Remove MCP server '+m.name} onClick={()=>sendExt({op:'remove_mcp',name:m.name})}><Trash2/></button>}
      </div>)}</div>
      {!compact&&<form class="ext-add" onSubmit={addMcp}>
        <div class="ext-fields">
          <input placeholder="Server name" maxLength={60} value={mName} onInput={e=>setMName(e.target.value)}/>
          <select aria-label="MCP transport" value={mKind} onChange={e=>setMKind(e.target.value)}><option value="stdio">Local · stdio</option><option value="https">HTTPS</option></select>
        </div>
        <input placeholder={mKind==='stdio'?'/absolute/path/to/server':'https://example.org/mcp'} maxLength={2048} value={mTarget} onInput={e=>setMTarget(e.target.value)}/>
        {mKind==='stdio'&&<input placeholder='Arguments JSON array, e.g. ["--stdio"]' value={mArgs} onInput={e=>setMArgs(e.target.value)}/>}
        <div><button type="submit" class="secondary" disabled={!mName.trim()||!mTarget.trim()}><Plus/>Add MCP server</button></div>
      </form>}
    </section>
    <section class="ext-group">
      <h3><Sparkles/>Plugins ({plugins.length} discovered)</h3>
      {!plugins.length?<p>No local plugins found in <code>~/.gemini/config/plugins</code>, <code>~/.claude/plugins</code>, or <code>~/.codex/plugins</code>.</p>:
        <div class="chip-grid">{plugins.map(p=><span class="ext-chip" key={p.id}>{p.name}<small>{p.source}{p.skills?' · '+p.skills+' skills':''}</small></span>)}</div>}
    </section>
  </div>
}

export function SetupPage({projects,current,rooms,caps,liveDot,avatar,setAvatar,extensions,sendExt,add,openFolder,setLiveKey,startLive,finish}){
  const [step,setStep]=useState(0)
  const folders=projects.filter(p=>p.kind!=='research')
  const steps=[
    ['Folders',FolderOpen],
    ['Logins & Keys',KeyRound],
    ['Dot & Avatar',Sparkles],
    ['MCP & Skills',Plug]
  ]
  return <div class="inner setup-page">
    <header class="heading">
      <div>
        <h1>Set up ArimaOps & Dot</h1>
        <p>Connect your project folders, sign in to agents, choose Dot’s hologram avatar, and pick which MCP servers and skills she uses live.</p>
      </div>
      <button type="button" class="primary" onClick={finish}>Finish setup<ArrowRight/></button>
    </header>
    <nav class="setup-steps" aria-label="Setup steps">
      {steps.map(([label,Icon],i)=><button type="button" key={label} aria-pressed={step===i} class={'setup-step'+(step===i?' on':'')} onClick={()=>setStep(i)}>
        <Icon/><span>{i+1}. {label}</span>{i<step&&<Check class="push green"/>}
      </button>)}
    </nav>
    <section class="setup-card">
      {step===0&&<>
        <h2>Project folders</h2>
        <p>Add existing Git repositories or create a new project folder. Dot and coding agents use these workspaces.</p>
        <div class="line wrap">
          <button type="button" class="primary" onClick={add}><Plus/>Add project</button>
          {openFolder&&<button type="button" class="secondary" onClick={openFolder}><FolderOpen/>Open Git folder</button>}
        </div>
        {!folders.length?<p class="empty-inline">No project folders connected yet.</p>:
          <div class="ext-list">{folders.map(p=><div class="ext-row" key={p.id}><strong>{p.name}</strong><small class="push">{p.branch||'Git'}</small></div>)}</div>}
      </>}
      {step===1&&<>
        <h2>Logins & Gemini Live key</h2>
        <div class="key-box">
          <div>
            <strong>Gemini Live API key</strong>
            <small>{liveDot?.liveKey?'Configured — Dot can listen and speak live.':'Required for Dot’s live voice and screen control.'}</small>
          </div>
          <button type="button" class={liveDot?.liveKey?'secondary':'primary'} onClick={setLiveKey}><KeyRound/>{liveDot?.liveKey?'Change Gemini key':'Set Gemini key'}</button>
        </div>
        {rooms.accounts&&current?<Accounts {...{current,rooms}}/>:<p>Provider logins are managed in the native desktop app.</p>}
      </>}
      {step===2&&<>
        <h2>Dot voice & digitalized woman avatar</h2>
        <AvatarControls {...{avatar,setAvatar,caps,liveDot,onStartLive:()=>{finish();startLive()}}}/>
      </>}
      {step===3&&<>
        <h2>MCP servers, plugins & skills</h2>
        <ExtensionsPanel {...{extensions,sendExt}} compact/>
      </>}
    </section>
    <div class="line end setup-nav">
      {step>0&&<button type="button" class="secondary" onClick={()=>setStep(step-1)}>Back</button>}
      {step<3?<button type="button" class="primary push" onClick={()=>setStep(step+1)}>Next<ArrowRight/></button>:
        <button type="button" class="primary push" onClick={finish}>Go to Home<ArrowRight/></button>}
    </div>
  </div>
}
