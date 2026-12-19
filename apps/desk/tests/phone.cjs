const {request}=require('playwright-core')
const assert=require('node:assert/strict')
const {spawn}=require('node:child_process')
const {once}=require('node:events')
const {createInterface}=require('node:readline')
const {join}=require('node:path')

async function run(mode){
  const proc=spawn('python3',[join(__dirname,'phone_fixture.py'),mode],{stdio:['pipe','pipe','inherit']})
  let client
  try{
    const lines=createInterface({input:proc.stdout})
    const ready=await Promise.race([once(lines,'line'),once(proc,'exit').then(()=>null)])
    assert(ready,'fixture startup')
    const {port,password}=JSON.parse(ready[0])
    client=await request.newContext({baseURL:'http://127.0.0.1:'+port,timeout:5000})
    const headers={Authorization:'Basic '+Buffer.from('dot:'+password).toString('base64')}
    const get=()=>client.get('/v1/board',{headers})
    const post=(data,more={})=>client.post('/v1/decision',{headers:{...headers,'X-Arima-Action':'decision',...more},data})
    assert.equal((await client.get('/')).status(),401)
    assert.equal((await client.get('/v1/board')).status(),401)
    assert.equal((await client.get('/v1/board',{headers:{Authorization:'Basic wrong'}})).status(),401)
    assert.equal((await client.post('/v1/decision')).status(),401)
    const page=await client.get('/',{headers})
    assert.equal(page.status(),200)
    assert.equal(page.headers()['cache-control'],'no-store')
    const html=await page.text()
    assert.match(html,/Atlas &lt;API&gt;/)
    assert.doesNotMatch(html,/private|Keep the header/)
    const board=await (await get()).json()
    assert.doesNotMatch(JSON.stringify(board),/private|chat|draft|files/)
    assert.equal(board.projects[0].running,1)
    assert.equal(board.projects[0].changed,3)
    if(mode==='status'||mode==='stale'){
      assert(!board.projects[0].ticket&&!board.projects[0].request)
      assert.equal(board.stale,mode==='stale')
      assert.equal((await post({ticket:'absent',choice:'Approve'})).status(),mode==='status'?403:409)
    }else{
      const item=board.projects[0]
      assert.equal(item.request,'Keep the header?')
      const data={ticket:item.ticket,choice:mode==='decline'?'Decline':'Approve'}
      assert.equal((await post({...data,choice:'start'})).status(),400)
      assert.equal((await post({...data,extra:'unrecognized'})).status(),400)
      assert.equal((await post(data,{Origin:'https://unrelated.invalid'})).status(),403)
      assert.equal((await client.post('/v1/decision',{headers,data})).status(),403)
      assert.equal((await post({...data,ticket:'old'})).status(),409)
      const results=await Promise.all([post(data),post(data)])
      assert.deepEqual(results.map(r=>r.status()).sort(),mode==='changed'?[409,409]:[200,409])
      assert(!(await (await get()).json()).projects[0].ticket)
    }
    assert.equal((await client.get('/files',{headers})).status(),404)
    console.log('PASS · Playwright HTTP · '+mode)
  }finally{
    await client?.dispose()
    proc.stdin.end('\n')
    if(proc.exitCode===null)await once(proc,'exit')
  }
}
;(async()=>{for(const mode of ['status','stale','approve','decline','changed'])await run(mode)})().catch(e=>{console.error(e);process.exitCode=1})
