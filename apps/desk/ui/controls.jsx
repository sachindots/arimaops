import {useEffect,useRef,useState} from 'preact/hooks'
import {X} from 'lucide-react'

export function IconButton({label,action,children,extra='',disabled=false}){
  return <button class={'icon '+extra} type="button" aria-label={label} title={label} onClick={action} disabled={disabled}>{children}</button>
}

export function Sheet({title,close,children,kind=''}){
  const ref=useRef(null)
  useEffect(()=>{
    const el=ref.current
    el.showModal()
    el.querySelector?.('[data-focus]')?.focus()
    return ()=>el.close?.()
  },[])
  return <dialog ref={ref} aria-label={title} class={kind} onCancel={e=>{e.preventDefault();close()}} onClick={e=>{
    if(e.target===e.currentTarget&&e.clientX!=null){
      const r=e.currentTarget.getBoundingClientRect()
      if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)close()
    }
  }}>
    <header class="dialog-title"><h2>{title}</h2><IconButton label="Close" action={close}><X/></IconButton></header>
    {children}
  </dialog>
}
export function Elapsed({at}){
  const [now,setNow]=useState(Date.now())
  useEffect(()=>{const token=setInterval(()=>setNow(Date.now()),1000);return ()=>clearInterval(token)},[])
  const seconds=Math.max(0,Math.floor((now-at)/1000))
  return <time>{Math.floor(seconds/60)}:{String(seconds%60).padStart(2,'0')}</time>
}
export function FieldDialog({title,label,initial='',description,save,close,submit='Save',long=false}){
  const [value,set]=useState(initial)
  const props={'aria-label':label,'data-focus':true,value,maxLength:long?6000:80,onInput:e=>set(e.target.value)}
  return <Sheet title={title} close={close}>
    <form onSubmit={e=>{e.preventDefault();if(value.trim()||long)save(value.trim())}}>
      <label>{label}{long?<textarea rows="7" {...props}/>:<input {...props}/>}</label>
      {description&&<p>{description}</p>}
      <div class="end"><button type="button" class="quiet" onClick={close}>Cancel</button><button class="primary" disabled={!long&&!value.trim()}>{submit}</button></div>
    </form>
  </Sheet>
}
