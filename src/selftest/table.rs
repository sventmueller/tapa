steps! {
    "" {
        "wait:<ms>" => Run::Then(basic::wait), "waits that long; checks wait by themselves, so a scenario seldom needs it";
        "timeout:<ms>" => Run::Then(checks::timeout), "how long the checks and `until:` wait from then on, 10000 or `TAPA_SELFTEST_TIMEOUT_MS` before";
        "expect:<text>" => Run::Check(checks::expect), "waits until a line of the screen of the terminal in front holds the text; a failed check or a step that cannot do what it was asked makes the run and `make selftest` fail";
        "expectnot:<text>" => Run::Check(checks::expect_not), "waits until no line of that screen holds the text";
        "expectout:<text>" => Run::Check(checks::expect_out), "waits until what the step before printed holds the text, running a step that only prints again meanwhile";
        "expectnotout:<text>" => Run::Check(checks::expect_not_out), "the same until it no longer holds the text";
        "until:<path>" => Run::Check(checks::until), "waits until the file exists, for a program in the session that marks its end with one";
        "type:<text>" => Run::Act(basic::type_text), "writes the text to the shell of the terminal in front, `\\n` a line break";
        "field:<command>" => Run::Act(basic::field), "runs the command through the input field";
        "fieldtype:<text>" => Run::Act(basic::field_type), "types into the input field and prints it, its hint and chips";
        "search:<text>" => Run::Act(basic::search), "searches the terminal in front";
        "text:<name>" => Run::Probe(basic::text), "prints the screen, works with a locked screen";
        "lines:<name>" => Run::Probe(basic::lines), "the same with the empty lines, also kept as `<name>.txt`";
        "latency:<n>" => Run::Then(basic::latency), "types n characters 30 ms apart and prints the median and p99 until each showed";
        "stall:<ms>" => Run::Then(basic::stall), "prints the longest block of the main thread in that time";
        "agentperf:<n>" => Run::Then(basic::agent_perf), "streams n entries into visible and hidden agent timelines and prints the time per frame";
        "shot:<name>" => Run::Act(basic::shot), "a picture of the front window, or the settings window in front of it, by `screencapture`, which may fail here";
        "picture:<name>" => Run::Act(steps::picture), "draws the front window, or the settings window in front of it, into `<name>.png` without the screen";
        "viewpicture:<name>" => Run::Act(steps::view_picture_step), "draws the terminal in front into `<name>.png`";
        "palette:<query>" => Run::Act(steps::palette), "types into the open palette, a trailing `\\n` runs the first hit";
        "copy:<keys>" => Run::Act(steps::copy), "keys for copy mode in vim notation such as `<Esc>` or `<C-v>`, no commas";
        "fieldvim:<keys>" => Run::Act(steps::field_vim), "keys for the input field's vim mode";
        "fieldicon:<name>" => Run::Probe(steps::field_icon), "prints the toolbar's switch of the input field";
        "fieldmenu:<n>" => Run::Act(steps::field_menu), "opens the field's completion menu as Tab does, moves down n and prints it";
        "fieldparts:<name>" => Run::Probe(steps::field_parts), "the parts of the field's command as its colours show them";
        "rawtint:<name>" => Run::Probe(steps::raw_tint), "the colours of the typed line without the field";
        "rawghost:<name>" => Run::Probe(steps::raw_ghost), "the suggestion drawn without the field";
        "blocks:<name>" => Run::Probe(steps::blocks), "the command blocks of the terminal in front";
        "click:<line>.<column>" => Run::Act(steps::click), "clicks that cell as a plain click moves the cursor at a prompt (F83)";
        "doubleclick:<line>:<column>" => Run::Act(steps::double_click), "double-clicks that cell and prints the selection";
        "blockselect:<line>:<column>:<line>:<column>" => Run::Act(steps::block_select), "selects that rectangle";
        "scrollbar:<name>" => Run::Probe(steps::scrollbar), "the scroll bar of the terminal in front";
        "paste:<text>" => Run::Act(steps::paste), "pastes as ⌘V does (`\\n` a line break, `\\e` Escape) and prints whether a sheet asks first";
        "sheet:<accept|cancel>" => Run::Act(steps::sheet), "answers the sheet before a paste";
        "secure:<name>" => Run::Probe(steps::secure), "the state of secure keyboard entry";
        "clipboard:<name>" => Run::Probe(steps::clipboard), "the pasteboard's text";
        "richclip:<name>" => Run::Probe(steps::rich_clipboard), "the pasteboard's RTF and HTML";
        "appearance:<light|dark|light-contrast|dark-contrast|system>" => Run::Act(steps::appearance), "draws the app in that appearance";
        "frames:<name>" => Run::Probe(steps::frames), "how many frames of output each terminal's view took on the main thread";
        "key:<name>" => Run::Act(steps::key), "presses `right`, `left`, `up`, `down`, `ctrl-right`, `tab`, `shift-tab`, `return`, `escape`, `ctrl-c`, `ctrl-f`, `ctrl-e` or `ctrl-space` in the front window";
        "keys:<text>" => Run::Act(steps::keys), "typed through the window as the keyboard does, unlike `type:`, which writes to the shell; `\\n` is Return";
        "responder:<name>" => Run::Probe(steps::responder), "prints what has the keyboard";
        "axtree:<name>" => Run::Probe(accessibility::run), "the accessibility tree VoiceOver reads of the settings window while open, else of the front window, into `target/selftest/<name>.ax.txt`; prints each button, field or other control without a name";
        "drag:<x>/<y>-<x>/<y>" => Run::Act(mouse::drag), "a mouse drag through the window, fractions of the terminal from its top left; reaches the view only while the debug app is active, e.g. `osascript -e 'tell application id \"com.muellermails.terminal.debug\" to activate'` during a `wait:`";
        "mouse:<down|drag|up>:<x>/<y>" => Run::Act(mouse::single), "one event of a drag";
        "contextmenu:<title>" => Run::Act(mouse::context_menu), "prints the items of the context menu of the terminal in front and chooses the one titled so";
        "screen:<x>/<y>-<x>/<y>" => Run::Probe(mouse::screen), "writes those terminal points in display coordinates to `target/selftest/screen.txt` for a script outside the app that posts real mouse events with CoreGraphics; toolbar items and menus can only be tested that way, since AppKit handles those clicks before the app sees them";
        "windowframe" => Run::Probe(mouse::window_frame), "the front window's frame into `window.txt` the same way";
        "rowscreen:<from>.<to>" => Run::Probe(mouse::row_screen), "where a sidebar row is pressed and let go above another into `screen.txt`";
        "settings:<pane>" => Run::Act(basic::settings), "opens the settings window on that pane, by its toolbar id such as `window`, `agents` or `keys`; `shot:` then pictures it";
        "settingssize:<name>" => Run::Probe(basic::settings_size), "the settings window's content width, its sidebar's row height and the largest text of the page shown, which follow the interface size";
        "settingsend:" => Run::Act(basic::settings_end), "scrolls a pane that scrolls to its end";
        "setting:<path>=<TOML value>" => Run::Act(basic::setting), "writes the settings file as a control of the settings window does and prints its warnings";
        "escape:" => Run::Then(|_, done| { menus::escape(); basic::after(std::time::Duration::from_millis(600), done) }), "posts Escape to the settings window";
        "workspace:<path>" => Run::Act(workspace::workspace), "opens a workspace in that folder without the panel";
        "gear:" => Run::Act(workspace::gear), "clicks the settings button at the foot of the sidebar in front";
        "togglefullscreen" => Run::Act(workspace::toggle_full_screen), "enters or leaves full screen";
        "fullscreen:<name>" => Run::Probe(workspace::full_screen), "how far the sidebar's first row sits below the toolbar's window, its safe area and the toolbar's slide";
        "onscreen:<name>" => Run::Probe(workspace::on_screen), "how many of the app's windows show in the normal layer and whether at most two do, as in full screen the Space's window and the toolbar's";
        "toolbarslide:<points>" => Run::Act(workspace::toolbar_slide), "slides the toolbar's window down in full screen as the menu bar does";
        "space:<name>" => Run::Probe(workspace::space), "the front window: whether it is in full screen, which of the front windows seen in the run it is (1 the first), whether it shows the selected tab's own views, and the selected workspace";
        "sidebar:<name>" => Run::Probe(workspace::sidebar), "prints the workspaces, the selected one marked `*`, each with its tabs";
        "iphone:<name>" => Run::Probe(workspace::iphone), "what this Mac would publish to the iPhone companion: each workspace with its path, trust and branch, and its sessions with kind, title, detail and status";
        "iphonedo:<terminal|agent|type>.<row>[=<text>]" => Run::Act(workspace::iphone_do), "carries out a command of the iPhone for the workspace in that sidebar row as if it came through iCloud and prints the answers: a new terminal running the text, a new thread of the agent so named, or the text typed as a line into its first terminal";
        "tabbar:<name>" => Run::Probe(workspace::tab_bar), "whether the front window's native tab bar shows, and its tabs";
        "tabs:<name>" => Run::Probe(workspace::tabs), "every tab group of the window, on screen or off it: workspace, frame, sidebar, tabs";
        "tabout:" => Run::Act(workspace::tab_out), "Move Tab to New Window";
        "mergeall" => Run::Act(workspace::merge_all), "Merge All Windows";
        "closebutton:<name>" => Run::Act(menus::close_button), "clicks the front window's close button and prints the closing questions it asked, with their programs, and whether it would quit the app, as closing the last window does; the self-test then keeps running";
        "tabmenu:<name>" => Run::Probe(menus::tab_menu), "prints the context menu of the first tab of the front window's tab bar";
        "menu:<name>" => Run::Probe(menus::print), "the menu bar, marking hidden items and alternates";
        "alert:quit" => Run::Then(|name, done| { menus::alert(name); basic::after(menus::ALERT_TIME, done) }), "shows the alert before quitting, takes its picture `alert-quit` and cancels it";
        "selecttab:<index>" => Run::Act(switching::select_tab_step), "brings that tab of the workspace in front to the front";
        "about:" => Run::Act(|_| menus::about()), "opens the About panel; `shot:` then pictures it";
        "help:" => Run::Act(|_| menus::help()), "prints the addresses the Help menu's items open, the problem form filled in";
        "sidebarwidth:<points>" => Run::Act(workspace::sidebar_width), "drags the sidebar to that width";
        "windowsize:<width>x<height>" => Run::Act(workspace::window_size), "resizes the front window, keeping its top left, as a drag at its edge does; new windows then take that size";
        "row:<new|rename|close|trust>.<index>" => Run::Act(workspace::row), "what the sidebar row's menu does; `rename` turns the name into a field, which `keys:` then fills";
        "rename:<index>=<name>" => Run::Act(workspace::rename), "names the workspace of that row";
        "namerename:<index>" => Run::Act(workspace::name_rename), "which rows show the pencil, then a click on the name of row `<index>` and whether it turned into a field";
        "rowmove:<from>.<to>" => Run::Act(workspace::row_move), "moves a sidebar row as a drop does; the Terminal stays first";
        "rowclick:<index>" => Run::Act(mouse::row_click), "presses and lets go the mouse on a sidebar row through the table's own tracking, as a click does";
        "rowdrag:<from>.<to>" => Run::Act(mouse::row_drag), "presses the mouse on a sidebar row and drags it through the table's own tracking; only starts the drag, as macOS drives the drop only for a real mouse";
        "tabmove:<from>.<to>" => Run::Act(workspace::tab_move), "moves a tab in the front window's tab bar";
        "plusmenu:<name>" => Run::Probe(workspace::plus_menu), "the entries of the tab bar's `+` menu";
        "plus:<title>" => Run::Act(workspace::plus), "chooses that entry of the `+` menu";
        "toolbar:<name>" => Run::Probe(workspace::toolbar), "items, enabled state, branch";
        "agentbutton:<title>" => Run::Act(workspace::agent_button), "chooses that entry of the toolbar's New Agent Session menu as a click on it does";
        "recent:<name>" => Run::Probe(workspace::recent), "the folders New Workspace offers";
        "sheetshot:<name>" => Run::Act(workspace::sheet_shot), "a picture of the sheet on the front window, which still comes out blank; print what it holds instead";
        "sheetclose:" => Run::Act(workspace::sheet_close), "cancels that sheet";
        "modal:<answer>=<step>" => Run::Then(modal::run), "runs the step and answers the alert it shows with the button titled `answer`, a save panel with `ok` or `cancel`";
        "saveasname:<path>" => Run::Act(modal::save_as_name), "has the next save panel offer that file";
        "attended:<on|off>" => Run::Act(modal::attended), "asks the questions the self-test otherwise answers itself, such as saving before a close; turn it off before the end";
        "send:<selector>" => Run::Act(modal::send), "an action such as `ideSaveAs:` to the front window's first responder, which menu actions miss while the app is behind another";
        "activate" => Run::Act(modal::activate), "brings the app and its front window to the front";
        "emphasize:<on|off>" => Run::Act(looks::run), "draws the selected sidebar row as in a key window";
        "switchtime:<tab|workspace>.<n>" => Run::Then(switching::switch_time), "switches n times and prints how long the main thread was held and what the render thread made meanwhile";
        "keytime:<n>" => Run::Then(switching::key_time), "only the app's part of a tab taking the keyboard, n times";
        "memoryrounds:<n>" => Run::Then(memory_rounds::memory_rounds), "opens a workspace with a printing terminal and an editor, hides it behind the Terminal workspace (every other round relieved as memory pressure does), shows it again and closes it, n times, and prints whether the app's footprint stopped growing after two warm-up rounds";
        "footprint:<name>" => Run::Probe(switching::footprint), "the app's physical footprint, as Activity Monitor shows its memory";
        "processes:<name>" => Run::Probe(agent::processes), "what the supervisor runs";
        "agentsearches:<name>" => Run::Probe(agent::searches), "how often the agents' programs were looked for";
    }
    "agents (E21) with stand-ins only, never the real CLIs" {
        "agent:<claude|codex|opencode|acp:<id>>" => Run::Act(agent::open), "opens a workspace in the self-test folder with that agent's tab (`TAPA_SELFTEST_AGENT=replay:<fixture>` plays an `ide-claude` recording (in ../dango) instead)";
        "agentsay:<text>" => Run::Act(agent::say_to), "sends the prompt";
        "agentfocus:" => Run::Act(agent::focus), "moves the keyboard into the composer or out of it, as ⌘Esc does";
        "agentanswer:<allow|deny|always>" => Run::Act(agent::answer), "answers the approval that waits";
        "agenttext:<name>" => Run::Probe(agent::text), "timeline cards";
        "agentrowcount:<name>" => Run::Probe(agent::rows), "the timeline rows and the rows the table keeps of each agent tab of the workspace";
        "agentdialog:<name>" => Run::Probe(agent::dialog), "the texts of the overlay open, such as `/resume`'s";
        "agentdialogsearch:<text>" => Run::Act(agent::dialog_search), "types into the overlay's search field";
        "agentdialogpress:<title>" => Run::Act(agent::dialog_press), "presses that overlay button, the first one shown";
        "agentstatus:<name>" => Run::Probe(agent::status), "tab and sidebar status, trust and whether the note about it shows";
        "agentargs:<name>" => Run::Probe(agent::args), "the `claude` stand-in's arguments";
        "agentsleep:<name>" => Run::Act(agent::sleep), "parks the tab's process";
        "agentlink:<text>" => Run::Act(agent::link), "clicks the link so shown in the timeline as the mouse does and prints its address; the stand-in's last answer links `hello.txt`";
        "agentwork:<subagents|background|all>" => Run::Act(agent::work), "opens the tab's activity view as its head's button or `/tasks` does and prints its lines";
        "agentworklines:<name>" => Run::Probe(agent::work_lines), "prints them again with the count of in-place updates and draws the popover into `<name>.png`";
        "agentworkpress:<title>" => Run::Act(agent::work_press), "clicks its first button so titled";
    }
    "installing agents with a stand-in registry and network, after `settings:agents`" {
        "agentregister:<version>" => Run::Act(agent_install::registry), "the registry as if fetched, with `selftest-agent` at that version, and its window opened";
        "agentinstall:<id>" => Run::Act(agent_install::install), "installs a preset or entry without the question into a folder of the self-test; a preset fails, since nothing is downloaded and npm, node and uv are kept off the PATH";
        "agentrollback:<id>" => Run::Act(agent_install::rollback), "goes back to the version before";
        "agentrows:<name>" => Run::Probe(agent_install::rows), "the pane's agent lines and the registry window; `agent:acp:selftest-agent` opens a tab for that entry, installed or not";
        "agentproblem:<name>" => Run::Probe(agent_install::problem), "what keeps the tab's session from running";
        "agentpress:<title>" => Run::Act(agent_install::press), "clicks that overlay's button, or the one of the note about an untrusted workspace";
    }
    "browser tabs (E22)" {
        "browser:<address>" => Run::Act(browser::open), "a tab in the workspace in front; `local` or `local/<path>` is a page served on 127.0.0.1, `site` opens a workspace with a file page first, `reload` reloads the tab in front, an empty address opens a tab that invites one";
        "page:<name>" => Run::Probe(browser::page), "title, address and text of the browser tab in front; the test pages say \"JavaScript ran\" or \"JavaScript is off\"";
    }
    "previews (E22)" {
        "preview:<demo|path>" => Run::Act(preview::open), "`demo` is a workspace with a Markdown file holding a formula, a mermaid diagram and a picture and a `long.md` beside it, the first opened in an editor with its preview beside it; a path does the same for a Markdown file of the workspace in front, or opens a tab for a picture, PDF or Quick Look file";
        "previewtext:<name>" => Run::Probe(preview::text), "attachments, top line and text of the preview of the editor in front";
        "previewscroll:<line>" => Run::Act(preview::scroll), "scrolls that editor to the line and prints the line the preview then shows at its top";
        "decoder:<name>" => Run::Probe(preview::decoder), "decodes the demo picture through `Decoder.xpc` and prints its size, the service's pid beside the app's and whether its sandbox refused a file and the network";
    }
    "files, panels and git (E22)" {
        "gitrepo:<path>" => Run::Act(files::git_repo), "makes a repository there anew, `README.md` committed on `main`, `a.txt` untracked";
        "open:<path>" => Run::Act(files::open_step), "an editor tab in the workspace in front, the path from its base unless absolute";
        "editortext:<name>" => Run::Probe(files::editor_text_step), "the text of the editor in front and whether it is unsaved";
        "editortype:<text>" => Run::Act(files::editor_type), "types into that editor";
        "editorscroll:<end|top|name>" => Run::Act(files::editor_scroll_step), "scrolls that editor to the end or the top, or not, and prints how far below the scroll view's top its first line sits";
        "editorwheel:<points>" => Run::Act(|points| wheel::run("editorwheel", points)), "a trackpad swipe with the gesture's phases and momentum over that editor, towards the end, or with a negative number towards the beginning and past it; the events go into the app's own queue, so it works behind other apps";
        "terminalwheel:<points>" => Run::Act(|points| wheel::run("terminalwheel", points)), "the same over the terminal in front";
        "save" => Run::Act(files::save), "saves that editor and prints the file, unlike the key binding's `save`";
        "panel:<files|git|back>" => Run::Act(files::panel), "shows that panel of the selected workspace in place of the sidebar's list, `back` the list again; `toggle_files`/`toggle_git` toggle";
        "files:<name>" => Run::Probe(files::files_step), "the file list's rows and whether its watcher runs";
        "filesclick:<path>" => Run::Act(files::files_click_step), "clicks a row, a trailing `!` twice";
        "gitpanel:<name>" => Run::Probe(files::git_panel_step), "the Git panel's phase, branch, sections, commits, trust note";
        "gitviews:<name>" => Run::Probe(files::git_views), "how many Git panels exist and how many have their views built";
        "gitstage:<file>" => Run::Act(files::git_stage), "stages the file";
        "gitcommit:<message>" => Run::Act(files::git_commit), "commits what is staged";
        "gitpush:" => Run::Act(files::git_push), "pushes as the panel's button does";
        "gitrefresh:" => Run::Act(files::git_refresh), "reads git again";
        "branchmenu:<name>" => Run::Probe(files::branch_menu), "the toolbar's branch pull-down";
        "worktree:<branch>" => Run::Then(files::worktree_step), "\"Neuer Worktree …\" from that pull-down, its sheet answered, waits for the new workspace";
    }
    "remote workspaces (E25), paths relative to the folder there, `TAPA_REMOTE_SSH_OPTIONS` giving ssh a test's own configuration" {
        "remotesheet:" => Run::Act(remote::sheet), "opens the sheet of a new one";
        "remotefill:<host|port|user|password|folder>" => Run::Act(remote::fill), "fills that sheet and connects, or cancels when empty";
        "askpass:<text>" => Run::Act(remote::askpass), "answers the question of ssh a sheet asks now, empty cancels it";
        "remote:<name|select|reconnect>" => Run::Act(remote::print), "prints each remote workspace with its connection, stand-ins, agents and files of its copy (E207), `select` selecting it, `reconnect` connecting it again";
        "remoteopen:<path>" => Run::Act(remote::open), "opens a path from there as an agent's link does (E214)";
        "remotenew:<path>" => Run::Act(remote::new_there), "makes a file of the copy on the server, a folder with a trailing `/` (E211)";
        "remotemove:<from>|<to>" => Run::Act(remote::move_there), "renames one there";
        "remotedelete:<path>" => Run::Act(remote::delete_there), "deletes one there as after the user confirmed";
        "remotethere:<path>" => Run::Act(remote::there), "prints the checksum of the file there beside that of the copy's file";
        "remoterun:" => Run::Act(remote::allow_running), "lets the remote workspace run programs on its server as the yes to its question does (E209)";
        "remotesh:<script>" => Run::Act(remote::shell_there), "runs the script in `/bin/sh` in the folder there and prints its exit code and output (E212)";
    }
    "dictation (Lowspeak, only in a build with the feature `dictation`, such as `cargo xtask selftest \"<steps>\" --release`; stand-ins for microphone, engine and keychain, never the real ones)" {
        "dictate:<text>" => Run::Act(|text| dictation::run("dictate", text)), "dictates into the field with the focus through ⌃⌥D's action, the stand-in answering `text`; give it a `wait:1500`";
        "dictatefail:<nospeech|nokey|nomodel>" => Run::Act(|how| dictation::run("dictatefail", how)), "ends the next dictation that way";
        "dictatecancel:" => Run::Act(|argument| dictation::run("dictatecancel", argument)), "starts one and cancels it with Esc";
        "dictation:<name>" => Run::Probe(|name| dictation::run("dictation", name)), "the field's controls, the menu action, the keys kept, the choices the engine reads, fn";
        "composer:<name>" => Run::Probe(|name| dictation::run("composer", name)), "gives the agent tab's composer the keyboard and prints its text";
    }
}
