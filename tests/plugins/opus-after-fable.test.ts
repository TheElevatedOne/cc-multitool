import type { On, SessionMessage, TurnStepResult } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

const FABLE = 'claude-fable-5-2'
const MINUTE = 60 * 1000
const NOW = Date.UTC(2026, 11, 27, 15)
const SATURDAY = Date.UTC(2027, 0, 2, 7)

type Played = { percent?: number; readAt?: number; reset?: number; session?: string }

// Claude Code beneath the plugin: who is asked, what is shown. A model in `refusing` gives no word. (A test cannot play
// the one opaque chunk that a real refusal brings.)
function play(on: On, { percent, readAt = NOW, reset = SATURDAY, session = FABLE }: Played = {}) {
  const seen = {
    asked: [] as string[],
    status: undefined as string | undefined,
    refusing: new Set<string>(),
    summaries: [] as Record<string, unknown>[],
    isResumed: false,
    clock: mock.clock(on, { now: NOW }),
    rows: mock.session(on),
  }
  mock.store(on)
  mock.env(on, { HOME: '/home/somebody' })
  on('fs.read', (_, e) => {
    if (percent === undefined) throw new Error(`no such file: ${e.path}`)
    const fable = { name: 'Fable', percent, resets_at: reset / 1000, read_at: readAt / 1000 }

    return { value: JSON.stringify({ scoped: [fable] }) }
  })
  on('ui.status', (_, e) => {
    seen.status = e.text

    return { value: undefined }
  })
  on('session.model', () => ({ value: session }))
  on('session.info', () => ({ value: { transcriptPath: '/home/somebody/session.jsonl' } as never }))
  on('session.messages', () => ({ value: [{ role: 'user', content: [{ type: 'text', text: 'all of it' }] }] as never }))
  on('model.complete', (_, e) => {
    if ('from' in e && seen.isResumed) throw new Error('nothing to read')
    seen.summaries.push(e as never)
    const usage = { input_tokens: 1, output_tokens: 1, cache_read_input_tokens: 0, cache_creation_input_tokens: 0 }

    return { value: { isAnswered: true, text: 'what was done', usage, model: e.model ?? '' } as never }
  })
  on('turn.step', async function* (_, e) {
    seen.asked.push(`${e.model} ${e.effort}${e.agentId ? ' (agent)' : ''}`)
    const isRefused = [...seen.refusing].some(name => e.model.includes(name))
    if (!isRefused) yield { kind: 'text', index: 0, text: `from ${e.model}` } as never
    const answer = isRefused ? '' : `from ${e.model}`

    return { turnId: e.turnId, index: e.index, answer, toolUses: [], stopReason: isRefused ? null : 'end_turn', usage: null }
  })

  return seen
}

const step = { turnId: 't', index: 0, model: FABLE, effort: 'medium' as const, messageCount: 1 }

async function read(stream: AsyncGenerator<{ kind: string }, TurnStepResult>) {
  const kinds: string[] = []
  for (;;) {
    const next = await stream.next()
    if (next.done) return { ...next.value, kinds }
    kinds.push(next.value.kind)
  }
}

function lines(seen: ReturnType<typeof play>) {
  return seen.rows.appended().map(row => (row.message.content[0] as { text: string }).text)
}

test('Fable has room: Fable answers, and nothing is said', async ($, on) => {
  const seen = play(on, { percent: 99 })
  const result = await read($.turn.step(step))
  expect(result.answer).toBe(`from ${FABLE}`)
  expect(result.kinds).toEqual(['text'])
  expect(seen.asked).toEqual([`${FABLE} medium`])
  expect(lines(seen)).toEqual([])
})

test('Fable is used up: Opus answers at max, agents too, and one line says so', async ($, on) => {
  const seen = play(on, { percent: 100 })
  await read($.turn.step(step))
  await read($.turn.step({ ...step, agentId: 'a1' }))
  expect(seen.asked).toEqual(['opus max', 'opus max (agent)'])
  expect(lines(seen)).toHaveLength(1)
  expect(lines(seen)[0]).toMatch(/^Fable is used up until Sat \d\d:00\. Opus goes on at max effort\.$/)
  expect(seen.status).toBe(lines(seen)[0])
})

test('after the reset Fable answers again, and the line below goes away', async ($, on) => {
  const seen = play(on, { percent: 100 })
  await read($.turn.step(step))
  await seen.clock.set(SATURDAY + 1000)
  await read($.turn.step(step))
  expect(seen.asked).toEqual(['opus max', `${FABLE} medium`])
  expect(seen.status).toBeUndefined()
  expect(lines(seen)).toHaveLength(1)
})

test('nobody knows it yet: the refusal is not shown, Opus gets the same request', async ($, on) => {
  const seen = play(on)
  seen.refusing.add('fable')
  const result = await read($.turn.step(step))
  expect(result.answer).toBe('from opus')
  expect(result.kinds).toEqual(['text'])
  expect(seen.asked).toEqual([`${FABLE} medium`, 'opus max'])
  expect(lines(seen)).toEqual(['Fable gives no answer: it is used up or overloaded. Opus goes on at max effort.'])

  // not asked again with every request, but after a quarter of an hour
  await read($.turn.step(step))
  expect(seen.asked).toHaveLength(3)
  seen.refusing.clear()
  await seen.clock.advance(16 * MINUTE)
  await read($.turn.step(step))
  expect(seen.asked.slice(2)).toEqual(['opus max', `${FABLE} medium`])
  expect(seen.status).toBeUndefined()
})

test('the limit of all models is reached: that refusal is shown, and Opus is not announced', async ($, on) => {
  const seen = play(on)
  seen.refusing.add('fable').add('opus')
  const result = await read($.turn.step(step))
  expect(result.stopReason).toBeNull()
  expect(result.kinds).toEqual([])
  expect(lines(seen)).toEqual([])
  expect(seen.status).toBeUndefined()
})

test('old numbers do not count, and neither do those from before the reset', async ($, on) => {
  const seen = play(on, { percent: 100, readAt: NOW - 45 * MINUTE })
  await read($.turn.step(step))
  expect(seen.asked).toEqual([`${FABLE} medium`])
})

test('a session on another model is left alone', async ($, on) => {
  const seen = play(on, { percent: 100, session: 'claude-opus-5-6' })
  await read($.turn.step({ ...step, model: 'claude-opus-5-6' }))
  expect(seen.asked).toEqual(['claude-opus-5-6 medium'])
  expect(lines(seen)).toEqual([])
})

test('another model and effort can be chosen', { options: { model: 'sonnet', effort: 'high' } }, async ($, on) => {
  const seen = play(on, { percent: 100 })
  await read($.turn.step(step))
  expect(seen.asked).toEqual(['sonnet high'])
  expect(lines(seen)[0]).toContain('Sonnet goes on at high effort')
})

const said = (role: 'user' | 'assistant', text: string, more: Partial<SessionMessage> = {}) =>
  ({ role, text, toolUses: [], ...more }) as SessionMessage

const TALK = [
  said('user', 'Fix the lamp'),
  said('assistant', '', { toolUses: [{ tool_use_id: '1', tool: 'Skill', input: { skill: 'lamps' } }] }),
  said('user', '', { toolResults: [{ tool_use_id: '1', text: 'how lamps work', isError: false }] as never }),
  said('assistant', 'The lamp is fixed.'),
]

test('Opus writes the summary, and what nobody has read yet is not lost', async ($, on) => {
  const seen = play(on, { percent: 100 })
  const news = [
    said('user', '', { toolResults: [{ tool_use_id: '2', text: 'the hidden number is 4711', isError: false }] as never }),
    said('user', 'Now the door'),
  ]
  const result = await $.session.compact({ trigger: 'auto', messages: [...TALK, ...news] } as never)
  const { messages } = result as { messages: SessionMessage[] }
  expect(messages).toHaveLength(2)
  expect(messages[0]?.text).toContain('what was done')
  expect(messages[0]?.text).toContain('lamps')
  expect(messages[0]?.text).toContain('/home/somebody/session.jsonl')
  expect(messages[1]?.text).toBe('Now the door')
  expect(seen.summaries).toHaveLength(1)
  expect(seen.summaries[0]).toMatchObject({ model: 'opus', from: {} })
  expect(String(seen.summaries[0]?.prompt)).toContain('4711')
})

test('after a resume the whole conversation is read instead', async ($, on) => {
  const seen = play(on, { percent: 100 })
  seen.isResumed = true
  const result = await $.session.compact({ trigger: 'manual', messages: TALK } as never)
  expect((result as { messages: SessionMessage[] }).messages).toHaveLength(1)
  expect(seen.summaries[0]).not.toHaveProperty('from')
  expect(JSON.stringify(seen.summaries[0]?.prompt)).toContain('all of it')
})

test('Fable has room: it writes its summary itself', async ($, on) => {
  const seen = play(on, { percent: 10 })
  on('session.compact', (_, e) => ({ messages: e.messages.slice(-1) }))
  const result = await $.session.compact({ trigger: 'manual', messages: TALK } as never)
  expect((result as { messages: SessionMessage[] }).messages[0]?.text).toBe('The lamp is fixed.')
  expect(seen.summaries).toEqual([])
})
