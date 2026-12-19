// Offline test server for both transport modes.
const fs=require('node:fs'), assert=require('node:assert/strict')
function handle({method,params,id}){
  let result
  if(method==='initialize')result={protocolVersion:params.protocolVersion,capabilities:{tools:{}},serverInfo:{name:'local-test',version:'1'}}
  else if(method==='notifications/initialized')return
  else if(method==='tools/list')result={tools:[{name:'echo',description:'Return the supplied text',inputSchema:{type:'object',properties:{text:{type:'string'}}}}]}
  else if(method==='tools/call'){
    assert.equal(params.name,'echo')
    result={content:[{type:'text',text:'Echo '+params.arguments.text}]}
  }else throw Error('Unexpected operation')
  return {id,jsonrpc:'2.0',result}
}
if(process.argv[2]){
  const key=fs.readFileSync(process.argv[2]), cert=fs.readFileSync(process.argv[3])
  const server=require('node:https').createServer({key,cert},(req,res)=>{
    assert.equal(req.headers.authorization,'Bearer local-test')
    let body=''
    req.on('data',b=>body+=b)
    req.on('end',()=>{
      const rpc=JSON.parse(body)
      if(rpc.method!=='initialize')assert.equal(req.headers['mcp-session-id'],'a1')
      const answer=handle(rpc)
      if(answer){
        res.writeHead(200,{'Content-Type':'text/event-stream','Mcp-Session-Id':'a1'})
        res.end('event: message\ndata: '+JSON.stringify(answer)+'\n\n')
      }else{res.writeHead(202);res.end()}
    })
  })
  server.listen(0,'127.0.0.1',()=>console.log(server.address().port))
}else require('node:readline').createInterface({input:process.stdin}).on('line',line=>{
  const reply=handle(JSON.parse(line))
  if(reply)console.log(JSON.stringify(reply))
})
