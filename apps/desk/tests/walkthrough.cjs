// Check the packaged walkthrough and all embedded entry points without a display.
// This is a DOM smoke test. It does not measure browser geometry or GTK rendering.
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict')
const guide=fs.readFileSync('ArimaOps-Layout.html','utf8')
const product=fs.readFileSync('public/index.html','utf8')
const elements=new Map()
function el(){
  return {children:[],style:{},clientWidth:1240,clientHeight:772,attrs:{},
    append(n){this.children.push(n)},add(n){this.children.push(n)},
    setAttribute(n,v){this.attrs[n]=v},removeAttribute(n){delete this.attrs[n]},scrollIntoView(){}}
}
const get=id=>{if(!elements.has(id))elements.set(id,el());return elements.get(id)}
const stage={document:{getElementById:get,createElement:el},window:{addEventListener(){}},
 location:{hash:''},Option:class{},ResizeObserver:class{observe(){}},innerWidth:1460}
vm.runInNewContext(guide.match(/<script>(.*?)<\/script>/s)[1],stage)
const src=fs.readFileSync('tests/interface.cjs','utf8')
const dom=src.slice(src.indexOf('const esc='),src.indexOf('const find='))
const checks={home:'Needs you',working:'Stop',task:'Apply to project',check:'Expected the error message to remain visible.',tasks:'Project check',add:'Project name',dot:'Sample workspace · No agents contacted.',palette:'Quick open',inbox:'Across all projects',evidence:'Open conflict',approval:'Approve',settings:'Project owner',chats:'Recent chats',chat:'Compare replies',assignment:'Exact draft',agents:'Recipients',compose:'Add to draft',review:'Stop Codex',compare:'My decision',message:'Quote in draft','new-branch':'Chat name',branch:'Empty file edge cases',files:'async function',terminal:'Type help',preview:'Sample preview',new:'Project name',notebook:'Ask agents',sources:'Sources',report:'Export',memory:'Keep for later',exercise:'Replay checks'}
const screens=get('index').children.filter(b=>b.onclick)
assert.equal(screens.length,Object.keys(checks).length)
const timers=new Set()
function schedule(fn,t){
 if(t>=4000)return 0
 const timer=setTimeout(()=>{timers.delete(timer);fn()},Math.min(10,t||0))
 timers.add(timer)
 return timer
}
async function test(){
 for(const width of [1440,390]){
  get(width===390?'phone':'desktop').onclick()
  for(const b of screens){
   b.onclick()
   const html=get('preview').srcdoc,screen=html.match(/data-screen="([\w-]+)"/)[1]
   assert.equal(html.replace(' data-screen="'+screen+'"',''),product)
   const env={html,assert,console,vm,process:{env:{SCREEN:screen,WIDTH:width}},setTimeout:schedule,clearTimeout,globalThis:{}}
   vm.runInNewContext(dom+';globalThis.root=root;globalThis.packets=packets',env)
   const {root,packets}=env.globalThis
   const ready=()=>root.textContent.includes(checks[screen])&&
     [...root.all()].every(el=>el.localName!=='dialog'||'open' in el.attrs)
   const limit=Date.now()+1500
   while(!ready()&&Date.now()<limit)await new Promise(resolve=>setTimeout(resolve,10))
   assert(root.textContent.includes(checks[screen]),screen+' at '+width)
   assert.equal(packets.length,0)
   if(width===390)assert(!root.outerHTML.includes('<aside class="rail">'))
   if(['notebook','sources','report'].includes(screen))assert(!root.textContent.includes('Files'))
   if(['agents','compare','message','dot','new-branch','evidence','approval','settings','compose','new','preview','add','palette','inbox','assignment','memory','exercise'].includes(screen)){
     assert(root.outerHTML.includes('open=""'),screen+' dialog')
   }
  }
 }
 get('next').onclick()
 assert.equal(get('title').textContent,'Home')
 get('next').onclick();get('back').onclick()
 assert.equal(get('title').textContent,'Home')
 console.log('PASS · '+screens.length+' scenes × 2 widths, navigation, dialog entry and embedded demo integrity')
}
test().catch(e=>{console.error(e);process.exitCode=1})
