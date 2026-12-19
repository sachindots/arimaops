import {test} from 'node:test'
import assert from 'node:assert/strict'
import {taskPacket,trimRepeats} from '../ui/brief.mjs'
test('a skill is included only when selected and does not replace evidence',()=>{
  assert.equal(taskPacket('Goal','',null,null),'Goal')
  assert.equal(taskPacket('Goal','Test','Guide','Local'), 'Guide\n\nSelected project instructions\nLocal\n\nTask\nGoal\n\nAcceptance check\nTest')
})
test('compact only exact adjacent duplicates, preserve indentation and mixed languages',()=>{
  assert.equal(trimRepeats('அடுத்து\nஅடுத்து\n A\nA\n\n\nA\n'), 'அடுத்து\n A\nA\n\nA\n')
})
