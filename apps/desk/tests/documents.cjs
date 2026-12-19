// Chromium, isolated home, real Rust bridge, disposable Git repository and a loopback TLS server.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os'),assert=require('node:assert/strict')
const {chromium}=require('playwright-core'),{once}=require('node:events'),{spawn,execFileSync}=require('node:child_process')
const dir=fs.mkdtempSync(path.join(process.env.TMPDIR||os.tmpdir(),'desk-docs-'))
const file=n=>path.join(dir,n),serverPath=path.resolve('tests/support/mcp.cjs')
let app,browser,page,server
const button=(name,root=page)=>root.getByRole('button',{name,exact:true})
const click=(name,root)=>button(name,root).click()
const label=name=>page.getByLabel(name,{exact:true})
const dialog=()=>page.getByRole('dialog',{name:'Files & tools',exact:true})
const preview=()=>label('Review the text to include')
const port=8000+process.pid%400
const address='http://127.0.0.1:'+port
async function stop(child){
  if(!child||child.exitCode!==null||child.signalCode)return
  const ended=once(child,'exit')
  if(child===app)process.kill(-child.pid,'SIGTERM')
  else child.kill()
  await ended
}
async function main(){
  const repo=file('Demo')
  fs.mkdirSync(repo)
  const git=(...args)=>execFileSync('git',args,{cwd:repo})
  git('init','-q')
  git('-c','user.name=Test','-c','user.email=test@example.invalid','commit','-qm','sample','--allow-empty')
  const local=path.join(os.homedir(),'.local/opt/tesseract-5')
  fs.mkdirSync(file('.local/opt'),{recursive:true})
  if(fs.existsSync(local))fs.symlinkSync(local,file('.local/opt/tesseract-5'))
  const bin=file('bin')
  fs.mkdirSync(bin)
  for(const tool of ['codex','agy','gh','copilot','claude']){
    fs.copyFileSync('src/test_cli.sh',file('bin/'+tool));fs.chmodSync(file('bin/'+tool),0o700)
  }
  execFileSync('openssl',['req','-x509','-nodes','-newkey','rsa:2048','-days','1','-subj','/CN=127.0.0.1','-addext','subjectAltName=IP:127.0.0.1','-keyout',file('key'),'-out',file('cert')],{stdio:'ignore'})
  server=spawn(process.execPath,[serverPath,file('key'),file('cert')],{stdio:['ignore','pipe','inherit']})
  const tlsPort=(await once(server.stdout,'data'))[0].toString().trim()
  // The ephemeral CA is visible only to this test process, never installed on the host.
  async function boot(tls){
    const exe=process.env.ARIMA_DESK_BINARY||path.resolve('arimaops-desk')
    const args=['--state',file('state'),'--serve-http',String(port),repo]
    app=spawn(tls?'/usr/bin/bwrap':exe,tls?['--die-with-parent','--bind','/','/','--ro-bind',file('cert'),'/etc/ssl/certs/ca-certificates.crt',exe,...args]:args,
      {detached:true,env:{...process.env,HOME:dir,PATH:bin+':/usr/bin:/bin'},stdio:['ignore','pipe','inherit']})
    await Promise.race([once(app.stdout,'data'),once(app,'exit').then(()=>{throw Error('Desk exited early')})])
  }
  await boot(false)
  browser=await chromium.launch({executablePath:process.env.ARIMA_BROWSER||'/usr/bin/google-chrome'})
  page=await browser.newPage({reducedMotion:'reduce'})
  page.setDefaultTimeout(7500)
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  await page.goto(address)
  await click('Files & tools')
  await label('Summarize CSV / TSV').check()
  await label('Choose attachments').setInputFiles({name:'sample.csv',mimeType:'text/csv',buffer:Buffer.from('lot,value\nA,2\nB,\n')})
  assert.match(await preview().inputValue(),/value · 1 empty/)
  await click('Save to library')
  await click('Add to draft · 1')
  assert.match(await label('What should we do?').inputValue(),/Reference document · sample.csv/)
  await page.reload()
  await click('Files & tools');await click('Library',dialog())
  await dialog().getByRole('button',{name:/^sample.csv/}).click()
  assert.match(await preview().inputValue(),/2 rows/)
  await click('Remove from draft')
  console.log('PASS · local CSV summary, task attachment and persistent project library')
  if(process.env.ARIMA_SAMPLE_PDF){
    await click('Files',dialog())
    for(const name of ['ARIMA_SAMPLE_PDF','ARIMA_SCAN_PDF','ARIMA_DOCX']){
      if(!process.env[name])continue
      await label('Choose attachments').setInputFiles(process.env[name])
      const text=await preview().inputValue()
      assert.match(text,name==='ARIMA_SCAN_PDF'?/OCR[\s\S]*Assay/i:name==='ARIMA_DOCX'?/Sample report/:/Page 1 of/)
      await click('Remove from draft')
      console.log('PASS · '+name)
    }
  }
  await click('MCP',dialog())
  await label('Server name').fill('Local echo')
  await label('Executable path').fill(process.execPath)
  await label('Arguments · JSON array').fill(JSON.stringify([serverPath]))
  await click('Save server')
  await click('List tools')
  await click('Cancel')
  await page.getByText('Cancelled. No server contacted.',{exact:true}).waitFor()
  for(const transport of ['stdio','https']){
    if(transport==='https'){
      await page.goto('about:blank');await stop(app);await boot(true);await page.goto(address);await click('Files & tools');await click('MCP',dialog())
      await label('Transport').selectOption('https')
      await label('HTTPS endpoint').fill('https://127.0.0.1:'+tlsPort+'/mcp')
      await label('Optional bearer token · never saved').fill('local-test')
      assert.equal(await label('Optional bearer token · never saved').inputValue(),'local-test')
    }
    await click('List tools');await button('Approve once').waitFor()
    if(transport==='https')assert.match(await page.getByRole('dialog',{name:'Approve this MCP operation?'}).innerText(),/Includes the bearer token/)
    await click('Approve once')
    await label('Tool arguments · JSON object').fill('{"text":"verified"}')
    await click('Review tool call')
    const approval=page.getByRole('dialog',{name:'Approve this MCP operation?'})
    await approval.waitFor()
    assert.match(await approval.innerText(),/verified/)
    assert(!((await approval.innerText()).includes('local-test')))
    await click('Approve once')
    assert.equal(await preview().inputValue(),'Echo verified')
    await click('Remove from draft')
    console.log('PASS · approved '+transport+' MCP discovery, call and output preview')
  }
  await page.setViewportSize({width:360,height:750})
  assert(await dialog().evaluate(el=>el.scrollWidth<=el.clientWidth+1))
  assert.deepEqual(errors,[])
}
main().catch(async e=>{console.error(e.message,(await page?.locator('body').innerText().catch(()=>'')||'').slice(-480));process.exitCode=1}).finally(async()=>{
  await browser?.close()
  for(const child of [app,server])await stop(child)
  fs.rmSync(dir,{recursive:true,force:true})
})
