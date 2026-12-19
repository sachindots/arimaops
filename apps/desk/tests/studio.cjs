// Disposable Rust HTTP host, real offline OCR, no display capture or live accounts.
const {chromium}=require('playwright-core'),{spawn,execFileSync}=require('node:child_process')
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os')
const {once}=require('node:events')
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'studio-')),repo=path.join(dir,'Northstar'),bin=path.join(dir,'bin')
const port=8500+process.pid%500
let browser,app,p
const click=name=>p.getByRole('button',{name,exact:true}).click()
const shot=async name=>{
  if(process.env.CAPTURE)await p.screenshot({path:path.join(process.env.CAPTURE,'studio-'+name+'.png')})
}
const label=name=>p.getByLabel(name,{exact:true})

// Route native events to an in-memory harness. No microphone or desktop input.
async function dotLiveAndSetup(){
  const seed={
    at:Date.now(),
    projects:[{id:'p1',name:'DemoApp',branch:'main',head:'abc123',version:'v1',files:[],total:0,conflicts:0}],
    voice:true,
    workspaceControls:true,
    providers:['Antigravity','Claude'],
    notebooks:{},
    screenTools:{hands:true,live:true,liveKey:true,avatar:true},
    avatar:{corner:'br',size:'medium',colour:'ice',words:true,voice:'Kore'},
    extensions:{
      skills:[{id:'agents:demo',name:'Demo Skill',source:'agents',description:'Helps test',enabled:true,custom:false}],
      plugins:[{id:'gemini-plugin:plug1',name:'plug1',source:'gemini-plugin',skills:1}],
      mcp:[{id:'gemini:docs',name:'docs',source:'gemini',transport:'stdio',target:'/usr/bin/echo',args:[],enabled:true,custom:false}]
    }
  }
  const bridge='<script id="initial" type="application/json">'+JSON.stringify(seed)+'</script>'+
    '<script>window.sent=[];window.webkit={messageHandlers:{desk:{postMessage(s){window.sent.push(JSON.parse(s))}}}}</script>'
  const html=fs.readFileSync('public/index.html','utf8').replace('data-mode="demo"','data-mode="desktop"').replace('<!--ARIMA_SEED-->',bridge)
  await p.setViewportSize({width:1360,height:850})
  await p.goto('about:blank');await p.setContent(html)
  const last=()=>p.evaluate(()=>window.sent.at(-1))
  const emit=data=>p.evaluate(d=>window.arimaEvent(d),data)

  // Screen Studio removed from sidebar; Setup & Settings present; frameless window controls present.
  assert.equal(await p.getByRole('button',{name:'Screen Studio'}).count(),0)
  await p.getByRole('button',{name:'Minimize window'}).waitFor()
  await p.getByRole('button',{name:'Maximize window'}).waitFor()
  await p.getByRole('button',{name:'Close window'}).waitFor()
  await p.getByRole('button',{name:'Minimize window'}).click()
  assert.equal((await last()).type,'window')
  assert.equal((await last()).op,'minimize')

  // Open Dot via DotPill and run Live Dot flow.
  await p.locator('.dot-pill').click()
  await shot('dot-idle')
  await click('Start Live Dot')
  const started=await p.evaluate(()=>[...window.sent].reverse().find(m=>m.type==='studio'&&m.op==='live_start'))
  assert.ok(started)
  await emit({type:'studio',ticket:started.ticket,phase:'listening'})
  await p.locator('.dot-live-box .ss-phase.active').waitFor()
  await emit({type:'studio',ticket:started.ticket,you:'Open LinkedIn'})
  await emit({type:'studio',ticket:started.ticket,phase:'working'})
  await emit({type:'studio',ticket:started.ticket,step:'MCP · mcp__docs__search'})
  await emit({type:'studio',ticket:started.ticket,she:'Opened LinkedIn.'})
  await emit({type:'studio',ticket:started.ticket,phase:'ready'})
  await p.waitForFunction(()=>{
    const t=document.querySelector('.dot-live-feed')?.textContent||''
    return t.includes('Open LinkedIn')&&t.includes('mcp__docs__search')&&t.includes('Opened LinkedIn.')
  })
  await shot('dot-live')
  await click('Speak')
  assert.equal((await last()).op,'live_talk')
  await label('Live message for Dot').fill('Check tasks')
  await p.getByRole('button',{name:'Send to live Dot'}).click()
  const typed=await last()
  assert.equal(typed.op,'live_ask');assert.equal(typed.words,'Check tasks')

  // Minimizing Dot keeps Live Dot running in DotPill.
  await click('Minimise Dot')
  assert.match(await p.locator('.dot-pill').innerText(),/Paused/)
  await p.locator('.dot-pill').click()
  await click('Stop Dot')
  assert.equal((await last()).op,'stop')
  await emit({type:'studio',ticket:started.ticket,end:true,status:'Stopped'})
  await p.getByRole('button',{name:'Start Live Dot',exact:true}).waitFor()
  await click('Minimise Dot')

  // Setup page & Settings page.
  await click('Setup')
  await p.getByRole('heading',{name:'Set up ArimaOps & Dot'}).waitFor()
  await shot('setup')
  await click('Settings')
  await p.getByRole('heading',{name:'Settings'}).waitFor()
  await click('Dot & Avatar')
  await p.getByRole('button',{name:'Show Dot avatar'}).waitFor()
  await shot('settings-avatar')
  await click('MCP & Skills')
  await p.getByText('Demo Skill').waitFor()
  await p.getByText('docs').waitFor()
  await p.getByText('plug1').waitFor()
  await shot('settings-ext')

  for(const width of [320,820,1360]){
    await p.setViewportSize({width,height:750})
    assert.ok(await p.locator('.surface').evaluate(d=>d.scrollWidth<=d.clientWidth+1),'overflow at '+width)
  }
  console.log('PASS · unified Dot live flow, hologram controls, frameless window buttons, Setup & Settings pages, MCP & Skills discovery, responsive layout')
}

async function test(){
  fs.mkdirSync(repo);fs.mkdirSync(bin);execFileSync('git',['init','-q'],{cwd:repo})
  execFileSync('git',['-c','user.name=Test','-c','user.email=user@example.org','commit','--allow-empty','-qm','demo'],{cwd:repo})
  for(const name of ['claude','codex','copilot','gh','agy']){
    fs.copyFileSync('src/test_cli.sh',bin+'/'+name)
    fs.chmodSync(bin+'/'+name,0o700)
  }
  const local=path.join(os.homedir(),'.local/opt/tesseract-5')
  if(fs.existsSync(local)){
    fs.mkdirSync(dir+'/.local/opt',{recursive:true});fs.symlinkSync(local,dir+'/.local/opt/tesseract-5')
  }
  app=spawn(process.env.ARIMA_DESK_BINARY||path.resolve('arimaops-desk'),['--serve-http',String(port),'--state',dir+'/state',repo],
    {env:{...process.env,HOME:dir,PATH:bin+':/usr/bin:/bin'},stdio:['ignore','pipe','inherit']})
  await Promise.race([once(app,'exit').then(()=>{throw Error('app exited')}),once(app.stdout,'data')])
  browser=await chromium.launch({executablePath:process.env.ARIMA_BROWSER||'/usr/bin/google-chrome'})
  p=await browser.newPage({viewport:{width:1360,height:850}})
  const errors=[]
  p.on('pageerror',e=>errors.push(e.message));p.setDefaultTimeout(6500)
  await p.goto('http://127.0.0.1:'+port)
  await label('What should we do?').fill('Keep this draft')

  // Verify Screen Studio is gone and HTTP mode isolates live controls.
  assert.equal(await p.getByRole('button',{name:'Screen Studio'}).count(),0)
  await p.locator('.dot-pill').click()
  assert.equal(await p.getByRole('button',{name:'Start Live Dot'}).count(),0)
  assert.equal(await p.getByRole('button',{name:'Set Gemini key'}).count(),0)
  await click('Minimise Dot')

  // Capture & mark now lives inside Files & tools -> Screen.
  await click('Files & tools')
  await p.getByRole('button',{name:'Screen',exact:true}).click()
  await click('Try an example')
  const surface=p.locator('.ss-image')
  await surface.waitFor()
  await click('Read text')
  await label('Extracted text').waitFor()
  const raw=await label('Extracted text').inputValue()
  assert.match(raw,/example.com/i)
  await click('Cover')
  const {x,y,width:w,height:h}=await surface.boundingBox()
  await p.mouse.move(x+.691*w,y+.012*h);await p.mouse.down()
  await p.mouse.move(x+.99*w,y+.108*h,{steps:8});await p.mouse.up()
  assert.equal(await label('Extracted text').count(),0)
  await click('Pin');await p.mouse.click(x+.75*w,y+.74*h)
  await label('Pin 1').fill('The preview failed. Show the missing path here.')
  await label('Review notes').fill('Explain the failed release and suggest a fix.')
  await click('Read text')
  await label('Extracted text').waitFor()
  const clean=await label('Extracted text').inputValue()
  assert.match(clean,/Missing output/i);assert.doesNotMatch(clean,/sample|example.com/i)
  const [file]=await Promise.all([p.waitForEvent('download'),click('Save PNG')])
  await file.saveAs(dir+'/export.png')
  const pixel=execFileSync('convert',[dir+'/export.png','-crop','1x1+1000+40','-depth','8','rgb:-'])
  assert.deepEqual([...pixel],[6,8,10])
  await click('Stage screen notes')
  await p.getByRole('button',{name:/^Add to draft/}).click()
  const task=await label('What should we do?').inputValue()
  assert.match(task,/Keep this draft[\s\S]+Pin 1[\s\S]+Missing output/i)
  assert.doesNotMatch(task,/sample|example.com/i)

  await dotLiveAndSetup()
  assert.deepEqual(errors,[])
  console.log('PASS · embedded Capture & mark OCR/redaction/export, Dot HTTP isolation, staging to draft')
}
test().catch(async e=>{console.error(e);process.exitCode=1;if(p)await shot('error')}).finally(async()=>{
  await browser?.close()
  if(app&&app.exitCode===null){app.kill();await once(app,'exit')}
  fs.rmSync(dir,{recursive:true,force:true})
})
