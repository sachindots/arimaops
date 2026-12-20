import {useState} from 'preact/hooks'
import {Smartphone,Unplug,KeyRound,Plus,FolderOpen,X} from 'lucide-react'
import {IconButton} from './controls.jsx'
import {Accounts,Agents,Usage} from './accounts.jsx'
import {AvatarControls,ExtensionsPanel} from './setup.jsx'
import {post} from './rooms.jsx'

const TABS=['General','Accounts','Agents','Dot & Avatar','MCP & Skills','Usage']

export function SettingsPage({projects,current,rooms,runs,caps,liveDot,avatar,setAvatar,extensions,sendExt,add,openFolder,setLiveKey,startLive,section,openSetup,close}){
  const [tab,setTab]=useState(TABS.includes(section)?section:'General')
  const change=mode=>{if(current)post('phone',current.id,{mode})}
  const folders=projects.filter(p=>p.kind!=='research')
  return <div class="inner settings-page">
    <header class="heading">
      <div>
        <h1>Settings</h1>
        <p>Manage folders, logins, agent models, Dot’s hologram avatar, MCP servers, skills and quota usage.</p>
      </div>
      <div class="line">
        {openSetup&&<button type="button" class="secondary" onClick={openSetup}>Open setup wizard</button>}
        {close&&<IconButton label="Close" action={close}><X/></IconButton>}
      </div>
    </header>
    <nav class="config-tabs settings-tabs" aria-label="Settings sections">
      {TABS.map(name=><button type="button" key={name} aria-pressed={tab===name} onClick={()=>setTab(name)}>{name}</button>)}
    </nav>
    {rooms.accountError&&['Accounts','Agents','Usage'].includes(tab)&&<p role="alert" class="warning">{rooms.accountError}</p>}
    <section class="settings-body">
      {tab==='General'&&<>
        <div class="line">
          <h2>Project folders</h2>
          <div class="line push">
            {openFolder&&<button type="button" class="secondary" onClick={openFolder}><FolderOpen/>Open folder</button>}
            <button type="button" class="secondary" onClick={add}><Plus/>Add project</button>
          </div>
        </div>
        {!folders.length&&<p>Open a Git folder to edit code, track changes and assign tasks.</p>}
        {folders.map(p=><div class="line setting-row" key={p.id}>
          <span class="truncate">{p.name}{p.duplicate?' · '+p.id.slice(0,5):''}</span>
          <button type="button" class="quiet push" onClick={()=>post('disconnect-project',p.id)}><Unplug/>Disconnect</button>
        </div>)}
        <h2 class="line space-top"><Smartphone/>Phone access</h2>
        {rooms.phone==='off'?<>
          <p>Off. Share status on this computer for a private Tailscale Serve connection. You choose when to allow board decisions.</p>
          <div class="line phone-actions">
            <button type="button" class="secondary" onClick={()=>change('status')}>Share status</button>
            <button type="button" class="secondary" onClick={()=>change('decisions')}>Allow decisions</button>
          </div>
        </>:<>
          <p>{rooms.phone==='status'?'Read only':'Board decisions enabled'} · 127.0.0.1:7463</p>
          <p>Use your private HTTPS address and the password from the desktop prompt.</p>
          <button type="button" class="secondary" onClick={()=>change('off')}>Stop sharing</button>
        </>}
        <footer class="settings-foot">ArimaOps Desk {ARIMA_VERSION} · Local storage · No analytics</footer>
      </>}
      {tab==='Accounts'&&<>
        <div class="key-box">
          <div>
            <strong>Gemini Live API key</strong>
            <small>{liveDot?.liveKey?'Configured for Dot live voice.':'Set once to enable Dot’s Gemini Live voice.'}</small>
          </div>
          {caps?.live&&<button type="button" class={liveDot?.liveKey?'secondary':'primary'} onClick={setLiveKey}><KeyRound/>{liveDot?.liveKey?'Change Gemini key':'Set Gemini key'}</button>}
        </div>
        {rooms.accounts&&current?<Accounts {...{current,rooms}}/>:<p>Open the native desktop app to manage provider logins.</p>}
      </>}
      {tab==='Agents'&&(rooms.accounts&&current?<Agents {...{current,rooms}}/>:<p>Open the native desktop app to configure agent models.</p>)}
      {tab==='Dot & Avatar'&&<AvatarControls {...{avatar,setAvatar,caps,liveDot,onStartLive:startLive}}/>}
      {tab==='MCP & Skills'&&<ExtensionsPanel {...{extensions,sendExt}}/>}
      {tab==='Usage'&&(rooms.accounts&&current?<Usage {...{current,rooms,runs}}/>:<p>Open the native desktop app to inspect subscription limits.</p>)}
    </section>
  </div>
}
