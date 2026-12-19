import {useEffect,useRef,useState} from 'preact/hooks'
import {createPortal} from 'preact/compat'
import {Paperclip,FolderOpen,FileText,Plug,Trash2,Plus,BookOpen,Upload,ScanLine} from 'lucide-react'
import {Sheet,IconButton} from './controls.jsx'
import {CaptureMark} from './studio.jsx'
import {uid} from './sessions.mjs'
import {native,post} from './rooms.jsx'

const tabs=[['Files',Paperclip],['Screen',ScanLine],['Library',FolderOpen],['Skills',BookOpen],['MCP',Plug]]
const maxFile=6*1024*1024
function encode(file){
  return new Promise((resolve,reject)=>{
    const reader=new FileReader()
    reader.onerror=()=>reject(new Error('Cannot read that file.'))
    reader.onload=()=>resolve(reader.result.split(',')[1])
    reader.readAsDataURL(file)
  })
}

const defaultCaps=()=>{
  try{return JSON.parse(document.getElementById('initial')?.textContent||'{}').screenTools||null}catch{return null}
}

export function Attachments(props){
  const [open,show]=useState(false)
  if(!native)return null
  return <>
    {props.compact?<IconButton label="Attach files and tools" action={()=>show(true)}><Paperclip/></IconButton>:
      <button type="button" class="quiet attach" onClick={()=>show(true)}><Paperclip/>Files & tools</button>}
    {open&&createPortal(<Picker {...props} caps={props.caps??defaultCaps()} close={()=>show(false)}/>,document.body)}
  </>
}

function Picker({rooms,id,value,change,close,caps}){
  const [tab,select]=useState('Files'),[error,warn]=useState(''),[busy,setBusy]=useState('')
  const [items,setItems]=useState([]),[active,focus]=useState(0)
  const [start,page]=useState(1),[force,forceOcr]=useState(false),[summary,profile]=useState(false)
  const [label,nameSkill]=useState(''),[instructions,describe]=useState('')
  const pending=useRef(null),input=useRef(null)
  const book=rooms.books[id]||{},library=book.library||[],skills=book.skills||[]
  const item=items[active]
  useEffect(()=>{
    function receive({detail:e}){
      const slot=pending.current
      if(slot&&e.id===id&&slot.ticket===e.ticket){
        pending.current=null
        clearTimeout(slot.timer)
        if(e.error)slot.reject(new Error(e.error))
        else slot.resolve(e.result)
      }
    }
    window.addEventListener('arima-utility',receive)
    return ()=>{window.removeEventListener('arima-utility',receive);clearTimeout(pending.current?.timer);pending.current?.reject(new Error('Closed'))}
  },[id])
  function request(type,data){
    return new Promise((resolve,reject)=>{
      const ticket=uid()
      const timer=setTimeout(()=>{pending.current=null;reject(new Error('Request timed out. Check the server before retrying.'))},360000)
      pending.current={ticket,resolve,reject,timer}
      post(type,id,{ticket,...data})
    })
  }
  function stage(entry,index=items.length){
    const record={name:entry.name,text:entry.text,skill:!!entry.skill,truncated:!!entry.truncated}
    setItems(prev=>[...prev,record])
    focus(index)
  }
  async function run(work){
    if(busy)return
    warn('')
    try{await work()}catch(e){warn(e.message)}finally{setBusy('')}
  }
  function load(files){
    if(!files.length||busy)return
    run(async()=>{
      if(!Number.isInteger(Number(start))||Number(start)<1)throw new Error('Choose a positive whole PDF page number.')
      if(files.length>8)throw new Error('Select up to eight files at a time.')
      let index=items.length
      for(const file of files){
        if(file.size>maxFile)throw new Error(file.name+' exceeds 6 MiB.')
        setBusy('Reading '+file.name+' locally…')
        const data=await encode(file)
        const result=await request('document',{name:file.name,data,start:Number(start),summary,force})
        stage({name:file.name,...result},index++)
      }
    })
  }
  const packet=[value,...items.map(i=>(i.skill?'Project instructions · ':'Reference document · ')+i.name.replace(/[\r\n]/g,' ')+'\n'+i.text.trim()+'\n'+(i.skill?'End instructions':'End reference'))].filter(Boolean).join('\n\n')
  const save=(field,entries)=>rooms.change(id,{[field]:entries},true)
  return <Sheet kind="file-picker" title="Files & tools" close={close}>
    <nav class="pick-tabs">{tabs.map(([name,Icon])=><button class="quiet" aria-pressed={tab===name} disabled={!!busy}
      onClick={()=>{select(name);warn('')}}><Icon/>{name}</button>)}</nav>
    {tab==='Files'&&<>
      <button type="button" class="file-drop" disabled={!!busy} onClick={()=>input.current.click()}
        onDragOver={e=>e.preventDefault()} onDrop={e=>{e.preventDefault();load(Array.from(e.dataTransfer.files))}}>
        <Upload/><strong>Choose files or drop them here</strong>
        <small>PDF, DOCX, images, CSV, text and code · up to 6 MiB each</small>
      </button>
      <input hidden multiple type="file" aria-label="Choose attachments" ref={input} onChange={e=>{load(Array.from(e.target.files));e.target.value=''}}/>
      <div class="pick-options"><label>PDF start page<input type="number" min="1" value={start} onInput={e=>page(e.target.value)}/></label>
        <label><input type="checkbox" checked={force} onChange={e=>forceOcr(e.target.checked)}/>Force OCR</label>
        <label><input type="checkbox" checked={summary} onChange={e=>profile(e.target.checked)}/>Summarize CSV / TSV</label></div>
      <small>Reads up to six PDF pages per import. English OCR runs on scans. Check numbers against the original.</small>
    </>}
    {tab==='Screen'&&<CaptureMark id={id} caps={caps} onStage={entry=>stage(entry)}/>}
    {tab==='Library'&&<>
      <p>Saved text for this project. Select a copy for the current draft.</p>
      {!library.length&&<p class="pick-empty">Import a file, review the text and choose Save to library.</p>}
      {library.map((entry,i)=><div class="pick-row" key={entry.id}><button class="quiet" onClick={()=>stage(entry)}><FileText/>{entry.name}<small>{entry.text.length.toLocaleString()} chars</small></button>
        <IconButton label={'Remove '+entry.name+' from library'} action={()=>save('library',library.filter((_,j)=>j!==i))}><Trash2/></IconButton></div>)}
    </>}
    {tab==='Skills'&&<>
      <p>Reusable project instructions. You can also import a SKILL.md in Files and copy its text here. No scripts run.</p>
      {skills.map((entry,i)=><div class="pick-row"><button class="quiet" onClick={()=>stage({...entry,skill:true})}><BookOpen/>{entry.name}</button>
        <IconButton label={'Remove skill '+entry.name} action={()=>save('skills',skills.filter((_,j)=>j!==i))}><Trash2/></IconButton></div>)}
      <label>Skill name<input value={label} maxLength="64" onInput={e=>nameSkill(e.target.value)}/></label>
      <label>Instructions<textarea rows="3" value={instructions} maxLength="4000" onInput={e=>describe(e.target.value)}/></label>
      <button class="secondary" disabled={!label.trim()||!instructions.trim()||skills.length>=32||skills.some(x=>x.name.toLowerCase()===label.trim().toLowerCase())} onClick={()=>{
        save('skills',[...skills,{name:label.trim(),text:instructions.trim()}]);nameSkill('');describe('')
      }}>Save skill</button>
    </>}
    {tab==='MCP'&&<Servers {...{book,busy,setBusy,request,stage,run,save}}/>}
    {busy&&<p role="status">{busy}</p>}
    {error&&<p class="warning" role="alert">{error}</p>}
    {item&&<section class="staged">
      <div class="line">{items.map((f,i)=><button class={'quiet'+(i===active?' selected':'')} aria-pressed={i===active} onClick={()=>focus(i)}>{f.name}</button>)}</div>
      <label>Review the text to include<textarea rows="7" value={item.text} onInput={e=>setItems(items.map((f,i)=>i===active?{...f,text:e.target.value}:f))}/></label>
      {item.truncated&&<small class="amber">Only the first 60,000 characters were imported.</small>}
      {packet.length>16000&&<p class="warning">Trim the preview or remove a file to fit the 16,000 character draft.</p>}
      <div class="line">
        {!item.skill&&<button class="quiet" disabled={!item.text.trim()||library.length>=20||library.some(f=>f.text===item.text&&f.name===item.name)}
          onClick={()=>save('library',[...library,{id:uid(),...item}])}><Plus/>{library.some(f=>f.text===item.text&&f.name===item.name)?'Saved to library':library.length>=20?'Library full':'Save to library'}</button>}
        {!item.skill&&/\.md$/i.test(item.name)&&item.text.length<=4000&&<button class="quiet" onClick={()=>{nameSkill(item.name.replace(/\.md$/i,'').slice(0,64));describe(item.text);select('Skills')}}>Use as skill</button>}
        <button class="quiet push" onClick={()=>{setItems(items.filter((_,i)=>i!==active));focus(Math.max(0,active-1))}}>Remove from draft</button>
      </div>
    </section>}
    <p class="pick-note">Only the reviewed text goes into your local draft. Providers receive it when you send or start the task. Never include secrets.</p>
    <div class="end"><small class={packet.length>16000?'amber':''}>{packet.length.toLocaleString()} / 16,000</small>
      <button class="primary" disabled={!!busy||!items.length||items.some(i=>!i.text.trim())||packet.length>16000} onClick={()=>{change(packet);close()}}>Add to draft{items.length?' · '+items.length:''}</button></div>
  </Sheet>
}

function Servers({book,busy,setBusy,request,stage,run,save}){
  const servers=book.mcpServers||[]
  const empty={name:'',target:'',transport:'stdio',args:'[]'}
  const [config,update]=useState(empty),[token,bearer]=useState('')
  const [list,tools]=useState(null),[selected,pick]=useState(0),[args,edit]=useState('{}')
  const option=list?.tools?.[selected]
  function reset(next){update(next);tools(null);pick(0);edit('{}');bearer('')}
  function field(k,v){reset({...config,[k]:v})}
  function invoke(call){
    run(async()=>{
      setBusy('Waiting for approval or server…')
      const packet={transport:config.transport,target:config.target.trim(),args:JSON.parse(config.args),bearer:token}
      if(call){packet.tool=option.name;packet.arguments=JSON.parse(args)}
      const result=await request('mcp',packet)
      if(call)stage({name:config.name+' / '+option.name,...result})
      else{tools(result);pick(0);edit('{}')}
    })
  }
  return <section class="mcp-form">
    <p>Approve each connection and tool call. Only connect to servers you trust.</p>
    {servers.map((entry,i)=><div class="pick-row"><button class="quiet" disabled={!!busy} onClick={()=>reset(entry)}><Plug/>{entry.name}<small>{entry.transport}</small></button>
      <IconButton label={'Forget '+entry.name} action={()=>save('mcpServers',servers.filter((_,j)=>j!==i))}><Trash2/></IconButton></div>)}
    <fieldset disabled={!!busy}>
      <div class="pick-options"><label>Server name<input value={config.name} maxLength="60" onInput={e=>field('name',e.target.value)}/></label>
        <label>Transport<select aria-label="Transport" value={config.transport} onChange={e=>reset({...empty,name:config.name,transport:e.target.value})}>
          <option value="stdio">Local · stdio</option><option value="https">HTTPS · Streamable HTTP</option></select></label></div>
      <label>{config.transport==='stdio'?'Executable path':'HTTPS endpoint'}<input value={config.target} maxLength="2048" placeholder={config.transport==='stdio'?'/absolute/path/to/server':'https://example.org/mcp'} onInput={e=>field('target',e.target.value)}/></label>
      {config.transport==='stdio'?<label>Arguments · JSON array<input maxLength="4096" value={config.args} onInput={e=>field('args',e.target.value)}/></label>:
        <label>Optional bearer token · never saved<input key="bearer" maxLength="4096" type="password" autoComplete="off" value={token} onInput={e=>bearer(e.target.value)}/></label>}
      <small>Saved settings are local. Keep credentials out of paths, URLs and arguments.</small>
      <div class="line"><button class="secondary" disabled={!config.name.trim()||!config.target.trim()||servers.length>=16||servers.some(s=>s.name===config.name)}
        onClick={()=>save('mcpServers',[...servers,config])}>Save server</button>
        <button class="secondary" disabled={!config.target.trim()} onClick={()=>invoke(false)}>List tools</button></div>
      {list&&!option&&<p>No tools returned.</p>}
      {option&&<>
        <label>Tool<select aria-label="Tool" value={selected} onChange={e=>{pick(+e.target.value);edit('{}')}}>{list.tools.map((tool,i)=><option value={i}>{tool.name}</option>)}</select></label>
        {list.more&&<small>Showing the first page of tools.</small>}
        <p>{option.description}</p>
        <details><summary>Input schema</summary><pre>{JSON.stringify(option.inputSchema,null,2)}</pre></details>
        <label>Tool arguments · JSON object<textarea rows="3" value={args} onInput={e=>edit(e.target.value)}/></label>
        <button class="secondary" onClick={()=>invoke(true)}>Review tool call</button>
      </>}
    </fieldset>
  </section>
}
