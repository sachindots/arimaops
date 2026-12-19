const {readFileSync:read,writeFileSync:write}=require('node:fs')
const app=read('public/index.html','utf8')
if(!app.includes('data-mode="demo"')||!app.includes('<!--ARIMA_SEED-->'))throw Error('Build the offline demo first.')
const face=app.match(/@font-face\{[^}]+\}/)[0]
const source=JSON.stringify(app).replaceAll('<','\\u003c')
const result=read('ui/guide.html','utf8').replace('/*FONT*/',()=>face).replace('/*DEMO*/null',()=>source)
write('ArimaOps-Layout.html',result)
console.log('Built standalone interactive screen plan · '+Buffer.byteLength(result)+' bytes')
