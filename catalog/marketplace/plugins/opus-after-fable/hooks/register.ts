import type {
  EngineInterface,
  ModelCompleteRequest,
  ModelEffort,
  Register,
  SessionCompactInput,
  TurnStepChunk,
  TurnStepResult,
} from 'claude-code'

// Fable has a weekly limit of its own. While it is used up, another model answers in its place: Opus at max effort.
//
// - Every request of a turn that names Fable goes to the other model, those of agents too. Only the request is changed.
//   `/model` would write to settings.json, and every running session reacts to a change there.
// - Nobody knows yet that Fable is used up: its refusal comes before the first word of an answer. It is held back, and
//   the other model gets the same request at once.
// - The summary of a long conversation is no request of a turn. The other model writes it, from the same cached
//   conversation.
//
// The 5-hour and the weekly limit hold for all models. Because of them the other model is refused too, and that refusal
// is shown as always.

const FABLE = /fable/i

const MINUTE = 60 * 1000

// Fable is tried again after this time at the latest. A refused request costs nothing, and a limit can be lifted before
// its reset.
const AGAIN = 15 * MINUTE

// Numbers older than this say nothing about now.
const FRESH = 30 * MINUTE

// A refusal is one chunk without a word, and the end of the answer follows at once. Any other chunk is passed on after
// this time: the line that Claude Code tries again after an error, for example.
const HOLD = 1000

// As many characters of results as a summary can take in that nobody has read yet.
const UNREAD = 200_000

const SUMMARY = `\
This conversation gets too long. What you write now takes its place: afterwards you know nothing but this text, and
the work goes on from it. Write it for yourself:

1. What the user wants. Every request and every rule of theirs that still holds, word for word where the wording
   matters; what they have allowed, and what they have forbidden.
2. What is done: files with their paths, what was changed in them and why, commands that matter, results of tests.
3. What was found out: decisions and their reasons, errors and what solved them, ways that led nowhere.
4. What runs in the background, and what is open.
5. What you were doing at this moment, exactly, and the next step.

Answer with this text only and call no tool.`

const CONTINUED = `\
The conversation was too long. This summary takes its place. Go on with the work from here, without asking whether
you should and without repeating the summary.`

type UsedUp = {
  // when Fable is tried again
  until: number
  // when its limit starts anew, if somebody has said so
  reset?: number
  // Fable gave no answer, and nobody said why
  isGuess?: boolean
}

// What this session knows. `$.store` holds the same for all others, but no guesses.
let known: UsedUp | undefined
let told = false

// Who goes on; `/config` can change it.
let other: { model: string; effort: ModelEffort } = { model: 'opus', effort: 'max' }

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']

// `18:05`, or `Sat 08:00` when it is not today.
function clock(at: number, now: number) {
  const [then, today] = [new Date(at), new Date(now)]
  const time = [then.getHours(), then.getMinutes()].map(n => String(n).padStart(2, '0')).join(':')

  return then.toDateString() === today.toDateString() ? time : `${DAYS[then.getDay()]} ${time}`
}

// The limit of Fable in the numbers that the status line and the guards of cc-multitool keep, if they are there.
async function numbers($: EngineInterface, now: number) {
  try {
    const cache =
      (await $.env.get('LOCALAPPDATA')) ?? (await $.env.get('XDG_CACHE_HOME')) ?? `${await $.env.get('HOME')}/.cache`
    const { scoped } = JSON.parse(await $.fs.read(`${cache}/claude-statusline/usage.json`))
    const fable = scoped.find((limit: { name: string }) => FABLE.test(limit.name))
    const reset = fable.resets_at * 1000

    return { isFull: fable.percent >= 100 && reset > now, isFresh: now - fable.read_at * 1000 < FRESH, reset }
  } catch {
    return undefined
  }
}

// `isSure`: Claude Code said that the limit is reached.
async function remember($: EngineInterface, isSure: boolean) {
  const now = await $.clock.now()
  const limit = await numbers($, now)
  const reset = limit && limit.reset > now ? limit.reset : undefined
  known = { until: Math.min(now + AGAIN, reset ?? Infinity), reset }
  if (isSure || limit?.isFull) await $.store.set('usedUp', known).catch(() => undefined)
  else known = { until: known.until, isGuess: true }

  return known
}

// Whether Fable is used up, as far as that is known without asking it.
async function usedUp($: EngineInterface) {
  const now = await $.clock.now()
  if (known && known.until > now) return known
  const shared = (await $.store.get('usedUp')) as UsedUp | undefined
  if (shared && shared.until > now) return (known = shared)
  const limit = await numbers($, now)

  return limit?.isFull && limit.isFresh ? remember($, true) : undefined
}

async function tell($: EngineInterface, limit: UsedUp) {
  if (told) return
  told = true
  const until = limit.reset ? ` until ${clock(limit.reset, await $.clock.now())}` : ''
  const why = limit.isGuess ? 'Fable gives no answer: it is used up or overloaded' : `Fable is used up${until}`
  const name = other.model.charAt(0).toUpperCase() + other.model.slice(1)
  const text = `${why}. ${name} goes on at ${other.effort} effort.`
  $.ui.status(text)
  // A line in the chat. The model does not get it, and the answer does not depend on it.
  const line = $.session.append({
    message: { type: 'system', name: 'opus-after-fable.change', content: [{ type: 'text', text }] },
  })
  await line.catch(() => undefined)
}

function quiet($: EngineInterface) {
  if (!told) return
  told = false
  $.ui.status(undefined)
}

// What comes within this time, else nothing.
function within<T>($: EngineInterface, ms: number, coming: Promise<T>) {
  return new Promise<T | undefined>((resolve, reject) => {
    const timer = $.clock.after(ms, () => resolve(undefined))
    coming.then(resolve, reject).finally(() => timer.cancel())
  })
}

function shorten(text: string, most: number) {
  if (text.length <= most) return text

  return `${text.slice(0, most / 2)}\n[...]\n${text.slice(-most / 2)}`
}

// The conversation as the other model sums it up. What came in after the last answer is not in the cached conversation:
// it gets the results as text, and a prompt of the user is kept as it is.
async function summarize($: EngineInterface, e: SessionCompactInput) {
  const latest = e.messages.slice(e.messages.findLastIndex(m => m.role === 'assistant') + 1)
  const results = latest.flatMap(m => m.toolResults ?? []).map(r => r.text)
  const unread = results.map(text => shorten(text, UNREAD / results.length)).join('\n\n')
  const wish = e.instructions ? `\n\nThe user wants to see in it: ${e.instructions}` : ''
  const news = unread ? `\n\nThese results of your last calls are new, you have not read them yet:\n\n${unread}` : ''
  const ask = { model: other.model, effort: 'medium', maxTokens: 32_000 } satisfies Partial<ModelCompleteRequest>
  const loop = e.agentId === undefined ? {} : { agentId: e.agentId }

  let answer = await $.model.complete({ ...ask, from: loop, prompt: SUMMARY + wish + news }).catch(() => undefined)
  if (!answer?.isAnswered) {
    // After a resume there is no cached conversation yet.
    const all = await $.session.messages({ ...loop, as: 'api' })
    if ('deny' in all) return undefined
    const text = SUMMARY + wish
    answer = await $.model.complete({ ...ask, prompt: [...all, { role: 'user', content: [{ type: 'text', text }] }] })
  }
  if (!answer.isAnswered) return undefined

  const skills = e.messages.flatMap(m => m.toolUses).flatMap(use => (use.tool === 'Skill' ? [use.input.skill] : []))
  const { transcriptPath } = await $.session.info()
  const parts = [
    CONTINUED,
    answer.text,
    skills.length > 0 && `Skills you had loaded, load one again when you need it: ${[...new Set(skills)].join(', ')}`,
    !loop.agentId && transcriptPath && `Everything word for word, if a detail is missing: ${transcriptPath}`,
  ]

  return [
    { role: 'user' as const, text: parts.filter(Boolean).join('\n\n'), toolUses: [] },
    ...latest.filter(m => !m.toolResults?.length && !m.text.startsWith('<local-command-')),
  ]
}

export const register: Register = (on, options) => {
  other = { model: String(options.model ?? 'opus'), effort: String(options.effort ?? 'max') as ModelEffort }

  on('turn.step', async function* ($, e, next) {
    if (!FABLE.test(e.model)) {
      if (e.agentId === undefined) quiet($)

      return yield* next(e)
    }
    const limit = await usedUp($)
    if (limit) {
      await tell($, limit)

      return yield* next({ ...e, ...other })
    }

    const answer = next(e)
    let held: TurnStepChunk[] = []
    let hasBegun = false
    let coming: Promise<IteratorResult<TurnStepChunk, TurnStepResult>> | undefined
    for (;;) {
      coming ??= answer.next()
      const step = held.length > 0 ? await within($, HOLD, coming) : await coming
      if (step === undefined) {
        yield* held
        held = []
        continue
      }
      coming = undefined
      if (!step.done) {
        yield* held
        held = []
        if (step.value.kind !== 'engine') hasBegun = true
        if (hasBegun) yield step.value
        else held.push(step.value)
        continue
      }
      if (step.value.stopReason !== null) quiet($)
      if (step.value.stopReason !== null || hasBegun || next.signal.aborted) {
        yield* held

        return step.value
      }
      break
    }

    // Not a word from Fable. If the other model has one, it goes on.
    const second = next({ ...e, ...other })
    for (;;) {
      const step = await second.next()
      if (step.done) return step.value
      if (!hasBegun && step.value.kind !== 'engine') {
        hasBegun = true
        await tell($, await remember($, false))
      }
      yield step.value
    }
  })

  on('session.compact', async ($, e, next) => {
    const agent = e.agentId === undefined ? undefined : (await $.agent.list()).find(a => a.id === e.agentId)
    if (!FABLE.test(e.agentId === undefined ? await $.session.model() : (agent?.model ?? ''))) return next(e)
    let limit = await usedUp($)
    if (!limit) {
      try {
        return await next(e)
      } catch (error) {
        if (!/fable limit/i.test(String(error))) throw error
        limit = await remember($, true)
      }
    }
    if (e.trigger === 'precompute') return { skip: 'Fable is used up' }
    await tell($, limit)
    const messages = await summarize($, e)

    return messages ? { messages } : next(e)
  })
}
