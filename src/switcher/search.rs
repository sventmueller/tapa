//! Quick open: an index of each workspace's files and a snapshot of open tabs.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ide_core::{Cancel, LockIgnoringPoison, main_soon};
use ide_ui_common::workspace_host::WorkspaceId;
use ide_ui_terminal::palette::{self, Entry, Group, RankQuery, RankText};
use objc2_app_kit::NSWindow;
use splat_i18n::t;

use super::{Destination, entry, places, windows_front_first};

struct Root {
    workspace: WorkspaceId,
    path: PathBuf,
    name: String,
}

struct Candidate {
    entry: Entry,
    destination: Destination,
    icon: ide_ui_icons::Icon,
    searchable: RankText,
}

impl Candidate {
    fn new(entry: Entry, destination: Destination, icon: ide_ui_icons::Icon) -> Self {
        let title = entry.title.as_str();
        let name = match destination {
            Destination::File(..) => title.rsplit('/').next().unwrap_or(title),
            _ => title,
        };
        let searchable = RankText::new(name, &entry.hidden);
        Self {
            entry,
            destination,
            icon,
            searchable,
        }
    }
}

struct Catalog {
    title: Option<String>,
    entries: Vec<Candidate>,
}

#[derive(Clone)]
enum Files {
    Reading,
    Read(Arc<Catalog>),
    /// The folder could not be listed.
    Missing,
}

#[derive(Default)]
enum Ranking {
    #[default]
    Idle,
    /// A worker ranks and goes on with `next`, a query and its revision, once it is done.
    Working { next: Option<(u64, String)> },
}

#[derive(Default)]
struct Requests {
    query: String,
    ranking: Ranking,
}

struct Search {
    cancel: Cancel,
    /// Of each root.
    index: Mutex<Vec<Files>>,
    requests: Mutex<Requests>,
    revision: AtomicU64,
    refresh_queued: AtomicBool,
    tabs: Catalog,
}

pub(super) fn toggle(window: &NSWindow) {
    if palette::is_open() {
        palette::close();
        return;
    }
    let home = ide_core::home();
    let tabs = Catalog {
        title: None,
        entries: places()
            .into_iter()
            .map(|place| Candidate::new(entry(&place, 0, &home), place.destination, place.icon))
            .collect(),
    };
    let roots = roots();
    let search = Arc::new(Search {
        cancel: Cancel::new(),
        index: Mutex::new(vec![Files::Reading; roots.len()]),
        requests: Mutex::new(Requests::default()),
        revision: AtomicU64::new(0),
        refresh_queued: AtomicBool::new(false),
        tabs,
    });
    let handle = search.clone();
    palette::open_grouped(
        window,
        t("Datei suchen"),
        search.cancel.clone(),
        Rc::new(move |query| handle.request(query)),
    );
    if !roots.is_empty() {
        let worker = search.clone();
        if ide_core::thread::detach("workspace file index", move || worker.index(roots)).is_err() {
            search.index.lock_ignoring_poison().fill(Files::Missing);
            search.refresh();
        }
    }
}

fn roots() -> Vec<Root> {
    let windows = windows_front_first();
    let several = windows.len() > 1;
    let mut roots = Vec::new();
    for (number, window) in windows.iter().enumerate() {
        if window.is_quick() {
            continue;
        }
        let selected = window.selected_workspace().map(|workspace| workspace.id);
        for workspace in window.workspaces() {
            // Remote workspaces' placeholder folders contain no project files.
            if workspace.remote_machine().is_some() {
                continue;
            }
            let mut name = workspace.name();
            if several {
                name = format!("{name} · {} {}", t("Fenster"), number + 1);
            }
            roots.push((
                (workspace.scratch, number, Some(workspace.id) != selected),
                Root {
                    workspace: workspace.id,
                    path: workspace.base.clone(),
                    name,
                },
            ));
        }
    }
    roots.sort_by_key(|(order, _)| *order);
    first_of_each_folder(&mut roots);
    let mut counts = HashMap::new();
    for (_, root) in &roots {
        *counts.entry(root.name.clone()).or_insert(0) += 1;
    }
    let home = ide_core::home();
    roots
        .into_iter()
        .map(|(_, mut root)| {
            if counts[&root.name] > 1 {
                let path = ide_ui_workspaces::model::short_folder(&root.path, &home);
                root.name = format!("{} · {path}", root.name);
            }
            root
        })
        .collect()
}

/// A folder open in several workspaces, such as each window's Terminal's home folder, is walked once and its files
/// open in the first of them.
fn first_of_each_folder<T>(roots: &mut Vec<(T, Root)>) {
    let mut seen: Vec<PathBuf> = Vec::new();
    roots.retain(|(_, root)| {
        let first = !seen.contains(&root.path);
        if first {
            seen.push(root.path.clone());
        }
        first
    });
}

impl Search {
    fn index(self: &Arc<Self>, roots: Vec<Root>) {
        // Workspaces can be on independent volumes. Keep enough cores free for the foreground and parser.
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let workers = roots.len().min((cores / 2).clamp(1, 4));
        let roots = Mutex::new(roots.into_iter().enumerate());
        let work = || {
            ide_core::priority::utility();
            self.index_roots(&roots);
        };
        std::thread::scope(|scope| {
            for _ in 1..workers {
                if std::thread::Builder::new()
                    .name("workspace file index".into())
                    .spawn_scoped(scope, work)
                    .is_err()
                {
                    break;
                }
            }
            work();
        });
    }

    fn index_roots(self: &Arc<Self>, roots: &Mutex<impl Iterator<Item = (usize, Root)>>) {
        while !self.cancel.is_cancelled() {
            let Some((position, root)) = roots.lock_ignoring_poison().next() else {
                return;
            };
            let files = ide_project::file_list::files(&root.path, &self.cancel);
            let entries: Option<Vec<Candidate>> = files.map(|files| {
                files
                    .iter()
                    .take_while(|_| !self.cancel.is_cancelled())
                    .filter_map(|relative| file(&root, relative))
                    .collect()
            });
            if self.cancel.is_cancelled() {
                return;
            }
            let files = entries.map_or(Files::Missing, |entries| {
                Files::Read(Arc::new(Catalog {
                    title: Some(root.name),
                    entries,
                }))
            });
            self.index.lock_ignoring_poison()[position] = files;
            self.refresh();
        }
    }

    fn refresh(self: &Arc<Self>) {
        if !self.refresh_queued.swap(true, Ordering::AcqRel) {
            let search = self.clone();
            main_soon(move || {
                search.refresh_queued.store(false, Ordering::Release);
                palette::refresh_grouped(&search.cancel);
            });
        }
    }

    fn request(self: &Arc<Self>, query: String) {
        if self.cancel.is_cancelled() {
            return;
        }
        {
            let mut requests = self.requests.lock_ignoring_poison();
            if requests.query != query {
                requests.query.clone_from(&query);
                self.revision.fetch_add(1, Ordering::Release);
            }
            let wanted = (!query.trim().is_empty()).then(|| (self.revision.load(Ordering::Relaxed), query.clone()));
            if let Ranking::Working { next } = &mut requests.ranking {
                *next = wanted;
                return;
            }
            if wanted.is_none() {
                return;
            }
            requests.ranking = Ranking::Working { next: wanted };
        }
        let worker = self.clone();
        if ide_core::thread::detach("quick open matches", move || {
            ide_core::priority::user_initiated();
            worker.rank();
        })
        .is_err()
        {
            self.requests.lock_ignoring_poison().ranking = Ranking::Idle;
            if let Some((groups, destinations)) = results([&self.tabs], &query, || false) {
                present(&self.cancel, &query, groups, destinations, false);
            }
        }
    }

    fn rank(self: &Arc<Self>) {
        while !self.cancel.is_cancelled() {
            let (revision, query) = {
                let mut requests = self.requests.lock_ignoring_poison();
                let next = match &mut requests.ranking {
                    Ranking::Working { next } => next.take(),
                    Ranking::Idle => None,
                };
                let Some(next) = next else {
                    requests.ranking = Ranking::Idle;
                    return;
                };
                next
            };
            let index = self.index.lock_ignoring_poison().clone();
            let loading = index.iter().any(|files| matches!(files, Files::Reading));
            let read = index.iter().filter_map(|files| match files {
                Files::Read(catalog) => Some(catalog.as_ref()),
                Files::Reading | Files::Missing => None,
            });
            let catalogs = read.chain([&self.tabs]);
            if let Some((groups, destinations)) = results(catalogs, &query, || self.superseded(revision)) {
                let search = self.clone();
                main_soon(move || {
                    if !search.superseded(revision) {
                        present(&search.cancel, &query, groups, destinations, loading);
                    }
                });
            }
        }
    }

    fn superseded(&self, revision: u64) -> bool {
        self.cancel.is_cancelled() || self.revision.load(Ordering::Acquire) != revision
    }
}

fn file(root: &Root, relative: &Path) -> Option<Candidate> {
    let icon = ide_ui_icons::icon_of(&relative.file_name()?.to_string_lossy());
    Some(Candidate::new(
        Entry {
            title: relative.to_string_lossy().into_owned(),
            hidden: format!("{} {}", relative.display(), root.name),
            shortcut: String::new(),
            tag: 0,
        },
        Destination::File(root.workspace, root.path.join(relative)),
        icon,
    ))
}

type Results = (Vec<Group>, Vec<(Destination, ide_ui_icons::Icon)>);

fn results<'a>(
    catalogs: impl IntoIterator<Item = &'a Catalog>,
    query: &str,
    cancelled: impl Fn() -> bool,
) -> Option<Results> {
    if query.trim().is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    let query = RankQuery::new(query);
    let mut matches = Vec::new();
    for (section, catalog) in catalogs.into_iter().enumerate() {
        let rows = query.best(catalog.entries.iter().map(|entry| &entry.searchable), 100, &cancelled)?;
        if let Some(&(score, _)) = rows.first() {
            matches.push(((Reverse(score), section), catalog, rows));
        }
    }
    matches.sort_unstable_by_key(|(order, _, _)| *order);
    let mut destinations = Vec::new();
    let groups = matches
        .into_iter()
        .map(|(_, catalog, rows)| Group {
            title: catalog.title.clone(),
            entries: rows
                .into_iter()
                .map(|(_, index)| {
                    let candidate = &catalog.entries[index];
                    let tag = destinations.len();
                    destinations.push((candidate.destination.clone(), candidate.icon));
                    Entry {
                        tag,
                        ..candidate.entry.clone()
                    }
                })
                .collect(),
        })
        .collect();
    Some((groups, destinations))
}

fn present(
    cancel: &Cancel,
    query: &str,
    groups: Vec<Group>,
    destinations: Vec<(Destination, ide_ui_icons::Icon)>,
    loading: bool,
) {
    let destinations = Rc::new(destinations);
    let icons = destinations.clone();
    let chosen = Rc::new(move |tag: usize| {
        if let Some((destination, _)) = destinations.get(tag) {
            destination.clone().show();
        }
    });
    let icon: palette::ResultIcon = Rc::new(move |tag| match icons.get(tag)? {
        (Destination::File(_, path), _) => ide_ui_icons::image(path),
        (_, icon) => ide_ui_icons::icon_image(icon, 1.0),
    });
    palette::show_grouped(cancel, query, groups, loading, chosen, icon);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(id: u64, name: &str, paths: &[&str]) -> Catalog {
        let root = Root {
            workspace: WorkspaceId::new(id),
            path: PathBuf::from("/projects").join(name),
            name: name.to_string(),
        };
        Catalog {
            title: Some(root.name.clone()),
            entries: paths.iter().map(|path| file(&root, Path::new(path)).unwrap()).collect(),
        }
    }

    #[test]
    fn identical_names_are_grouped_and_open_in_their_own_workspace() {
        let alpha = catalog(1, "Alpha", &["src/settings.toml"]);
        let beta = catalog(2, "Beta", &["config/settings.toml", "settings.toml.bak"]);
        let (groups, destinations) = results([&alpha, &beta], "settings.toml", || false).unwrap();
        assert_eq!(groups[0].title.as_deref(), Some("Alpha"));
        assert_eq!(groups[1].title.as_deref(), Some("Beta"));
        assert_eq!(groups[1].entries.len(), 2);
        let settings = &groups[1].entries[0];
        assert_eq!(settings.title, "config/settings.toml");
        assert_eq!(
            destinations[settings.tag].0,
            Destination::File(WorkspaceId::new(2), "/projects/Beta/config/settings.toml".into())
        );
        let (groups, _) = results([&alpha, &beta], "config/settings.toml", || false).unwrap();
        assert_eq!(groups[0].title.as_deref(), Some("Beta"));
        assert!(results([&alpha, &beta], " \t", || false).unwrap().0.is_empty());
    }

    #[test]
    fn a_folder_open_in_several_workspaces_is_one_root_opening_in_the_first() {
        let root = |id: u64, path: &str| Root {
            workspace: WorkspaceId::new(id),
            path: PathBuf::from(path),
            name: format!("{id}"),
        };
        let mut roots = vec![
            (0, root(1, "/Users/u")),
            (1, root(2, "/projects/a")),
            (2, root(3, "/Users/u")),
        ];
        first_of_each_folder(&mut roots);
        let kept: Vec<u64> = roots.iter().map(|(_, root)| root.workspace.get()).collect();
        assert_eq!(kept, [1, 2]);
    }

    #[test]
    fn a_large_group_keeps_its_best_hundred_in_stable_order() {
        let paths: Vec<_> = (0..150).map(|i| format!("dir{i:03}/app_copy.rs")).collect();
        let paths: Vec<_> = paths.iter().map(String::as_str).chain(["last/app.rs"]).collect();
        let alpha = catalog(1, "Alpha", &paths);
        let (groups, _) = results([&alpha], "app.rs", || false).unwrap();
        let rows = &groups[0].entries;
        assert_eq!(rows.len(), 100);
        assert_eq!(rows[0].title, "last/app.rs");
        assert_eq!(rows[1].title, "dir000/app_copy.rs");
        assert_eq!(rows[99].title, "dir098/app_copy.rs");
    }
}
