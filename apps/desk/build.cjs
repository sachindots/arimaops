const {readFileSync:read,writeFileSync:write,readdirSync}=require('node:fs')
const {buildSync}=require('esbuild')
const cards=Object.fromEntries(Object.keys(require('./routes.json').tasks).map(task=>{
  const body=read('playbooks/arima-'+task+'/SKILL.md','utf8').split('\n---\n')[1].trim()
  return [task,{title:body.split('\n')[0].slice(2),body:body.split('\n').slice(2).join('\n')}]
}))
const trace=require("./tests/csv-trace.json")
const js=buildSync({
  entryPoints:['ui/main.jsx'],bundle:true,write:false,minify:true,target:'es2020',legalComments:'none',
  alias:{react:'preact/compat'},jsx:'automatic',jsxImportSource:'preact',
  nodePaths:(process.env.NODE_PATH||'').split(':').filter(Boolean),
  loader:{'.svg':'text'}, define:{ARIMA_VERSION:JSON.stringify(require('./package.json').version),ARIMA_CARDS:JSON.stringify(cards),ARIMA_TRACE:JSON.stringify(trace),'process.env.NODE_ENV':'"production"'}
}).outputFiles[0].text
const licenses=readdirSync('licenses').map(f=>read('licenses/'+f,'utf8')).join('\n')
const face=(family,file,format,weight)=>'@font-face{font-family:"'+family+'";src:url(data:font/'+format+';base64,'+read('ui/'+file).toString('base64')+') format("'+format+'");font-weight:'+weight+';font-display:swap;}'
const css=face('Geist','Geist-Variable.woff2','woff2','100 900')+
  face('Geist Mono','GeistMono-Regular.ttf','truetype','400')+
  read('ui/styles.css','utf8')+read('ui/projects.css','utf8')+read('ui/tasks.css','utf8')+read('ui/studio.css','utf8')
const html='<!doctype html>\n<html lang="en" data-mode="demo"><head><meta charset="utf-8">'+
  '<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">'+
  '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; style-src \'unsafe-inline\'; script-src \'unsafe-inline\' file:; font-src data:; img-src data:; connect-src \'none\'; base-uri \'none\'; form-action \'none\'">'+
  '<title>ArimaOps Desk</title><style>'+css+'</style></head><body><div id="app"></div><!--ARIMA_SEED-->'+
  '<script>'+js.replace(/<\/script/gi,'<\\/script')+'</script><!--\n'+licenses.replaceAll('--','–')+'--></body></html>'
write('public/index.html',html)
console.log('Built self-contained UI · '+Buffer.byteLength(html)+' bytes')
