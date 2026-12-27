import type { AgentInfo, AgentSpawnInput, On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

// Claude Code beneath the plugin: a project and its agents.
function play(on: On, root = '/work/lamp') {
  const seen = { agents: [] as AgentInfo[], root }
  mock.store(on)
  on('command.register', () => ({ value: { command: 'helpers' } }))
  on('session.start', (_, e) => ({ cwd: e.cwd }))
  on('session.repo', () => ({ value: { root: seen.root, remote: null } as never }))
  on('agent.list', () => ({ value: seen.agents }))
  on('classic.SessionStart', () => ({}))
  on('tool.call', () => ({ result: {} }))
  on('turn.start', (_, e) => ({ turnId: e.turnId }))
  on('turn.complete', () => ({ text: '' }))
  on('agent.spawn', (_, e) => {
    const agentId = `a${seen.agents.length + 1}`
    const info = { id: agentId, description: e.description, type: e.subagentType, kind: 'local_agent', status: 'running' }
    seen.agents.push(info as AgentInfo)

    return { model: 'opus', agentId }
  })

  return seen
}

type Kit = Parameters<Parameters<typeof test>[1] & ((...args: never[]) => unknown)>[0]

const command = ($: Kit, args: string) => $.command.run({ command: 'helpers', args } as never)

let count = 0
async function start($: Kit, description: string, more: Partial<AgentSpawnInput> = {}) {
  const tool_use_id = `call-${++count}`
  await $.tool.call({ tool: 'Agent', tool_use_id, description, prompt: 'x', subagent_type: 'general-purpose' } as never)

  return (await $.agent.spawn({
    tool_use_id,
    description,
    prompt: 'x',
    subagentType: 'general-purpose',
    parentModel: 'opus',
    background: true,
    fork: false,
    provider: { plugin: 'engine', tier: 'core' },
    ...more,
  } as never)) as { agentId?: string; deny?: string }
}

test('off from the start: no rules, and agents are left alone', async ($, on) => {
  play(on)
  expect((await $.classic.SessionStart({ source: 'startup' })).additionalContext ?? []).toEqual([])
  for (const name of ['one', 'two', 'three', 'four']) expect((await start($, name)).deny).toBeUndefined()
  const said = await command($, '')
  expect(said.text).toContain('off in this project')
  expect(said.context).toEqual([])
})

test('/helpers on: the rules at once, and again with every new conversation', async ($, on) => {
  play(on)
  const said = await command($, 'on')
  expect(said.text).toContain('up to 3 helpers')
  expect(said.text).toContain('up to 4 times as fast')
  expect(said.context).toHaveLength(1)
  expect(said.context?.[0]).toContain('up to 3 helpers at the same time')
  for (const source of ['startup', 'resume', 'clear', 'compact'] as const) {
    const { additionalContext } = await $.classic.SessionStart({ source })
    expect(additionalContext).toHaveLength(1)
  }
  // typed again: nothing new for Claude
  expect((await command($, 'on')).context).toEqual([])
})

test('typed while Claude works: the rules come with the result of its next tool call, once', async ($, on) => {
  play(on)
  const bash = (more = {}) => $.tool.call({ tool: 'Bash', command: 'ls', ...more } as never)
  await $.turn.start({ turnId: 't', text: 'x' } as never)
  await command($, '2')
  expect((await bash({ agentId: 'a1' })).context ?? []).toEqual([])
  const { context } = await bash()
  expect(context).toHaveLength(1)
  expect(context?.[0]).toContain('The user typed `/helpers 2` while you work')
  expect(context?.[0]).toContain('up to 2 helpers at the same time')
  expect((await bash()).context ?? []).toEqual([])

  // The turn ended without another call: then the command's own answer is what Claude reads.
  await command($, 'off')
  await $.turn.complete({ turnId: 't', reason: 'answer', answer: '' } as never)
  expect((await bash()).context ?? []).toEqual([])
})

test('it holds for one project', async ($, on) => {
  const seen = play(on)
  await command($, 'on')
  seen.root = '/work/other'
  expect((await command($, '')).text).toContain('off in this project')
  expect((await $.classic.SessionStart({ source: 'startup' })).additionalContext ?? []).toEqual([])
})

test('the fourth helper is refused, also when all start at once', async ($, on) => {
  play(on)
  await command($, 'on')
  const started = await Promise.all(['one', 'two', 'three', 'four'].map(name => start($, name)))
  expect(started.filter(s => s.deny === undefined)).toHaveLength(3)
  expect(started.find(s => s.deny)?.deny).toContain('3 of 3 helpers work already: "one", "two", "three"')
})

test('a finished helper makes room, and /helpers says who works', async ($, on) => {
  const seen = play(on)
  await command($, '1')
  await start($, 'run the game')
  expect((await command($, '')).text).toContain('Working now: "run the game"')
  expect((await start($, 'read the log')).deny).toContain('1 of 1')
  seen.agents = seen.agents.map(agent => ({ ...agent, status: 'completed' }))
  expect((await start($, 'read the log')).deny).toBeUndefined()
})

test('a helper starts no helpers, but may read a web page', async ($, on) => {
  play(on)
  await command($, 'on')
  expect((await start($, 'more', { parentAgentId: 'a1' })).deny).toContain('starts no helpers')
  expect((await start($, 'page', { parentAgentId: 'a1', subagentType: 'web-fetch' })).deny).toBeUndefined()
})

test('/helpers off: Claude is told, and nothing is refused any more', async ($, on) => {
  play(on)
  await command($, '2')
  expect((await command($, 'off')).context?.[0]).toContain('switched off')
  for (const name of ['one', 'two', 'three', 'four']) expect((await start($, name)).deny).toBeUndefined()
  expect((await $.classic.SessionStart({ source: 'compact' })).additionalContext ?? []).toEqual([])
})

test('other words and numbers change nothing', async ($, on) => {
  play(on)
  for (const word of ['4', '-1', 'yes', '1.5']) {
    const said = await command($, word)
    expect(said.text).toContain('/helpers on')
    expect(said.context).toBeUndefined()
  }
})
