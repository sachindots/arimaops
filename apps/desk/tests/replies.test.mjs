import assert from 'node:assert/strict'
import test from 'node:test'
import {parseArtifact,parseQuestion} from '../ui/replies.mjs'

const q={component:'ChoicePicker',id:'root',label:'Ship which build?',options:[{label:'Stable',value:'a'},{label:'Preview',value:'b'}],value:[]}
test('accept one literal choice picker or a matching A2UI surface',()=>{
  assert.deepEqual(parseQuestion(JSON.stringify(q)),q)
  const messages=[{version:'v0.9.1',createSurface:{surfaceId:'one',catalogId:'https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json'}},
    {version:'v0.9.1',updateComponents:{surfaceId:'one',components:[q]}}]
  assert.deepEqual(parseQuestion(JSON.stringify(messages)),q)
  messages[1].updateComponents.surfaceId='another'
  assert.equal(parseQuestion(JSON.stringify(messages)),null)
})
test('untrusted actions, incomplete responses, duplicate or preselected answers stay raw',()=>{
  for(const extra of [{component:'Button'},{label:{call:'openUrl'}},{value:['b']},{options:[q.options[0],q.options[0]]},
    {action:{event:'send'}},{label:'bad\nlabel'},{options:[null,null]},{variant:'multipleSelection'}])
    assert.equal(parseQuestion(JSON.stringify({...q,...extra})),null)
  for(const raw of ['hello','[null,null]','{}','{','null','[{},{}]','[1]'])assert.equal(parseQuestion(raw),null)
})
test('artifacts are a single file and preserve indentation and line endings',()=>{
  const file=(name,body)=>'```artifact '+name+'\n'+body+'\n```'
  const content='  <script>doNothing()</script>\r\n  x = 2\n'
  assert.deepEqual(parseArtifact(file('report.html',content)),{name:'report.html',content})
  for(const name of ['../outside','/etc/file','a/b','a\\b','.env','demo..py','a.','a'.repeat(81)])assert.equal(parseArtifact(file(name,'text')),null)
  for(const body of ['','\0','a\n```\n```artifact next.txt\nb','  '])assert.equal(parseArtifact(file('test.md',body)),null)
})
