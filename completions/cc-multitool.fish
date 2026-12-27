# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_cc_multitool_global_optspecs
    string join \n h/help V/version
end

function __fish_cc_multitool_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_cc_multitool_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_cc_multitool_using_subcommand
    set -l cmd (__fish_cc_multitool_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -s V -l version -d 'Print version'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "install" -d 'Install a profile without the menu'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "list" -d 'List what there is and what is on'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "ls" -d 'List what there is and what is on'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "show" -d 'Print what an entry says'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "enable" -d 'Switch entries on'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "disable" -d 'Switch entries off'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "set" -d 'Fill in one of your details: `set projects_dir ~/projects`'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "new" -d 'Write a new preference and switch it on'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "split" -d 'Take the sections of your CLAUDE.md apart into files that can be switched on and off'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "save" -d 'Save what is on, your details and numbers to a file for another computer'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "prompts" -d 'List what you have asked Claude for in all projects'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "usage" -d 'Show how much of the usage limits is used'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "doctor" -d 'Look for what keeps the installation from working'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "update" -d 'Bring everything that is installed to the version of this program'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "restore" -d 'Put files back from a backup; every change makes one'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "uninstall" -d 'Remove everything this program has installed'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "completions" -d 'Print a shell completion script'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "statusline" -d 'Draw the status line of Claude Code'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "hook" -d 'Answer a hook of Claude Code'
complete -c cc-multitool -n "__fish_cc_multitool_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -s p -l profile -d 'One of the profiles that `list profiles` shows' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -s c -l config -d 'A file made with "Save configuration" or with `save`' -r -F
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -l set -d 'Fill in one of your details, such as projects_dir=~/projects; can be given several times' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand install" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand list" -l on -d 'Only what is on'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand list" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand ls" -l on -d 'Only what is on'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand ls" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand show" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand enable" -l always -d 'Load a preference in every session'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand enable" -l on-demand -d 'Load a preference only when it is needed'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand enable" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand enable" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand enable" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand disable" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand disable" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand disable" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand set" -l add -d 'Add to what is there, after a comma'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand set" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand set" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand set" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -s m -l text -d 'What it says, in markdown; without it the text is read from the standard input' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -s t -l title -d 'Its name in the menu' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -s w -l when -d 'The work it is for; it is then loaded only before such work' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -s p -l paths -d 'Files that show that such work has begun: "*.rs, Cargo.toml"' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -l replace -d 'Replace a file that is there already'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand new" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand split" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand split" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand split" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand save" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand prompts" -s s -l since -d 'Only since a day: 2026-01-31, or the last days: 30' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand prompts" -s p -l project -d 'Only of projects whose path contains this' -r
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand prompts" -s r -l repeats -d 'What comes up again and again, instead of all of them'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand prompts" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand usage" -l ask -d 'Ask Claude\'s usage endpoint first'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand usage" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand doctor" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand update" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand update" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand update" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand restore" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand uninstall" -l tools -d 'CC Manager and cc-hw too'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand uninstall" -l purge -d 'Your details, the configuration and the backups too'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand uninstall" -s y -l yes -d 'Do it without asking'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand uninstall" -s n -l dry-run -d 'Only show what would be done'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand uninstall" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand completions" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand statusline" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand hook" -s h -l help -d 'Print help'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "install" -d 'Install a profile without the menu'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "list" -d 'List what there is and what is on'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "show" -d 'Print what an entry says'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "enable" -d 'Switch entries on'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "disable" -d 'Switch entries off'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "set" -d 'Fill in one of your details: `set projects_dir ~/projects`'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "new" -d 'Write a new preference and switch it on'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "split" -d 'Take the sections of your CLAUDE.md apart into files that can be switched on and off'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "save" -d 'Save what is on, your details and numbers to a file for another computer'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "prompts" -d 'List what you have asked Claude for in all projects'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "usage" -d 'Show how much of the usage limits is used'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "doctor" -d 'Look for what keeps the installation from working'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "update" -d 'Bring everything that is installed to the version of this program'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "restore" -d 'Put files back from a backup; every change makes one'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "uninstall" -d 'Remove everything this program has installed'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "completions" -d 'Print a shell completion script'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "statusline" -d 'Draw the status line of Claude Code'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "hook" -d 'Answer a hook of Claude Code'
complete -c cc-multitool -n "__fish_cc_multitool_using_subcommand help; and not __fish_seen_subcommand_from install list show enable disable set new split save prompts usage doctor update restore uninstall completions statusline hook help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
