#!/usr/bin/node
// Executed only inside the disposable JS test workspace.
const fs=require('fs'), path=require('path')
const name=path.basename(process.argv[1])
if(process.argv[2]==='features') process.exit()
const answer=response=>console.log(name==='claude'?JSON.stringify({type:'result',subtype:'success',is_error:false,result:response}):response)
if(process.argv[2]==='app-server'){
  const lines=require('node:readline').createInterface({input:process.stdin})
  lines.on('line',line=>{
    const q=JSON.parse(line)
    if(q.id)console.log(JSON.stringify({id:q.id,result:q.id===1?{}:{rateLimits:{primary:{usedPercent:30}}}}))
  })
  return
}
const raw=fs.readFileSync(0,'utf8')
const body=name==='agy'?JSON.parse(raw).message.content:raw
if(path.basename(__dirname)==='tools'){
  fs.appendFileSync(path.join(__dirname,'calls'),JSON.stringify([name,body])+'\n')
  if(body.includes('usage-test')){
    console.log('API Error: HTTP 429 usage limit. Private diagnostic')
    setTimeout(()=>process.exit(1),220)
  }else if(body.includes('Fix this empty CSV')) answer('writer.writerow(["id", "name"])\nwriter.writerows(rows)')
  else if(body.startsWith('Write a combined review')) answer('Combined results from the judge')
  else if(body.includes('config.json')) answer('{"rate":3}')
  else if(name==='agy')console.log(JSON.stringify({event:'result',result:{status:'SUCCESS',response:'agy independent answer'}}))
  else answer(name+' independent answer')
}else{
  fs.appendFileSync(path.join(__dirname,name+'.txt'),JSON.stringify(body)+'\n')
  const response='Fixture reply from '+name
  setTimeout(()=>answer(name==='agy'?JSON.stringify({event:'result',result:{status:'SUCCESS',response}}):response),600)
}
