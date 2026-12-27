import type { AgentInfo, AgentSpawnInput, EngineInterface, Register } from 'claude-code'

// `/helpers on` lets the sessions of a project split their work over several agents. It holds for the project in
// which it was typed, until `/helpers off`.
//
// Claude gets the rules when it is switched on, and again whenever a conversation starts or was compacted. Only the
// main conversation gets them. The number is not left to the rules: a helper too many is refused, and so are helpers
// of helpers.

const MOST = 3

// Reads a web page where Claude has no tool for it. It is no helper.
const TOOLS = new Set(['web-fetch'])

const rules = (most: number) => `\
The user has switched on several agents in this project with /helpers: you and up to ${many(most)} at the same time.
That is their request to use the Agent tool, you need no other.

- Split work whose parts need not wait for each other. A small task gets no helper.
- Start helpers in the background, as general-purpose agents and without \`model\`: they have your model and effort.
- Nobody waits for something slow. One runs the game, the emulator or the long build and writes a log from its first
  second. One follows that log while it grows (Monitor, or only its new lines) and starts on what it finds. One does
  a part that has nothing to do with it.
- A helper knows nothing but what you write to it: the goal, its part, its files, the path of the log, what is already
  known, and what it reports at the end.
- No two change the same file. Only one runs heavy programs at a time.
- You put the parts together, test the whole, commit, and you alone talk to the user. Tell a helper when something
  changes for it, and stop one that is no longer needed.`

const OVER = `\
The user has switched off several agents in this project. Start no more helpers unless they ask for it. Those that
still work may finish.`

const many = (most: number) => `${most} helper${most === 1 ? '' : 's'}`

const isWorking = (agent: AgentInfo) =>
  agent.kind === 'local_agent' && !TOOLS.has(agent.type) && ['pending', 'running', 'waiting'].includes(agent.status)

// The calls of the Agent tool. A skill can start an agent of its own, that one is no helper.
const calls = new Set<string>()

async function project($: EngineInterface) {
  return (await $.session.repo())?.root ?? (await $.session.root())
}

// How many helpers a session of this project may have, 0 when it is switched off.
async function allowed($: EngineInterface) {
  const most = await $.store.get(`most:${await project($)}`)

  return typeof most === 'number' ? most : 0
}

async function allow($: EngineInterface, most: number) {
  const key = `most:${await project($)}`
  if (most > 0) await $.store.set(key, most)
  else await $.store.delete(key)
}

async function helpers($: EngineInterface) {
  return (await $.agent.list()).filter(isWorking)
}

function names(agents: readonly AgentInfo[]) {
  return agents.map(agent => `"${agent.description}"`).join(', ')
}

// Two helpers that start at the same moment must not both get the last place.
let last: Promise<unknown> = Promise.resolve()
function inTurn<T>(work: () => Promise<T>) {
  const mine = last.then(work, work)
  last = mine.catch(() => undefined)

  return mine
}

// Why this agent may not start, if it may not.
async function refusal($: EngineInterface, e: AgentSpawnInput) {
  const most = await allowed($)
  const isHelper = calls.has(e.tool_use_id) || e.resume !== undefined
  if (most === 0 || !isHelper || e.isTeammate || e.workflow || TOOLS.has(e.subagentType)) return undefined
  if (e.parentAgentId !== undefined) {
    return 'A helper starts no helpers here. Do this part yourself, or say in your report what is left.'
  }
  const working = await helpers($)
  if (working.length < most) return undefined

  const who = `${working.length} of ${most} helpers work already: ${names(working)}.`

  return `${who} Do this part yourself, or wait until one is done.`
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: 'helpers',
      description: 'Let Claude split the work of this project over several agents',
      argumentHint: 'on | off | 1-3',
      immediate: true,
    })

    return next(e)
  })

  on('classic.SessionStart', async ($, e, next) => {
    const result = await next(e)
    const most = await allowed($)

    return most === 0 ? result : { ...result, additionalContext: [...(result.additionalContext ?? []), rules(most)] }
  })

  on('command.run', { command: 'helpers' }, async ($, e) => {
    const say = (...text: string[]) => ({ text: text.filter(Boolean).join(' '), isTextDisplayOnly: true as const })
    const before = await allowed($)
    const working = await helpers($)
    const word = e.args.trim().toLowerCase()
    const wanted = word === 'on' ? before || MOST : word === 'off' ? 0 : word === '' ? before : Number(word)
    if (!Number.isInteger(wanted) || wanted < 0 || wanted > MOST) {
      return say(`/helpers on, /helpers off, or a number up to ${MOST}`)
    }
    if (wanted !== before) {
      await allow($, wanted)
      const text = wanted === 0 ? OVER : rules(wanted)
      await $.session.append({ message: { type: 'user', content: [{ type: 'text', text }] } })
    }
    const now = working.length > 0 ? `Working now: ${names(working)}.` : ''
    if (wanted === 0) {
      return say('Several agents are off in this project.', now, word === 'off' ? '' : '/helpers on allows them.')
    }

    return say(
      `Several agents are on in this project: each session with up to ${many(wanted)}.`,
      now,
      `Your limits are used up to ${wanted + 1} times as fast. /helpers off ends it.`,
    )
  })

  on('tool.call', { tool: 'Agent' }, ($, e, next) => {
    calls.add(e.tool_use_id)

    return next(e)
  })

  on('agent.spawn', ($, e, next) =>
    inTurn(async () => {
      const deny = await refusal($, e)

      return deny === undefined ? next(e) : { deny }
    }),
  )
}
