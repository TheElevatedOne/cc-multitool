import type { EngineInterface, Register } from 'claude-code'

// /info <text>
// - Nothing running: a turn that saves the text to memory.
// - A turn is running: the model reads the text beside the result of its next tool call, as hook context. No message is
//   queued, no tool is stopped and nothing has to be answered.
// - The turn ended without another tool call: the text gets a short turn of its own. After Esc or an error it waits for
//   the next prompt instead.
//
// Hook context is on purpose. A row from `$.session.append` goes out as "Note from the info plugin, not from the user",
// and Haiku left such a note unused in two of four tests.

const note = (text: string) => `The user typed /info while you work. Extra information for the work in progress, in their own words:

${text}

Use it from here on and carry on in the same flow: no reply or confirmation, nothing else stopped or started because of
it. If it stays true after this task, add it to the project's memory the next time you update that.`

const SAVE = `/info: save to memory

The user typed \`/info\` to save the message beside this note to memory. Save it now. Do NOT implement, investigate or
start anything it describes.
`

const LATE = `/info: came in late

The user typed the message beside this note with \`/info\` while you were finishing, so your last answer did not know it.
If it changes the result, correct that now and say in one line what changed. If it does not, save it to memory:
`

const MEMORY = `
Where it goes, today's date on each entry:
- The project has \`.claude/memory.md\` or \`.claude/instructions.md\` at its git root, or the user's rules ask for a project
  memory in \`.claude/\`:
  - an idea, feature, bug to fix or task for later: \`.claude/memory.md\`, \`## Planned\`, as \`- [ ] YYYY-MM-DD item\`
  - a fact, finding, test result or decision: \`.claude/memory.md\`, \`## Notes\` (or the section that already covers it)
  - a standing rule ("always", "never", "from now on"): \`.claude/instructions.md\`
  Create a missing file or section, and keep both files in \`.git/info/exclude\`.
- Otherwise: one file per fact in the auto memory directory of this session plus its line in \`MEMORY.md\`.
- There is no such directory either: \`~/.claude/CLAUDE.md\` for what is true everywhere, the project's \`CLAUDE.md\` for the rest.
Several things in one message are several entries.

Rules:
- Keep the user's meaning and every detail; tidy the wording only. Dictated names may be garbled: match them to the project.
- If an entry already covers it, update that entry instead of adding a second one.
- If nothing was written after \`/info\`, save what the user last said they want remembered; if there is nothing like that, ask.
- Reply with one line: what was saved and where.`

const NOTHING = '(nothing written after /info)'

// the main loop's running turn, and what was typed during it and not read yet
let turn: string | undefined
let waiting: string[] = []

// The rules go beside the prompt as a note, so that the screen shows only what the user wrote.
async function rules($: EngineInterface, text: string) {
  await $.session.append({
    message: { type: 'user', name: 'info.rules', content: [{ type: 'text', text: text + MEMORY }] },
  })
}

// Takes what waits, and marks on the screen where the model read it. The model does not get that line.
async function take($: EngineInterface) {
  const text = waiting.join('\n\n')
  waiting = []
  await $.session.append({
    message: { type: 'system', name: 'info.read', content: [{ type: 'text', text: `/info read: ${text}` }] },
  })

  return note(text)
}

function hold($: EngineInterface, text: string) {
  waiting.push(text)
  $.ui.toast('Claude reads it with its next step')
}

// The name is refused as long as a skill or command file called `info` is loaded, and a plugin that did not change is
// not started again by /reload-plugins. So it is tried again for a minute.
async function offer($: EngineInterface, tries: number) {
  try {
    await $.command.register({
      name: 'info',
      description: 'Save something to memory; while Claude works, hand it over without interrupting',
      argumentHint: '<text>',
      immediate: true,
    })
  } catch {
    if (tries > 0) $.clock.after(3000, () => void offer($, tries - 1))
  }
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await offer($, 20)

    return next(e)
  })

  on('turn.start', ($, e, next) => {
    if (e.agentId === undefined) turn = e.turnId

    return next(e)
  })

  on('tool.call', async ($, e, next) => {
    const result = await next(e)
    // a subagent's call, a plugin's own call, a refused one and one that Esc stopped carry nothing to the model
    if (waiting.length === 0 || e.agentId !== undefined || next.origin.plugin !== 'engine') return result
    if (result.deny !== undefined || next.signal.aborted) return result

    return { ...result, context: [...(result.context ?? []), await take($)] }
  })

  on('turn.complete', async ($, e, next) => {
    const result = await next(e)
    if (e.agentId !== undefined) return result
    turn = undefined
    if (waiting.length === 0 || e.reason !== 'answer') return result
    const text = waiting.join('\n\n')
    waiting = []
    await rules($, LATE)
    void $.prompt.submit({ text, asUser: true })

    return result
  })

  // what waited through Esc or an error goes with the next prompt
  on('prompt.submit', async ($, e, next) => {
    if (waiting.length === 0 || turn !== undefined || e.command || e.isMeta) return next(e)
    const held = waiting
    const result = await next({ ...e, context: [...(e.context ?? []), await take($)] })
    if (result.drop !== undefined) waiting = [...held, ...waiting]

    return result
  })

  on('command.run', { command: 'info' }, async ($, e) => {
    const text = e.args.trim()
    if (turn === undefined) {
      const prompt = { text: text || NOTHING, asUser: true } as const
      await rules($, SAVE)
      try {
        await $.prompt.submit({ ...prompt, consent: 'Typed /info' })
      } catch {
        // not typed at this computer (the phone, another program): such a turn may only start outside this hook
        $.clock.after(1, () => void $.prompt.submit(prompt))
      }

      return {}
    }
    if (!text) return { text: 'Write the information after /info' }
    if (/\[Image #\d+\]/.test(text)) {
      return { text: 'Not handed over: /info takes text only while Claude works. Send a picture as a normal message.' }
    }
    hold($, text)

    return {}
  })

  // the same, sent from the phone or the web while a turn runs
  on('session.receive', { origin: { kind: 'bridge' } }, ($, e, next) => {
    const text = /^\s*\/info\s+(\S[\s\S]*)$/.exec(e.text)?.[1]?.trim()
    if (!text || turn === undefined || e.agentId !== undefined) return next(e)
    hold($, text)

    return { consumed: 'handed to the running turn by /info' }
  })
}
