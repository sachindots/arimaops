export const codes = new Set(['DD','AU','UD','UA','DU','AA','UU'])
export const states = {
  offline:['Unavailable','red'], blocked:['Blocked','red'], review:['Approval','amber'],
  active:['Changed','cyan'], clean:['Clean','green'], research:['Research','violet']
}
export function demoState() {
  function repo(id, name, branch, head, files, owner, mission, request='') {
    const list=files.map(([code,path])=>({code,path}))
    return {id,name,branch,head,version:head,owner,mission,request,files:list,
      tracked:true,ahead:0,behind:0,total:list.length,
      modified:list.filter(f=>f.code==='.M').length,
      staged:list.filter(f=>f.code==='M.').length,untracked:list.filter(f=>f.code==='??').length,
      conflicts:list.filter(f=>codes.has(f.code)).length}
  }
  return {at:Date.now(),projects:[
    repo('atlas','Atlas API','fix/export','a74e21b3',[['UU','src/export/stream.ts'],['M.','src/export/csv.ts'],['.M','tests/export.spec.ts']],'Codex','Stream large CSV exports'),
    repo('folio','Portfolio','fix/contact','c327f15d',[['.M','app/contact/page.tsx'],['M.','tests/contact.spec.ts']],'Claude','Repair the contact form','Keep the form open after a failed submission so the visitor can retry without losing their message?'),
    repo('memory','Shared Memory','feat/recall','8d9a0c1f',[['.M','src/index.rs'],['.M','src/search.rs'],['??','tests/ranking.rs'],['M.','Cargo.toml']],'Antigravity','Rank recent decisions first'),
    repo('nova','Nova Mobile','ui/navigation','17de835c',[['.M','ui/Navigation.kt']],'You','Polish tablet navigation'),
    repo('docs','Field Notes','main','31fd99bd',[],'You','Publish the setup guide')
  ]}
}
export function classify(p) {
  return p.kind==='research'?(p.request?'review':'research'):p.error?'offline':p.conflicts?'blocked':p.request?'review':p.total?'active':'clean'
}
export function needs(p) {return ['offline','blocked','review'].includes(classify(p))}
export function attention(p){return needs(p)||!!p.failed}
export function allowedView(view,p){return view==='files'&&p.kind==='research'?'notebook':view}
export const plural = (n,word)=>n+' '+word+(n===1?'':'s')
export function explain(p) {
  if(p.failed&&!needs(p))return [plural(p.failed,'chat')+' with an unread review failure','Check the failed review before retrying.']
  const file=p.files.find(f=>codes.has(f.code))
  switch (classify(p)) {
    case 'research':return [p.mission,'Open the notebook to review sources and findings.']
    case 'offline':return [p.error,'Verify the folder and Git access. The monitor will check again.']
    case 'blocked':return [plural(p.conflicts,'merge conflict')+' on '+p.branch,
      'Open '+(file?.path||'the unmerged paths')+' in your editor. Resolve the conflict and stage the result when ready.']
    case 'review':return [p.request,'Review the request and record your decision.']
    case 'active':return [p.total+(p.total===1?' changed entry':' changed entries')+' on '+p.branch,
      'Review the paths before assigning more work. Changes alone do not identify the author.']
    default:return ['Project clean on '+p.branch,'No pending Git changes in the monitored scope.']
  }
}
export function describe(p) {
  return p.name+' · '+explain(p)[0]+(p.conflicts?' · '+p.files.find(f=>codes.has(f.code))?.path:'')
}
export function label(code) {
  if(codes.has(code))return ({UU:'Both modified',DD:'Both deleted',AA:'Both added',AU:'Added by us',UA:'Added by them',UD:'Deleted by them',DU:'Deleted by us'})[code]
  if(code==='??')return 'Untracked'
  if(code[0]!=='.'&&code[1]!=='.')return 'Staged + unstaged'
  const change=({A:'Added',M:'Modified',D:'Deleted',T:'Type changed'})[code.replace('.','')]||'Changed'
  return change+(code[0]!=='.'?' · staged':'')
}
export function answer(text,projects,current,stale=false) {
  const q=text.trim().toLowerCase().replace(/அடுத்து|முதலில்/g,'next').replace(/நிலை|இன்று/g,'status').replace(/தடை|பிரச்சினை/g,'blocked').replace(/மாற்றங்கள்|மாறியது|மாறியிருக்கு/g,'changes').replace(/முகவர்கள்|ஏஜென்ட்|இயங்குகிறது/g,'agents').replace(/ஒப்புதல்|முடிவு/g,'approval').replace(/யார்/g,'owner').replace(/ஆராய்ச்சி/g,'research')
  if(!projects.length)return {body:'No projects are open.',links:[]}
  if(stale) return {body:'The monitor is disconnected. Reopen the current live page before relying on this briefing.',links:[]}
  const named=projects.filter(p=>q.includes(p.name.toLowerCase()))
  const scope=named.length?named:/\b(this|selected|here)\b/.test(q)?[current]:projects
  let selected=scope
  let empty='No projects need attention.'
  let render=describe
  if(/\b(retry|run|send|reassign|approve|edit|write|commit(?! id)|delete|start|execute|push)\b/.test(q)){
    return {body:'I only report local status. I can’t change files, launch an agent or approve requests.',links:[]}
  }
  if(/agent|reviewer|running/.test(q)){
    selected=scope.filter(p=>p.running||p.failed)
    empty='No active or recently failed managed reviews. Manual terminal sessions are private.'
    render=p=>p.name+' · '+p.running+' running · '+p.failed+' recent failures'
  } else if(/research|notebook/.test(q)){
    selected=scope.filter(p=>p.kind==='research');empty='No standalone research projects yet.'
  } else if(/owner|assigned|who/.test(q)){
    render=p=>p.name+' · '+(p.owner||'Unassigned')+' (board label)'
  } else if(/branch|commit id|version/.test(q)){
    render=p=>p.name+' · '+(p.kind==='research'?'Research notebook':p.error||p.branch+' · '+p.head)
  } else if(/block|conflict|wrong|stuck|fail/.test(q)) {
    selected=scope.filter(p=>p.error||p.conflicts||p.failed);empty='No unavailable projects, unread failures or Git conflicts detected.'
  } else if(/review|approval|decision/.test(q)){
    selected=scope.filter(p=>p.request);empty='No open decisions.'
    render=p=>p.name+' · '+p.request
  } else if(/chang|file|dirty|modified|diff/.test(q)){
    selected=scope.filter(p=>p.total);empty='No changes reported in the available projects.'
    render=p=>p.name+' · '+p.files.slice(0,3).map(f=>f.path).join(', ')+(p.total>3?' and '+(p.total-3)+' more':'')
  } else if(/next|first|priorit/.test(q)){
    selected=scope.filter(attention).slice(0,1)
    render=p=>p.name+' · '+explain(p)[1]
  } else if(/attention|need|urgent|brief|status|pending|update|happening|alert/.test(q)&&scope===projects) {
    selected=scope.filter(attention)
  } else if(!named.length&&scope===projects&&!/all|projects|summary/.test(q)){
    return {body:'I can check Git changes, conflicts, owners and board decisions. Try “What changed?” or name a project.',links:[]}
  }
  return {body:selected.length?selected.map(render).join('\n\n'):empty,links:selected.map(p=>p.id)}
}
