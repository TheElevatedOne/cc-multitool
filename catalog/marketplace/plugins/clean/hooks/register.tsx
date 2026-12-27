import { atom, read, update } from 'claude-code'
import type { Register } from 'claude-code'

// Ids of the rows /clean took off the screen. Only the drawing changes: the conversation, what the
// model reads and the transcript file stay as they are, and a resumed session shows everything again.
const hidden = atom({ plugin: 'clean', key: 'hidden' } as const, [] as readonly string[])

// Rows drawn so far, for those the message list does not name (command output, turn times)
const drawn = new Set<string>()

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: 'clean',
      description: 'Empty the screen and keep the conversation (/clean show brings the text back)',
    })

    return next(e)
  })

  on('command.run', { command: 'clean' }, async ($, e) => {
    if (e.args.trim() === 'show') {
      await update($, hidden, () => [])

      return {}
    }
    const list = await $.session.messages({ last: 4096 })
    const ids = new Set(drawn)
    if (!('deny' in list)) {
      for (const m of list) {
        if ('uuid' in m && m.uuid) ids.add(m.uuid)
        for (const t of m.toolUses) ids.add(t.tool_use_id)
      }
    }
    await update($, hidden, old => [...new Set([...old, ...ids])])

    return {}
  })

  on(
    'ui.render',
    { component: ['UserMessage', 'AssistantMessage', 'ToolUse', 'ToolResult', 'ToolGroup', 'CommandOutput', 'TurnDuration', 'InfoNotice'] },
    async ($, e, next) => {
      // not the stand-in of a prompt being sent, which has one fixed id
      if (e.requestId !== 'placeholder') drawn.add(e.requestId)
      const off = await read($, hidden)
      // a folded run of tool calls is named after its first message
      if (!off.includes(e.requestId) && !off.includes(e.requestId.replace(/^collapsed-/, ''))) return next(e)
      const { Box } = $.ui.resolve(e)

      return <Box />
    },
  )
}
