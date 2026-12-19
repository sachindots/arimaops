// The product's main promise, end to end: the real backend, Git, files, SQLite and sandboxed check in real Chromium.
// Only the agent CLI and native dialogs are stand-ins. No provider is contacted.
const assert=require('node:assert/strict'),fs=require('node:fs'),os=require('node:os'),path=require('node:path')
const {spawn,execFileSync}=require('node:child_process')
const {once}=require('node:events')
const {chromium}=require('playwright-core')
const executablePath=process.env.ARIMA_BROWSER||[chromium.executablePath(),'/usr/bin/google-chrome','/usr/bin/chromium'].find(f=>fs.existsSync(f))
let temp
const port=7500+process.pid%400
const at=(...p)=>path.join(temp,...p)
let app,browser,page
const errors=[]
async function boot(){
  app=spawn('/usr/bin/python3',['-B','-W','ignore','tests/browser_desk.py','--state',at('state'),'--port',String(port),'--path',at('bin')],
    {stdio:['ignore','pipe','inherit'],env:{...process.env,HOME:at('home')}})
  await Promise.race([once(app.stdout,'data'),once(app,'exit').then(([code])=>{throw Error('Browser server exited with '+code)})])
}
const open=async()=>{await page.goto('http://127.0.0.1:'+port);await page.locator('#app main').waitFor()}
const button=(name,root=page)=>root.getByRole('button',{name,exact:true})
const dot=()=>page.getByRole('dialog',{name:'Dot',exact:true})
const ask=()=>dot().getByLabel('Ask Dot',{exact:true})
const status=text=>page.locator('.task-status strong').getByText(text,{exact:true}).waitFor()
const row=goal=>page.locator('.run-list .run-row').filter({hasText:goal})
const summon=async()=>{await page.keyboard.press('Control+Space');await ask().waitFor()}
const say=async text=>{await ask().fill(text);await page.keyboard.press('Enter')}
const pass=text=>console.log('PASS · '+text)

async function main(agent){
  // Bubblewrap replaces /tmp. The stand-in CLI must still be executable in the sandbox.
  const base=process.env.TMPDIR&&!/^\/tmp(?:\/|$)/.test(process.env.TMPDIR)?process.env.TMPDIR:path.join(os.homedir(),'.cache')
  fs.mkdirSync(base,{recursive:true})
  temp=fs.mkdtempSync(path.join(base,'arima-tasks-'))
  console.log('Task journey · '+agent)
  for(const dir of ['bin','home','projects'])fs.mkdirSync(at(dir))
  for(const name of ['claude','copilot','codex','agy','gh']){
    const fake=['claude','copilot'].includes(name)?'tests/fake_'+name+'.py':'src/test_cli.sh'
    fs.copyFileSync(fake,at('bin',name))
    fs.chmodSync(at('bin',name),0o700)
  }
  await boot()
  browser=await chromium.launch({executablePath,headless:true,timeout:12000})
  page=await browser.newPage({viewport:{width:1180,height:800},reducedMotion:'reduce'})
  page.setDefaultTimeout(9000)
  page.on('pageerror',e=>errors.push(e.message))
  await open()

  await page.getByRole('heading',{name:'What would you like to build?'}).waitFor()
  await summon()
  await ask().fill('write a greeting')
  await button('Add project',dot()).click()
  await page.getByLabel('Project name',{exact:true}).fill('Hello')
  await page.getByLabel('Folder',{exact:true}).fill(at('projects'))
  await button('Create').click()
  const compose=page.getByLabel('What should we do?',{exact:true})
  await page.getByRole('heading',{name:'Hello',exact:true}).waitFor()
  assert.equal(await compose.inputValue(),'write a greeting')
  const root=at('projects/Hello'),git=(...a)=>execFileSync('git',a,{cwd:root,encoding:'utf8'})
  assert.equal(git('rev-list','--count','HEAD').trim(),'1')
  pass('first run · Dot carries the request into a new project with one initial commit')

  await page.getByLabel('Agent',{exact:true}).selectOption(agent)
  if(agent==='Copilot'){
    const model=page.getByLabel('Model',{exact:true})
    await model.selectOption('sample-2')
    await page.getByLabel('Effort',{exact:true}).selectOption('high')
  }
  await button('Start').waitFor()
  await page.waitForFunction(()=>!document.querySelector('.start-line button.primary').disabled)
  await compose.press('Enter')
  await button('Cancel').click()
  assert.equal(await compose.inputValue(),'write a greeting')
  await compose.press('Enter')
  await button('Allow and start').click()
  await status('Needs review')
  await page.getByText('Edited greeting.txt').waitFor()
  await page.locator('.patch .insert').getByText('+hello').waitFor()
  assert(!fs.existsSync(path.join(root,'greeting.txt')),'project changed before Apply')
  assert.equal(await page.locator('.markdown img').count(),0)
  assert.notEqual(await page.title(),'markup ran')
  pass('consent, live steps, diff, inert reply, untouched project')

  await button('Edit project check').click()
  const check=page.getByRole('textbox',{name:'Project check',exact:true})
  await page.waitForFunction(()=>document.activeElement?.ariaLabel==='Project check')
  await check.fill('grep -q world greeting.txt')
  await check.press('Enter')
  await status('Check failed')
  await button('Fix the check').click()
  await page.keyboard.type(' please')
  await page.keyboard.press('Enter')
  await status('Needs review')
  await page.getByText('Check passed').waitFor()
  await page.getByText('Received the failing output.').waitFor()
  pass('check runs in the sandbox, its failure reaches the agent, the fix passes')

  await summon()
  await say('apply')
  await button('Apply to Hello',dot()).click()
  await dot().getByText('Applied to Hello').waitFor()
  assert.equal(fs.readFileSync(path.join(root,'greeting.txt'),'utf8'),'hello world\n')
  assert.equal(git('status','--short').trim(),'?? greeting.txt')
  await button('Undo',dot()).click()
  await dot().getByText(/Undone/).waitFor()
  assert.equal(git('status','--short'),'')
  pass('apply and undo from Dot change exactly the reviewed file')

  await button('New task',dot()).click()
  for(const [text,label] of [['Why is this slow?','Choose action'],['stop the server and fix login','Start as a task'],['Which agents are running?','Ask'],['stop','Stop']]){
    await ask().fill(text)
    await button(label,dot()).last().waitFor()
  }
  await say('What changed in Hello?')
  await dot().getByText(/Not applied yet · greeting.txt/).waitFor()
  pass('questions, commands and tasks are told apart')

  await say('wait for a while')
  await dot().getByText('Started in Hello with '+agent).waitFor()
  await page.keyboard.press('Control+Space')
  await dot().waitFor({state:'detached'})
  await page.locator('.dot-pill').getByText(/Thinking/).waitFor()
  await summon()
  await dot().locator('.run-row').filter({hasText:'wait for a while'}).getByRole('button',{name:'Reply',exact:true}).click()
  await say('change of plan')
  await page.locator('.dot-pill').getByText(/need/).waitFor()
  await dot().locator('.run-row').filter({hasText:'wait for a while'}).getByText('1 file').waitFor()
  pass('closing Dot keeps work going, a reply redirects the same task')

  await button('New task',dot()).click()
  await say('wait again')
  await dot().getByText('Read README.md').waitFor()
  await page.keyboard.press('Escape');await page.keyboard.press('Escape')
  await page.getByRole('status').getByText('Stopped wait again').waitFor()
  pass('Esc twice stops the task Dot was showing')

  await page.getByRole('navigation').getByRole('button',{name:'Hello'}).first().click()
  await compose.fill('loop forever')
  await compose.evaluate(el=>{for(let i=0;i<3;i++)el.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}))})
  await page.getByText(agent+' has made the same edit 4 times.').waitFor()
  await button('Back to tasks').click()
  assert.equal(await row('loop forever').count(),1)
  await row('loop forever').getByRole('button',{name:'Stop',exact:true}).click()
  await row('loop forever').getByText(/Stopped/).waitFor()
  await compose.fill('limit please');await compose.press('Enter')
  await status('Failed')
  await page.getByText(/Usage limit reported/).waitFor()
  pass('repeated Enter starts one task, limits are explained')

  await button('Back to tasks').click()
  for(let i=1;i<=4;i++){
    await compose.fill('wait in slot '+i)
    await compose.press('Enter')
    await page.getByText('Read README.md',{exact:true}).waitFor()
    await button('Back to tasks').click()
  }
  await compose.fill('wait for slot five')
  assert(await button('Start').isDisabled())
  await page.getByText(/Four tasks are working/).first().waitFor()
  for(let i=1;i<=4;i++){
    await button('Stop',row('wait in slot '+i)).click()
    await row('wait in slot '+i).getByText(/Stopped/).waitFor()
  }
  pass('four active tasks fill the available slots and Stop releases them')
  await compose.fill('wait for a crash');await compose.press('Enter')
  await page.getByText('Read README.md').waitFor()
  const agents=()=>execFileSync('ps',['-eo','args='],{encoding:'utf8'}).split('\n')
    .filter(line=>line.includes(at('bin',agent.toLowerCase())+' ')).length
  assert(agents()>0)
  app.kill('SIGKILL');await once(app,'exit')
  await page.waitForTimeout(400)
  assert.equal(agents(),0,'the agent outlived a crash')
  await boot();await open()
  await row('wait for a crash').getByText('Interrupted').waitFor()
  await row('write a greeting').getByRole('button',{name:'Review',exact:true}).waitFor()
  pass('a crash ends its agent, every task survives the restart')
  await button('Continue',row('wait for a crash')).click()
  await page.getByLabel('Ask for changes…',{exact:true}).fill('change after restart')
  await button('Continue').click()
  await page.locator('.patch .insert').getByText('+redirected').waitFor()
  assert(!fs.existsSync(path.join(root,'plan.txt')))
  assert.equal(git('rev-list','--count','HEAD').trim(),'1')
  assert.equal(git('status','--short'),'')
  if(agent==='Copilot'){
    await button('Back to tasks').click()
    await compose.fill('pair of changes')
    await compose.press('Enter')
    await status('Needs review')
    const local=path.join(root,'other.txt')
    fs.writeFileSync(local,'local\n')
    await button('Apply to project').click()
    await page.getByText(/Nothing was applied/).waitFor()
    await button('Choose files').click()
    await page.getByRole('checkbox',{name:/other.txt/}).uncheck()
    await button('Apply selected · 1').click()
    await status('Applied to Hello')
    assert.equal(fs.readFileSync(local,'utf8'),'local\n')
    assert.equal(fs.readFileSync(path.join(root,'greeting.txt'),'utf8'),'hello world\n')
    await button('Undo').click()
    await status('Needs review')
    assert.equal(fs.readFileSync(local,'utf8'),'local\n')
    assert(!fs.existsSync(path.join(root,'greeting.txt')))
    fs.unlinkSync(local)
    await button('Apply to project').click()
    await status('Applied to Hello')
    git('config','user.name','Desk test')
    git('config','user.email','test@example.org')
    await button('Commit…').click()
    await page.getByLabel('Commit message').fill('Reviewed pair')
    await button('Create local commit').click()
    await page.getByText(/Committed ·/).waitFor()
    assert.equal(git('status','--short'),'')
    assert.equal(git('log','-1','--format=%s').trim(),'Reviewed pair')
    pass('partial Apply keeps local conflicts, Undo restores the review, optional commit uses reviewed files')
  }
  assert.deepEqual(errors,[])
}
async function cleanup(){
  await browser?.close()
  if(app&&app.exitCode===null&&!app.signalCode){app.kill();await once(app,'exit')}
  if(temp)fs.rmSync(temp,{recursive:true,force:true,maxRetries:5})
  app=browser=page=temp=undefined
}
;(async()=>{for(const agent of ['Claude','Copilot']){await main(agent);await cleanup()}})().catch(async e=>{
  console.error('FAILED',String(e.message).slice(0,600));console.error((await page?.locator('body').innerText().catch(()=>''))?.slice(0,900))
  process.exitCode=1
}).finally(cleanup)
