# term-ui-settings

The settings window (F159, E14): a sidebar of panes whose controls write single fields into the settings file through `term_config::Document`, so comments and unknown keys stay, and what the file gets wrong shows as warnings. Beside them the installing of agents, Claude's allow rules and the switch of the sync. What only the app knows, such as the settings in force and the open workspaces' folders, comes through `Host`, handed in with `install`.
