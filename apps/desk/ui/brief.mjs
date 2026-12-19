// Explicit edits only. Never rewrite a file attachment, memory or chat history.
export function trimRepeats(text){
  const lines=text.split('\n')
  return lines.filter((row,i)=>!i||row!==lines[i-1]).join('\n')
}

export function taskPacket(body,check,card,skill){
  const parts=[]
  if(card)parts.push(card)
  if(skill)parts.push('Selected project instructions\n'+skill.trim())
  parts.push((parts.length?'Task\n':'')+body.trim())
  if(check.trim())parts.push('Acceptance check\n'+check.trim())
  return parts.join('\n\n')
}
