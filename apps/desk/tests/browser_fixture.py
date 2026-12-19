"""In-memory QA pages. No desktop bridge, filesystem routes, or provider process."""
import json
from pathlib import Path
import time

ROOT=Path(__file__).resolve().parents[1]
def fixture():
    seed={"at":int(time.time()*1000),"projects":[],"mic":True,"voice":True,"providers":["Claude","Codex","Antigravity","Copilot"],
          "notebooks":{"research_trial":{"meta":{"request":"Proceed with the interviews?"},"title":"Pricing study","brief":"Interview four studios",
          "notes":[{"text":"Local only","id":"private"}]}}}
    # Deliberately emulate just the client side of the desktop messaging interface.
    host="""<script type="application/json" id="initial">"""+json.dumps(seed)+"""</script>
    <script>
      window.testRequests=[]
      window.clips=[]
      window.questions=['ஒப்புதல்','Which agents are running?','approve this request']
      let capture,play
      window.webkit={messageHandlers:{desk:{postMessage(payload){
        const msg=JSON.parse(payload)
        if(msg.type==='dictate'){
          clearTimeout(capture)
          if(msg.start){
            window.arimaEvent({type:'voice',state:'listening'})
            const text=window.questions.shift()
            window.clips.push(text)
            capture=setTimeout(()=>window.arimaEvent({type:'voice',state:'off',text}),180)
          } else window.arimaEvent({type:'voice',state:'off'})
          return
        }
        if(msg.type==='speech'){
          clearTimeout(play)
          window.playing=!!msg.text
          window.arimaEvent({type:'speech',active:!!msg.text})
          if(msg.text)play=setTimeout(()=>window.arimaEvent({type:'speech',active:false}),window.speechDelay||170)
          return
        }
        if(msg.type==='tree')return window.arimaEvent({...msg,files:['config.json']})
        if(msg.type==='read')return window.arimaEvent({...msg,text:'{"rate":0}',digest:'sample'})
        if(msg.type==='check-edit')return window.arimaEvent({...msg,type:'checked-edit',error:'Check failed'})
        if(msg.type!=='review')return
        window.testRequests.push(msg)
        const m={...msg,type:'sent'}
        window.arimaEvent(m)
        for(const provider of msg.to){
          window.arimaEvent({...m,type:'answer',provider,text:provider+' fixture response',status:'done'})
        }
        if(msg.judge)window.arimaEvent({...m,type:'answer',provider:'Judge',text:'Combined fixture review by '+msg.judge,status:'done'})
      }}}}
    </script>"""
    return (ROOT/'public/index.html').read_text().replace('data-mode="demo"','data-mode="desktop"',1).replace('<!--ARIMA_SEED-->',host).replace("script-src 'unsafe-inline' file:","script-src 'unsafe-inline'")


def account_fixture():
    """Fictional logins only. Neither native launch nor model requests are connected."""
    now = int(time.time()*1000)
    profiles = [{"id":"system","provider":provider,"label":"System","state":"signedIn"}
                for provider in ("Claude","Codex","Antigravity","Copilot")]
    profiles[1].update(limits=[{"label":"5 hours","used":42,"reset":now+3600000}],updated=now)
    profiles[2]["state"]="signedOut"
    profiles.append({"provider":"Codex","id":"work","label":"Studio","state":"signedIn"})
    config={"workspaceControls":True, "accounts":{"profiles":profiles,"defaults":{},
            "copilot":{"login":"sample","plan":"Pro","unlimited":["Chat","Completions"],"error":"","updated":now,
                       "limits":[{"label":"AI credits · 150 of 200 left","used":25,"reset":now+86400000}]}},
            "agents":{p["provider"]:True for p in profiles},
            "history":{"fixture":{"attempts":[
              {"by":"Codex","account":"work","accountLabel":"Studio","status":"done","at":now-100,"ms":4500},
              {"by":"Claude","status":"failed","limited":True,"at":now-5000,"ms":3200}]}}}
    return fixture().replace('{"at":', json.dumps(config)[:-1]+', "at":',1).replace(
        'window.testRequests=[]','window.accountEvents=[];window.testRequests=[]').replace(
        'if(msg.type===\'dictate\')', """if(msg.type==='account'){
            window.accountEvents.push(msg)
            return
          }
          if(msg.type==='dictate')""")
