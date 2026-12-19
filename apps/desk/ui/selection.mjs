// Only explicit judgments on attributed responses count. Never transfer transcript text.
export function outcomes(books,task,key){
  const ratings=[]
  for(const book of Object.values(books)){
    if(book.ratings){
      for(const r of Object.values(book.ratings))if(r.key===key&&r.task===task&&['accepted','rework'].includes(r.quality))ratings.push(r.quality)
      continue
    }
    for(const session of book.sessions||[])
      for(const m of session.messages)
        if(m.route?.key===key && m.route?.task===task && m.status==='done' &&
           (m.quality==='accepted'||m.quality==='rework'))ratings.push(m.quality)
  }
  return {wins:ratings.filter(s=>s==='accepted').length,n:ratings.length}
}

export function suggested(catalog,task,books,hosts){
  const eligible=catalog.tasks[task].filter(k=>{
    const model=catalog.models[k]
    return !model.manual&&!model.explicit&&hosts.includes(model.host)
  })
  const all=eligible.map(key=>({key,...outcomes(books,task,key)}))
  const rated=all.filter(s=>s.n>=5 && s.wins*2>s.n)
  // Five is a display heuristic. Show counts and leave every choice overridable.
  rated.sort((a,b)=>b.wins/b.n-a.wins/a.n||b.n-a.n)
  return rated[0]?.key||all.find(s=>s.n<5)?.key||null
}
