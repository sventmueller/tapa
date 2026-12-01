//! What the overlays show, the same for every agent: each path's management turns its protocol's answers into these,
//! and the overlays build their rows from nothing else.

/// A section of `/status`: its title and rows, each a name and a value; a row without a name is a sentence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusSection {
    /// The title.
    pub title: String,
    /// The rows.
    pub rows: Vec<(Option<String>, String)>,
}

/// A question asked beside the conversation and its answer (`/btw`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aside {
    /// The question.
    pub question: String,
    /// The answer.
    pub answer: String,
    /// What to know about the answer, such as that another model gave it.
    pub note: Option<String>,
}

/// The conversation as text, for `/export`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    /// The conversation.
    pub text: String,
    /// The file name to offer when saving it.
    pub file_name: String,
}

/// How an MCP server stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpState {
    /// Connected; its tools are offered.
    Connected,
    /// Connecting.
    Pending,
    /// It could not connect.
    Failed,
    /// It waits for a sign-in.
    NeedsSignIn,
    /// Switched off.
    Disabled,
    /// The agent does not report it.
    Unknown,
}

/// How an MCP server is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// A program on this Mac, talked to over its standard input and output.
    Stdio,
    /// A server on the web, over HTTP.
    Http,
    /// A server on the web, over server-sent events.
    Sse,
}

#[expect(missing_docs, reason = "the names say it")]
impl Transport {
    pub const ALL: [Transport; 3] = [Transport::Stdio, Transport::Http, Transport::Sse];

    /// The name the agents' configurations use.
    pub fn id(self) -> &'static str {
        match self {
            Transport::Stdio => "stdio",
            Transport::Http => "http",
            Transport::Sse => "sse",
        }
    }
}

/// Where an MCP server's definition lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// This project, for this user only.
    Local,
    /// This project, shared with everyone who has it (`.mcp.json`).
    Project,
    /// Every project of this user.
    User,
}

#[expect(missing_docs, reason = "the names say it")]
impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Local, Scope::Project, Scope::User];

    /// The name the agents' configurations use.
    pub fn id(self) -> &'static str {
        match self {
            Scope::Local => "local",
            Scope::Project => "project",
            Scope::User => "user",
        }
    }

    pub fn from_id(id: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|scope| scope.id() == id)
    }
}

/// An MCP server as `/mcp` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    /// Its name.
    pub name: String,
    /// How it stands.
    pub state: McpState,
    /// Why it failed, or what else the agent says about it.
    pub detail: Option<String>,
    /// How it is reached, as the agent names it.
    pub transport: Option<String>,
    /// Where its definition lives.
    pub scope: Option<Scope>,
    /// How many tools it offers, while connected.
    pub tools: Option<usize>,
    /// Whether it can be signed in to: a server on the web.
    pub remote: bool,
}

/// A new MCP server as the form describes it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpDraft {
    pub name: String,
    pub transport: Transport,
    /// The program and its arguments, for `Stdio`.
    pub command: Vec<String>,
    /// The address, for `Http` and `Sse`.
    pub url: String,
    /// Variables for the program, `NAME=value`.
    pub env: Vec<(String, String)>,
    /// Headers for the server, `Name: value`.
    pub headers: Vec<(String, String)>,
    pub scope: Scope,
}

/// Why an agent cannot do an action of an overlay; none when it can. The overlay shows the action greyed with it.
pub type Blocked = Option<&'static str>;

/// What `/mcp` can do for an agent; an action it cannot do shows greyed with the reason.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpCaps {
    /// Why the states are not live, such as when they apply from the next session start.
    pub live: Blocked,
    pub toggle: Blocked,
    pub reconnect: Blocked,
    pub sign_in: Blocked,
    pub add: Blocked,
    pub remove: Blocked,
    /// Starting the session again, continuing its conversation, which servers that apply from the next start need.
    pub restart: Blocked,
    /// The transports a new server may use.
    pub transports: Vec<Transport>,
    /// The places a new server may go.
    pub scopes: Vec<Scope>,
}

/// What a permission rule does.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behavior {
    Allow,
    Ask,
    Deny,
}

#[expect(missing_docs, reason = "the names say it")]
impl Behavior {
    pub const ALL: [Behavior; 3] = [Behavior::Allow, Behavior::Ask, Behavior::Deny];

    pub fn id(self) -> &'static str {
        match self {
            Behavior::Allow => "allow",
            Behavior::Ask => "ask",
            Behavior::Deny => "deny",
        }
    }

    pub fn from_id(id: &str) -> Option<Behavior> {
        Behavior::ALL.into_iter().find(|b| b.id() == id)
    }
}

/// A permission rule as `/permissions` lists it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRule {
    pub behavior: Behavior,
    /// The rule, such as `Bash(git push *)`.
    pub rule: String,
    /// Where it lives, as the agent names it, which a removal takes back.
    pub source: String,
    /// Where it lives, for people.
    pub place: String,
    /// The agent's wording of what it allows.
    pub wording: Option<String>,
    /// Whether the user may remove it here.
    pub editable: bool,
}

/// The permission rules and the folders the agent may work in besides its own.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    pub rules: Vec<PermissionRule>,
    pub folders: Vec<String>,
}

/// What `/permissions` can do for an agent.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionCaps {
    pub add: Blocked,
    pub remove: Blocked,
    /// The places a new rule may go.
    pub scopes: Vec<Scope>,
}

/// A hook event the agent knows.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookEvent {
    pub name: String,
    pub summary: String,
    pub matcher: bool,
}

/// A hook as `/hooks` lists it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq)]
pub struct Hook {
    pub event: String,
    pub matcher: String,
    /// `command`, `prompt`, `http`, …
    pub kind: String,
    /// What runs.
    pub text: String,
    /// Where it lives, for people.
    pub place: String,
    /// Where it lives, as the agent names it.
    pub source: String,
    /// The definition as its file holds it, present for a hook the user may change.
    pub definition: Option<serde_json::Value>,
}

/// The hooks and the events they can run on.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hooks {
    pub hooks: Vec<Hook>,
    pub events: Vec<HookEvent>,
}

/// A new or changed hook as the form describes it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq)]
pub struct HookDraft {
    pub event: String,
    pub matcher: String,
    pub command: String,
    pub timeout: Option<u64>,
    pub scope: Scope,
}

/// An instruction file the agent reads.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionFile {
    pub label: String,
    pub place: String,
    pub path: std::path::PathBuf,
    pub exists: bool,
}

/// The rows of `/memory`.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memory {
    pub files: Vec<InstructionFile>,
    /// The folders it keeps memory in, by their label.
    pub folders: Vec<(String, std::path::PathBuf)>,
    /// Automatic memory: whether it is on and whether the user may switch it; none when the agent has none.
    pub automatic: Option<(bool, bool)>,
}

/// A setting as `/config` shows it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The agent's name for it.
    pub key: String,
    pub label: String,
    pub value: String,
    /// Where its value comes from, for people.
    pub source: String,
    /// The values to choose from, by the agent's id and the name shown; none where it cannot be changed here.
    pub choices: Vec<(String, String)>,
    /// The id of the value in use, among `choices`.
    pub current: String,
}

/// The rows of `/config`: the settings in effect, the output style and the files they live in.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub settings: Vec<Setting>,
    /// The output style in effect and the ones to choose from; none when the agent has none.
    pub styles: Option<(String, Vec<String>)>,
    /// The settings files, by their label, to open in an editor.
    pub files: Vec<(String, std::path::PathBuf)>,
}

/// A skill as `/skills` lists it.
#[expect(missing_docs, reason = "the names say it")]
#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub name: String,
    pub shown: String,
    pub description: String,
    pub source: String,
    pub tokens: Option<u64>,
    pub enabled: bool,
    /// What the agent needs back to change it.
    pub handles: serde_json::Value,
}

/// A plugin, installed or offered by a marketplace (`/plugins`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plugin {
    /// Its id, `name@marketplace`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The marketplace it comes from.
    pub marketplace: String,
    /// What it does.
    pub description: String,
    /// Its version, where known.
    pub version: Option<String>,
    /// Where it is installed; none for one only offered.
    pub scope: Option<Scope>,
    /// Whether it is switched on.
    pub enabled: bool,
    /// How many installed it, as the marketplace counts.
    pub installs: Option<u64>,
}

/// A marketplace plugins come from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marketplace {
    /// Its name.
    pub name: String,
    /// Where it comes from, such as a GitHub repository.
    pub source: String,
}

/// What `/plugins` shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plugins {
    /// The installed plugins.
    pub installed: Vec<Plugin>,
    /// The plugins the marketplaces offer.
    pub available: Vec<Plugin>,
    /// The marketplaces.
    pub marketplaces: Vec<Marketplace>,
}

/// How an install or update ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginStep {
    /// It is done.
    Done,
    /// It runs a command the marketplace declares, which the user has to see and accept first.
    Confirm {
        /// The command.
        command: String,
        /// What accepting exactly this command takes.
        sha256: String,
    },
}

/// A change to a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginChange {
    /// Switches it on.
    Enable,
    /// Switches it off.
    Disable,
    /// Removes it.
    Uninstall,
}

/// A change to a marketplace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketChange {
    /// Adds it from its source.
    Add,
    /// Fetches it again.
    Update,
    /// Removes it.
    Remove,
}

/// Who is signed in to the agent (`/logout`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// Whether anyone is signed in.
    pub signed_in: bool,
    /// How, in the user's words.
    pub method: String,
    /// The account's name or address, where the agent tells it.
    pub name: Option<String>,
}

/// What a report to the agent's maker is about (`/bug`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    /// Something does not work.
    Bug,
    /// Something could be better.
    Idea,
}

#[expect(missing_docs, reason = "the names say it")]
impl FeedbackKind {
    pub const ALL: [FeedbackKind; 2] = [FeedbackKind::Bug, FeedbackKind::Idea];

    pub fn id(self) -> &'static str {
        match self {
            FeedbackKind::Bug => "bug",
            FeedbackKind::Idea => "idea",
        }
    }
}
