import {useState,useEffect} from 'preact/hooks'
import {Accounts,Agents,Usage} from './accounts.jsx'
import {projectAccount} from './accounts.mjs'
import {Sheet} from './controls.jsx'
import {post} from './rooms.jsx'
import {BookOpen,FolderOpen,FolderPlus,SquareTerminal,Smartphone,ChevronRight,Unplug} from 'lucide-react'

export function AddProject({current,rooms,close,research,desk,seed}){
  const [name,type]=useState(seed?.name||''),[folder,setFolder]=useState(desk.parent)
  const [error,warn]=useState('')
  const [previous]=useState(desk.folder)
  useEffect(()=>{if(desk.folder&&desk.folder!==previous)setFolder(desk.folder.path)},[desk.folder])
  function create(e){
    e.preventDefault()
    if(rooms.opening||!name.trim())return
    if(/[\\/]/.test(name)||name.startsWith('.')||name!==name.trim())return warn('Choose a name without path separators or leading dots or spaces.')
    warn('')
    rooms.setError('')
    desk.remember(folder)
    if(desk.desktop)post('create-project',current.id,{name,folder})
    else desk.sampleProject(name)
  }
  return <Sheet title="Add project" close={close} kind="workspace-sheet add-project">
    <form onSubmit={create}>
      {seed?.research&&<p>The research brief and report will open as an unsent first task. Review the text before starting.</p>}
      <label>Project name<input data-focus aria-label="Project name" value={name} onInput={e=>{type(e.target.value);warn('');rooms.setError('')}}/></label>
      <label>Folder<div class="line"><input aria-label="Folder" value={folder} placeholder="~/Projects" onInput={e=>setFolder(e.target.value)}/>
        {desk.desktop&&<button type="button" class="secondary" onClick={()=>post('pick-folder',current.id)}>Browse</button>}</div></label>
      <code>{(folder||'~/Projects').replace(/\/$/,'')+'/'+name}</code>
      {(error||rooms.error)&&<p class="red" role="alert">{error||rooms.error}</p>}
      <button class="primary" disabled={rooms.opening||!name.trim()}>{rooms.opening?'Opening…':'Create'}</button>
    </form>
    <div class="options">
      {desk.desktop&&!seed?.research&&<button disabled={rooms.opening} onClick={()=>post('open-project',current.id)}><FolderOpen/>Open a folder</button>}
      <button onClick={research}><BookOpen/>New research project</button>
    </div>
    {rooms.phone!=='off'&&<p class="amber">Phone sharing is active. New projects will appear on your phone.</p>}
  </Sheet>
}

export function TerminalPicker({current,rooms,close}){
  function launch(agent){
    close()
    post(agent?'agent-terminal':'terminal',current.id,agent?{agent}:{})
  }
  const label=name=>rooms.accounts?.profiles.find(p=>p.provider===name&&p.id===projectAccount(rooms.accounts,current.id,name))?.label||'Native CLI'
  return <Sheet title="Project terminal"  close={close} kind="workspace-sheet">
    <p class="truncate">{current.name}</p>
    <div class="options">
      <button onClick={()=>launch()} data-focus><SquareTerminal/>Open terminal</button>
      {Object.entries(rooms.agents).map(([name,installed])=><button aria-label={name} key={name} disabled={!installed} onClick={()=>launch(name)}>
        <SquareTerminal/>{name}<small class="push">{installed?label(name):'Unavailable'}</small>
      </button>)}
    </div>
    <p>Native agents use their own tools, plugins and permissions. Your ArimaOps chats stay separate. Exit the agent before saving changes in the editor.</p>
  </Sheet>
}

export function WorkspaceSettings({projects,current,rooms,close,add,section}){
  const [tab,setTab]=useState(section||'General')
  const change=mode=>{close();post('phone',current.id,{mode})}
  const folders=projects.filter(p=>p.kind!=='research')
  return <Sheet title="Workspace settings" close={close} kind="workspace-sheet">
    {rooms.accounts&&<nav class="config-tabs" aria-label="Settings sections">
      {['General','Agents','Accounts','Usage'].map(name=><button key={name} aria-pressed={tab===name} onClick={()=>setTab(name)}>{name}</button>)}
    </nav>}
    {rooms.accountError&&tab!=='General'&&<p role="alert" class="warning">{rooms.accountError}</p>}
    {tab==='Agents'?<Agents {...{current,rooms}}/>:tab==='Accounts'?<Accounts {...{current,rooms}}/>:tab==='Usage'?<Usage {...{current,rooms}}/>:<>
    <div class="line"><h2>Repositories</h2><button class="quiet push" onClick={add}>Add project</button></div>
    {!folders.length&&<p>Open a Git folder to use the editor and track changes.</p>}
    {folders.map(p=><div class="line setting-row" key={p.id}>
      <span class="truncate">{p.name}{p.duplicate?' · '+p.id.slice(0,5):''}</span>
      <button class="quiet push" onClick={()=>{close();post('disconnect-project',p.id)}}><Unplug/>Disconnect</button>
    </div>)}
    {!rooms.accounts&&<><h2>Local agents</h2>
    {Object.entries(rooms.agents).map(([name,installed])=><div class="line setting-row" key={name}>
      {name}<small class="push">{installed?'Chat and terminal':'CLI missing'}</small>
    </div>)}
    <p>Installation is checked at startup. Sign in through the project terminal. Account access is checked when you send a request.</p></>}
    <h2 class="line"><Smartphone/>Phone access</h2>
    {rooms.phone==='off'?<>
      <p>Off. Share status on this computer for a private Tailscale Serve connection. You choose when to allow board decisions.</p>
      <div class="line phone-actions"><button class="secondary" onClick={()=>change('status')}>Share status</button>
        <button class="secondary" onClick={()=>change('decisions')}>Allow decisions</button></div>
    </>:<>
      <p>{rooms.phone==='status'?'Read only':'Board decisions enabled'} · 127.0.0.1:7463</p>
      <p>Use your private HTTPS address and the password from the desktop prompt. Restart sharing for a new password.</p>
      <button class="secondary" onClick={()=>change('off')}>Stop sharing</button>
    </>}
    <footer>ArimaOps Desk {ARIMA_VERSION} · Local storage · No analytics</footer></>}
  </Sheet>
}
