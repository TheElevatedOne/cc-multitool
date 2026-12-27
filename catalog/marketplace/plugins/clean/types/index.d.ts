declare module 'claude-code' {
  interface PluginState {
    // the ids of the rows that are taken off the screen
    clean: { hidden: readonly string[] }
  }
}
