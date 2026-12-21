// One static A2UI basic-catalog component per response. No dynamic functions,
// remote catalogs, links, or automatic actions from untrusted model output.
const catalogs=new Set(['v0_9','v0_9_1'].map(version=>'https://a2ui.org/specification/'+version+'/catalogs/basic/catalog.json'))
const literal=(s,n)=>typeof s==='string'&&s.trim().length>0&&s.length<=n&&!/[\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/.test(s)
const only=(obj,keys)=>obj&&typeof obj==='object'&&!Array.isArray(obj)&&Object.keys(obj).every(k=>keys.includes(k))
const sample={id:'root',component:'ChoicePicker',label:'Question?',options:[{label:'First option',value:'a'},{label:'Second option',value:'b'}],value:[]}
export const formats={
  question:'Ask one relevant question. Reply only with a single A2UI ChoicePicker JSON component like '+JSON.stringify(sample)+'. Replace the question and options. Give 2 to 6 distinct choices.',
  artifact:'Return one complete text file. Reply only with a fenced block starting with ```artifact filename.ext and ending with ```. Use a short filename with no path.'
}
export function parseQuestion(text){
  if(typeof text!=='string'||text.length>6000)return null
  const raw=text.trim().replace(/^```(?:a2ui|json)\s*\n([\s\S]*?)\n```$/,'$1')
  if(!raw.startsWith("{")&&!raw.startsWith("["))return null
  let c
  try{ c=JSON.parse(raw) }catch{return null}
  if(Array.isArray(c)){
    const [a,b]=c,create=a?.createSurface,update=b?.updateComponents
    if(c.length!==2||!only(a,['version','createSurface'])||!only(b,['version','updateComponents'])||
       a.version!=='v0.9.1'||b.version!==a.version||!only(create,['catalogId','surfaceId'])||
       !catalogs.has(create.catalogId)||!literal(create.surfaceId,100)||!only(update,['surfaceId','components'])||
       update.surfaceId!==create.surfaceId||!Array.isArray(update.components)||update.components.length!==1)return null
    c=update.components[0]
  }
  if(!only(c,['component','label','id','value','options','variant','displayStyle'])||
     c.id!=='root'||c.component!=='ChoicePicker'||!literal(c.label,360)||
     ![undefined,'mutuallyExclusive'].includes(c.variant)||![undefined,'chips','checkbox'].includes(c.displayStyle)||
     !Array.isArray(c.value)||c.value.length||!Array.isArray(c.options)||c.options.length<2||c.options.length>6||
     !c.options.every(o=>only(o,['label','value'])&&literal(o.label,160)&&literal(o.value,100)))return null
  for(const k of ['label','value'])if(new Set(c.options.map(o=>o[k])).size!==c.options.length)return null
  return c
}

// A reply that ends with one fenced A2UI ChoicePicker: the prose before it, and the question.
export function endQuestion(text){
  const plain={text:typeof text==='string'?text:'',question:null}
  if(!plain.text)return plain
  const at=plain.text.lastIndexOf('```a2ui'),m=at<0?null:/^```a2ui[ \t]*\r?\n([\s\S]*?)\r?\n```\s*$/.exec(plain.text.slice(at))
  const question=m?parseQuestion(m[1]):parseQuestion(plain.text)
  return question?{text:m?plain.text.slice(0,at).trim():'',question}:plain
}

// The desktop independently parses the persisted turn when a file is saved.
export function parseArtifact(text){
  if(typeof text!=='string'||text.length>96000||text.includes('\0'))return null
  const m=/^```artifact ([A-Za-z0-9][A-Za-z0-9_.-]{0,79})\r?\n([\s\S]+?)\r?\n```$/.exec(text.trim())
  if(!m||!m[2].trim()||m[1].includes('..')||m[1].endsWith('.')||/^```\s*$/m.test(m[2]))return null
  return {name:m[1],content:m[2]}
}
