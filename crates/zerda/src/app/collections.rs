use super::{Source, View, Workspace, job::Job, traffic::Traffic};
use cpui::Ui;
use std::{collections::BTreeSet, io, path::PathBuf, sync::Arc};
use zerda_model::Draft;
use zerda_store as store;

/// What a write to the collection files changes. The files are written in the background, and
/// the workspace takes the result only once it is on disk.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The open request is stored at this index, or appended when it is the next one.
    Save(usize),
    Delete,
    /// The request at `from` moves to `to` and joins the folder `group`.
    Move {
        from: usize,
        to: usize,
        group: String,
    },
    /// The example `example` joins the collection at `at`, in the folder `group`.
    Copy {
        example: usize,
        at: usize,
        group: String,
    },
    /// A folder is added at the end.
    Create(String),
    /// The folder at `index` takes a new name, and so do the requests in it.
    Rename {
        index: usize,
        name: String,
    },
    /// The folder at `index` goes away, and its requests join the default one.
    Remove(usize),
    /// The folder at `from` moves to `to`.
    Shift {
        from: usize,
        to: usize,
    },
}

/// Where a dragged request is let go: next to another request, or at the end of a folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Before(usize),
    After(usize),
    Into(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Folder(usize),
    /// An open folder that holds no request.
    Empty(usize),
    Saved(usize),
    Examples,
    Example(usize),
}

/// The folders in the order they are shown: the default one, then those the workspace keeps,
/// then any others the requests name.
pub(super) fn folders_of(saved: &[Arc<Draft>], stored: Vec<String>) -> Vec<String> {
    let mut folders = vec![String::new()];
    for name in stored {
        if !folders.contains(&name) {
            folders.push(name);
        }
    }
    let named: BTreeSet<_> = saved
        .iter()
        .map(|d| d.group.clone())
        .filter(|group| !folders.contains(group))
        .collect();
    folders.extend(named);
    folders
}

/// The index a request takes when the one at `from` moves to `to`.
fn moved(index: usize, from: usize, to: usize) -> usize {
    match index {
        i if i == from => to,
        i if from < to && i > from && i <= to => i - 1,
        i if to < from && i >= to && i < from => i + 1,
        i => i,
    }
}

impl Workspace {
    pub fn filter_saved(&mut self) {
        self.settle_folders();
        let query = self.search.trim().to_lowercase();
        let mut rows = Vec::new();
        for (index, folder) in self.folders.iter().enumerate() {
            let mut items = self
                .saved
                .iter()
                .enumerate()
                .filter(|(_, d)| d.group == *folder && d.matches(&query))
                .map(|(i, _)| i)
                .peekable();
            if !query.is_empty() && items.peek().is_none() {
                continue;
            }
            rows.push(Row::Folder(index));
            if self.collapsed.contains(folder) && query.is_empty() {
                continue;
            }
            if items.peek().is_none() && query.is_empty() {
                rows.push(Row::Empty(index));
            }
            rows.extend(items.map(Row::Saved));
        }
        let mut examples = self
            .examples
            .iter()
            .enumerate()
            .filter(|(_, d)| d.matches(&query))
            .peekable();
        if examples.peek().is_some() {
            rows.push(Row::Examples);
            if self.settings.show_examples || !query.is_empty() {
                rows.extend(examples.map(|(i, _)| Row::Example(i)));
            }
        }
        self.rows = rows;
    }

    /// Takes in the folders that the requests name and the workspace does not know yet.
    pub(super) fn settle_folders(&mut self) {
        if self.saved.iter().any(|d| !self.folders.contains(&d.group)) {
            self.folders = folders_of(&self.saved, std::mem::take(&mut self.folders));
        }
    }

    /// The change that puts the request at `from` where it was let go, or `None` when it is
    /// there already.
    pub fn place(&self, from: usize, slot: Slot) -> Option<Change> {
        let group = match slot {
            Slot::Before(i) | Slot::After(i) => self.saved.get(i)?.group.clone(),
            Slot::Into(folder) => self.folders.get(folder)?.clone(),
        };
        let rest: Vec<_> = (0..self.saved.len()).filter(|&i| i != from).collect();
        let at = match slot {
            Slot::Before(i) => rest.iter().position(|&x| x == i)?,
            Slot::After(i) => rest.iter().position(|&x| x == i)? + 1,
            Slot::Into(_) => rest
                .iter()
                .rposition(|&x| self.saved[x].group == group)
                .map_or(rest.len(), |p| p + 1),
        };
        let there = at == from && group == self.saved.get(from)?.group;
        (!there).then_some(Change::Move {
            from,
            to: at,
            group,
        })
    }

    /// The change that puts a copy of the example `example` where it was let go.
    pub fn copy(&self, example: usize, slot: Slot) -> Option<Change> {
        self.examples.get(example)?;
        let group = match slot {
            Slot::Before(i) | Slot::After(i) => self.saved.get(i)?.group.clone(),
            Slot::Into(folder) => self.folders.get(folder)?.clone(),
        };
        let at = match slot {
            Slot::Before(i) => i,
            Slot::After(i) => i + 1,
            Slot::Into(_) => self
                .saved
                .iter()
                .rposition(|d| d.group == group)
                .map_or(self.saved.len(), |p| p + 1),
        };
        Some(Change::Copy { example, at, group })
    }

    /// The change that moves the request at `index` one place up or down within its folder.
    pub fn step(&self, index: usize, down: bool) -> Option<Change> {
        let group = &self.saved.get(index)?.group;
        let mut neighbors = self
            .saved
            .iter()
            .enumerate()
            .filter(|(_, d)| d.group == *group);
        if down {
            let next = neighbors.find(|(i, _)| *i > index)?.0;
            self.place(index, Slot::After(next))
        } else {
            let previous = neighbors.take_while(|(i, _)| *i < index).last()?.0;
            self.place(index, Slot::Before(previous))
        }
    }

    /// The change that moves the folder at `from` next to the one at `to`, after it when
    /// `after`. The default folder stays first.
    pub fn shift(&self, from: usize, to: usize, after: bool) -> Option<Change> {
        if from == 0 || from == to || to >= self.folders.len() || (to == 0 && !after) {
            return None;
        }
        let rest = to - usize::from(from < to) + usize::from(after);
        (rest != from).then_some(Change::Shift { from, to: rest })
    }

    pub fn environments_changed(&self) -> bool {
        self.environments != self.saved_environments
    }
    pub fn save_environments(&mut self, ui: &mut Ui<'_>) {
        let Ok(path) = &self.storage else { return };
        let path = store::environment_path(path);
        let values = self.environments.clone();
        self.env_job = Some(Job::start(&self.runtime, ui.waker(), async move {
            tokio::task::spawn_blocking(move || store::save(&path, &values))
                .await
                .unwrap_or_else(|e| Err(io::Error::other(e)))
        }));
    }
    /// The requests and the folders as `change` leaves them, or `None` when it has nothing to
    /// change.
    pub fn apply(&self, change: &Change) -> Option<(Vec<Arc<Draft>>, Vec<String>)> {
        let mut items = self.saved.clone();
        let mut folders = self.folders.clone();
        match change {
            Change::Save(index) => {
                let mut draft = self.tab().draft.clone();
                draft.name = self.save_name.trim().to_owned();
                draft.group = self.save_group.trim().to_owned();
                if *index == items.len() {
                    items.push(Arc::new(draft));
                } else {
                    items[*index] = Arc::new(draft);
                }
            }
            Change::Delete => {
                let Source::Saved(index) = self.tab().source else {
                    return None;
                };
                items.remove(index);
            }
            Change::Move { from, to, group } => {
                let mut draft = (*items.remove(*from)).clone();
                draft.group.clone_from(group);
                items.insert(*to, Arc::new(draft));
            }
            Change::Copy { example, at, group } => {
                let mut draft = self.examples.get(*example)?.clone();
                draft.group.clone_from(group);
                items.insert(*at, Arc::new(draft));
            }
            Change::Create(name) => folders.push(name.clone()),
            Change::Rename { index, name } => {
                let old = std::mem::replace(&mut folders[*index], name.clone());
                rejoin(&mut items, &old, name);
            }
            Change::Remove(index) => {
                let old = folders.remove(*index);
                rejoin(&mut items, &old, "");
            }
            Change::Shift { from, to } => {
                let name = folders.remove(*from);
                folders.insert(*to, name);
            }
        }
        Some((items, folders))
    }
    pub fn store(&mut self, ui: &mut Ui<'_>, change: Change) {
        if self.busy() {
            return;
        }
        let Ok(path) = &self.storage else { return };
        let path = path.clone();
        let Some((items, folders)) = self.apply(&change) else {
            return;
        };
        // A folder keeps its folded state under the name it takes.
        let folded = match &change {
            Change::Rename { index, .. } | Change::Remove(index) => {
                self.collapsed.remove(&self.folders[*index])
            }
            _ => false,
        };
        if folded && let Change::Rename { name, .. } = &change {
            self.collapsed.insert(name.clone());
        }
        let folder_path = store::folder_path(&path);
        let change = change.clone();
        self.saving = Some(Job::start(&self.runtime, ui.waker(), async move {
            let result = tokio::task::spawn_blocking(move || {
                // The default folder is the one every request without a folder is in.
                let named: Vec<_> = folders.iter().filter(|name| !name.is_empty()).collect();
                store::save(&path, &items)?;
                store::save(&folder_path, &named)?;
                Ok((items, folders))
            })
            .await
            .unwrap_or_else(|e| Err(io::Error::other(e)));
            (change, result)
        }));
    }
    pub fn switch_workspace(&mut self, ui: &mut Ui<'_>, path: io::Result<PathBuf>) {
        if self.busy()
            || self.runner.running()
            || self.capture.active()
            || self
                .tabs
                .iter()
                .enumerate()
                .any(|(i, tab)| self.dirty(i) || tab.sending() || tab.session.active())
        {
            ui.toast("请先保存或关闭改动的标签，并停止请求和代理")
                .warning();
            return;
        }
        let path = match path {
            Ok(path) => path,
            Err(error) => {
                ui.toast(error).danger();
                return;
            }
        };
        if self.environments_changed() {
            self.pending_workspace = Some(path);
            ui.open_dialog("switch");
            return;
        }
        self.load_workspace(ui, path);
    }
    pub fn load_workspace(&mut self, ui: &mut Ui<'_>, path: PathBuf) {
        match store::environments(&path).and_then(|env| Ok((env, store::read(&path)?, path))) {
            Err(error) => {
                ui.toast(format_args!("工作区读取失败：{error}")).danger();
            }
            Ok((environments, saved, path)) => {
                let folders = store::folders(&path);
                self.storage = Ok(path);
                self.saved = saved.into_iter().map(Arc::new).collect();
                self.folders = folders_of(&self.saved, folders);
                self.search.clear();
                self.collapsed.clear();
                self.filter_saved();
                self.clear_history();
                self.revision += 1;
                self.tabs = vec![super::Tab::blank(self.revision)];
                self.active = 0;
                self.saved_environments = environments.clone();
                self.environments = environments;
                self.capture = Traffic::default();
                self.runner = Default::default();
                self.environment = 0;
                self.view = View::Collection;
                ui.toast("已切换工作区").success();
            }
        }
    }
    pub fn export_body(&mut self, ui: &mut Ui<'_>, path: PathBuf, bytes: Vec<u8>) {
        self.exporting = Some(Job::start(&self.runtime, ui.waker(), async move {
            tokio::task::spawn_blocking(move || store::save_bytes(&path, &bytes))
                .await
                .unwrap_or_else(|e| Err(io::Error::other(e)))
        }));
    }
    pub(super) fn receive_saves(&mut self, ui: &mut Ui<'_>) {
        if let Some(result) = Job::take(&mut self.exporting) {
            match result.and_then(|v| v.map_err(|e| e.to_string())) {
                Ok(()) => {
                    ui.toast("响应正文已保存").success();
                }
                Err(e) => {
                    ui.toast(format_args!("导出失败：{e}")).danger();
                }
            }
        }
        if let Some(result) = Job::take(&mut self.env_job) {
            match result.and_then(|v| v.map_err(|e| e.to_string())) {
                Ok(()) => {
                    self.saved_environments.clone_from(&self.environments);
                    ui.toast("环境已保存").success();
                }
                Err(e) => {
                    ui.toast(format_args!("无法保存环境：{e}")).danger();
                }
            }
        }
        if let Some(result) = Job::take(&mut self.saving) {
            match result.and_then(|(change, r)| {
                r.map(|(items, folders)| (change, items, folders))
                    .map_err(|e| e.to_string())
            }) {
                Err(e) => {
                    ui.toast(format_args!("保存失败：{e}")).danger();
                }
                Ok((change, items, folders)) => {
                    self.saved = items;
                    self.folders = folders_of(&self.saved, folders);
                    match change {
                        Change::Save(i) => {
                            self.tabs[self.active].draft = (*self.saved[i]).clone();
                            self.tabs[self.active].source = Source::Saved(i);
                            self.collapsed.remove(&self.saved[i].group);
                            self.search.clear();
                            self.view = View::Collection;
                            ui.toast("已保存到集合").success();
                        }
                        Change::Delete => {
                            if let Source::Saved(index) = self.tab().source {
                                self.close(self.active);
                                for tab in &mut self.tabs {
                                    if let Source::Saved(i) = &mut tab.source
                                        && *i > index
                                    {
                                        *i -= 1;
                                    }
                                }
                            }
                            ui.toast("已删除请求").success();
                        }
                        Change::Move { from, to, .. } => {
                            for tab in &mut self.tabs {
                                if let Source::Saved(i) = &mut tab.source {
                                    *i = moved(*i, from, to);
                                }
                            }
                        }
                        Change::Copy { at, .. } => {
                            for tab in &mut self.tabs {
                                if let Source::Saved(i) = &mut tab.source
                                    && *i >= at
                                {
                                    *i += 1;
                                }
                            }
                            ui.toast("示例请求已加入集合").success();
                        }
                        Change::Create(_)
                        | Change::Rename { .. }
                        | Change::Remove(_)
                        | Change::Shift { .. } => {}
                    }
                    // An open tab follows the folder of the request it shows.
                    for tab in &mut self.tabs {
                        if let Source::Saved(i) = tab.source {
                            tab.draft.group.clone_from(&self.saved[i].group);
                        }
                    }
                    self.filter_saved();
                }
            }
        }
    }
}

/// Moves the requests of the folder `old` into the folder `name`.
fn rejoin(items: &mut [Arc<Draft>], old: &str, name: &str) {
    for item in items.iter_mut().filter(|d| d.group == old) {
        *item = Arc::new(Draft {
            group: name.to_owned(),
            ..(**item).clone()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerda_settings::Settings;

    /// Requests named by their folder and their name.
    fn drafts(items: &[(&str, &str)]) -> Vec<Arc<Draft>> {
        items
            .iter()
            .map(|&(group, name)| {
                Arc::new(Draft {
                    group: (*group).into(),
                    name: name.into(),
                    ..Draft::default()
                })
            })
            .collect()
    }

    fn workspace(items: &[(&str, &str)]) -> Workspace {
        let mut app =
            Workspace::with_settings(Err(io::Error::other("no storage")), Settings::default())
                .unwrap();
        app.saved = drafts(items);
        app.filter_saved();
        app
    }

    fn places(items: &[Arc<Draft>]) -> Vec<(&str, &str)> {
        items
            .iter()
            .map(|d| (d.name.as_str(), d.group.as_str()))
            .collect()
    }

    #[test]
    fn folders_keep_their_order_and_take_in_the_ones_requests_name() {
        let saved = drafts(&[("b", ""), ("", ""), ("a", ""), ("b", "")]);
        assert_eq!(folders_of(&saved, vec![]), ["", "a", "b"]);
        assert_eq!(
            folders_of(&saved, vec!["b".into(), "c".into()]),
            ["", "b", "c", "a"]
        );
        assert_eq!(
            folders_of(&saved, vec!["b".into(), "b".into()]),
            ["", "b", "a"]
        );
    }

    #[test]
    fn moving_a_request_takes_the_index_of_its_place() {
        assert_eq!(moved(2, 2, 4), 4);
        assert_eq!(moved(3, 2, 4), 2);
        assert_eq!(moved(5, 2, 4), 5);
        assert_eq!(moved(0, 4, 1), 0);
        assert_eq!(moved(2, 4, 1), 3);
        assert_eq!(moved(4, 4, 1), 1);
    }

    #[test]
    fn a_request_goes_where_it_is_dropped() {
        let app = workspace(&[("", "a"), ("", "b"), ("x", "c"), ("x", "d")]);
        let mv = |from, to, group: &str| {
            Some(Change::Move {
                from,
                to,
                group: group.into(),
            })
        };
        assert_eq!(app.place(0, Slot::After(1)), mv(0, 1, ""));
        assert_eq!(app.place(0, Slot::Before(3)), mv(0, 2, "x"));
        assert_eq!(app.place(0, Slot::Into(1)), mv(0, 3, "x"));
        assert_eq!(app.place(0, Slot::Into(0)), mv(0, 1, ""));
        assert_eq!(app.place(0, Slot::Before(1)), None);
        assert_eq!(app.place(3, Slot::Into(1)), None);
        assert_eq!(app.place(0, Slot::Before(9)), None);
        assert_eq!(app.place(0, Slot::Into(7)), None);
    }

    #[test]
    fn a_request_steps_within_its_folder() {
        let app = workspace(&[("", "a"), ("x", "c"), ("", "b"), ("x", "d")]);
        let mv = |from, to, group: &str| {
            Some(Change::Move {
                from,
                to,
                group: group.into(),
            })
        };
        assert_eq!(app.step(0, true), mv(0, 2, ""));
        assert_eq!(app.step(0, false), None);
        assert_eq!(app.step(2, false), mv(2, 0, ""));
        assert_eq!(app.step(2, true), None);
        assert_eq!(app.step(1, true), mv(1, 3, "x"));
        assert_eq!(app.step(3, false), mv(3, 1, "x"));
    }

    #[test]
    fn an_example_is_copied_where_it_is_dropped() {
        let app = workspace(&[("", "a"), ("x", "c")]);
        let copy = |at, group: &str| {
            Some(Change::Copy {
                example: 1,
                at,
                group: group.into(),
            })
        };
        assert_eq!(app.copy(1, Slot::Before(0)), copy(0, ""));
        assert_eq!(app.copy(1, Slot::After(1)), copy(2, "x"));
        assert_eq!(app.copy(1, Slot::Into(0)), copy(1, ""));
        assert_eq!(app.copy(1, Slot::Into(1)), copy(2, "x"));
        assert_eq!(app.copy(1, Slot::Before(9)), None);
        assert_eq!(app.copy(9, Slot::Into(0)), None);
        let name = app.examples[1].name.clone();
        let (items, folders) = app.apply(&copy(1, "").unwrap()).unwrap();
        assert_eq!(folders, ["", "x"]);
        assert_eq!(places(&items), [("a", ""), (name.as_str(), ""), ("c", "x")]);
        // The example itself stays where it is.
        assert_eq!(app.examples[1].name, name);
    }

    #[test]
    fn folders_move_among_themselves_but_the_default_stays_first() {
        let mut app = workspace(&[]);
        app.folders = ["", "a", "b", "c"].map(String::from).to_vec();
        assert_eq!(
            app.shift(1, 3, true),
            Some(Change::Shift { from: 1, to: 3 })
        );
        assert_eq!(
            app.shift(3, 1, false),
            Some(Change::Shift { from: 3, to: 1 })
        );
        assert_eq!(
            app.shift(2, 0, true),
            Some(Change::Shift { from: 2, to: 1 })
        );
        assert_eq!(app.shift(0, 2, true), None);
        assert_eq!(app.shift(2, 0, false), None);
        assert_eq!(app.shift(1, 1, true), None);
        assert_eq!(app.shift(1, 9, true), None);
    }

    #[test]
    fn changes_leave_the_requests_and_folders_they_name() {
        let mut app = workspace(&[("", "a"), ("x", "c"), ("", "b")]);
        app.folders = ["", "x", "y"].map(String::from).to_vec();
        let (_, folders) = app.apply(&Change::Create("z".into())).unwrap();
        assert_eq!(folders, ["", "x", "y", "z"]);
        app.folders = ["", "x", "y", "z"].map(String::from).to_vec();
        let (_, folders) = app.apply(&Change::Shift { from: 1, to: 2 }).unwrap();
        assert_eq!(folders, ["", "y", "x", "z"]);
        let (items, folders) = app
            .apply(&Change::Rename {
                index: 1,
                name: "w".into(),
            })
            .unwrap();
        assert_eq!(folders, ["", "w", "y", "z"]);
        assert_eq!(places(&items), [("a", ""), ("c", "w"), ("b", "")]);
        let (items, folders) = app.apply(&Change::Remove(1)).unwrap();
        assert_eq!(folders, ["", "y", "z"]);
        assert_eq!(places(&items), [("a", ""), ("c", ""), ("b", "")]);
        let (items, _) = app
            .apply(&Change::Move {
                from: 0,
                to: 2,
                group: "x".into(),
            })
            .unwrap();
        assert_eq!(places(&items), [("c", "x"), ("b", ""), ("a", "x")]);
        // Nothing is stored for a request that is not saved.
        app.open(Source::New);
        assert_eq!(app.apply(&Change::Delete), None);
    }
}
