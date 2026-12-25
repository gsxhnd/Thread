use super::{Workspace, job::Job};
use cpui::{Ui, Waker};
use std::sync::Arc;
use zerda_core::model::{Body, Draft};
use zerda_net::{
    http::{self, Reply},
    live::Session,
};

#[derive(Clone, Copy, PartialEq, Hash, Default)]
pub enum Editor {
    #[default]
    Params,
    Headers,
    Body,
    Auth,
    Checks,
    Settings,
}
#[derive(Clone, Copy, PartialEq, Hash, Default)]
pub enum Preview {
    #[default]
    Body,
    Headers,
    Raw,
    Checks,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Source {
    #[default]
    New,
    Saved(usize),
    Example(usize),
    History(usize),
}
pub struct Exchange {
    pub draft: Draft,
    pub result: Result<Reply, String>,
}

#[derive(Default)]
pub struct Tab {
    pub draft: Draft,
    pub source: Source,
    pub response: Option<usize>,
    pub editor: Editor,
    pub preview: Preview,
    pub session: Session,
    pub id: u64,
    pub schema: Option<zerda_net::graphql::GraphqlSchema>,
    schema_job: Option<Job<Result<zerda_net::graphql::GraphqlSchema, String>>>,
    task: Option<Job<Exchange>>,
}
impl Tab {
    pub(super) fn blank(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
    pub fn sending(&self) -> bool {
        self.task.is_some() || self.schema_job.is_some()
    }
    pub fn cancel(&mut self) {
        self.task = None;
        self.schema_job = None;
        if self.session.active() {
            self.session.stop();
        }
    }
    pub fn label(&self) -> &str {
        if !self.draft.name.trim().is_empty() {
            return self.draft.name.trim();
        }
        if self.draft.url.is_empty() {
            return "新建请求";
        }
        self.draft
            .url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
    }
}

impl Workspace {
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    fn original(&self, source: Source) -> Option<&Draft> {
        match source {
            Source::New => None,
            Source::Saved(i) => self.saved.get(i).map(Arc::as_ref),
            Source::Example(i) => self.examples.get(i),
            Source::History(i) => self.history.get(i).map(|item| &item.draft),
        }
    }
    pub fn dirty(&self, index: usize) -> bool {
        let tab = &self.tabs[index];
        match self.original(tab.source) {
            Some(original) => tab.draft != *original,
            None => tab.draft != self.blank,
        }
    }
    pub fn open(&mut self, source: Source) {
        if self.busy() {
            return;
        }
        if source != Source::New
            && let Some(i) = self.tabs.iter().position(|t| t.source == source)
        {
            self.active = i;
            return;
        }
        let mut draft = self.original(source).cloned().unwrap_or_default();
        if source == Source::New {
            draft = self.blank.clone();
        }
        let editor = if draft.body == Body::None && !draft.protocol.live() {
            Editor::Params
        } else {
            Editor::Body
        };
        let response = if let Source::History(i) = source {
            Some(i)
        } else {
            None
        };
        self.revision += 1;
        let tab = Tab {
            preview: if response
                .and_then(|i| self.history.get(i))
                .and_then(|e| e.result.as_ref().ok())
                .is_some_and(|r| !r.checks.is_empty() && !r.passed())
            {
                Preview::Checks
            } else {
                Preview::Body
            },
            draft,
            source,
            editor,
            response,
            id: self.revision,
            ..Tab::default()
        };
        if self.tab().source == Source::New
            && !self.dirty(self.active)
            && self.tab().response.is_none()
            && source != Source::New
        {
            self.tabs[self.active] = tab;
        } else {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
    }
    pub fn import_curl(&mut self) -> Result<(), String> {
        if self.busy() {
            return Err("请等待文件保存完成".into());
        }
        let draft = zerda_net::curl::parse(&self.import_command)?;
        self.open(Source::New);
        let tab = self.tab_mut();
        tab.editor = if draft.body == Body::None {
            Editor::Params
        } else {
            Editor::Body
        };
        tab.draft = draft;
        self.view = super::View::Collection;
        self.import_command.clear();
        Ok(())
    }
    pub fn close(&mut self, index: usize) {
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.revision += 1;
            let mut tab = Tab::blank(self.revision);
            tab.draft = self.blank.clone();
            self.tabs.push(tab);
        }
        if index < self.active || self.active == self.tabs.len() {
            self.active -= 1;
        }
    }
    pub fn send(&mut self, waker: Waker) {
        if self.busy() || self.tab().sending() || self.tab().draft.protocol.live() {
            return;
        }
        let vars = self.environments[self.environment].vars.clone();
        let client = self.client.clone();
        let tab = &mut self.tabs[self.active];
        tab.response = None;
        tab.preview = Preview::Body;
        let draft = tab.draft.clone();
        tab.task = Some(Job::start(&self.runtime, waker, async move {
            let result = http::send(&client, &draft, &vars).await;
            Exchange { draft, result }
        }));
    }
    pub fn discover_schema(&mut self, waker: Waker) {
        let vars = self.environments[self.environment].vars.clone();
        let tab = &mut self.tabs[self.active];
        let draft = tab.draft.clone();
        let client = self.client.clone();
        tab.schema_job = Some(Job::start(&self.runtime, waker, async move {
            zerda_net::graphql::discover(&client, draft, &vars).await
        }));
    }
    pub fn connect(&mut self, ui: &mut Ui<'_>, discover: bool) {
        let _guard = self.runtime.enter();
        let tab = &mut self.tabs[self.active];
        let vars = &self.environments[self.environment].vars;
        let waker = ui.waker();
        let wake = move || waker.wake();
        if tab.draft.subscription() {
            match http::build(&self.client, &tab.draft, vars) {
                Ok(request) => tab.session.start_subscription(request, wake),
                Err(e) => {
                    ui.toast(e).danger();
                }
            }
            return;
        }
        if let Err(e) = tab.session.start(&tab.draft, vars, wake, discover) {
            ui.toast(e).danger();
        }
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.runner.update_history(0);
        for tab in &mut self.tabs {
            tab.response = None;
            if matches!(tab.source, Source::History(_)) {
                tab.source = Source::New;
            }
        }
    }
    pub(super) fn push_history(&mut self, item: Exchange) {
        let limit = self.history_limit();
        self.runner.update_history(limit);
        self.history.push_front(item);
        self.history.truncate(limit);
        for tab in &mut self.tabs {
            tab.response = tab.response.map(|i| i + 1).filter(|&i| i < limit);
            if let Source::History(i) = tab.source {
                tab.source = if i + 1 < limit {
                    Source::History(i + 1)
                } else {
                    Source::New
                };
            }
        }
    }
    fn record(&mut self, index: usize, item: Exchange) {
        if item
            .result
            .as_ref()
            .is_ok_and(|r| !r.checks.is_empty() && !r.passed())
        {
            self.tabs[index].preview = Preview::Checks;
        }
        self.push_history(item);
        let tab = &mut self.tabs[index];
        tab.response = Some(0);
        if matches!(tab.source, Source::History(_)) {
            tab.source = Source::History(0);
        }
    }
    pub(super) fn receive_requests(&mut self, ui: &mut Ui<'_>) {
        for i in 0..self.tabs.len() {
            self.tabs[i].session.drain();
            if let Some(result) = Job::take(&mut self.tabs[i].schema_job) {
                match result.and_then(|v| v) {
                    Ok(schema) => {
                        ui.toast(format_args!("已加载 {} 个类型", schema.types.len()))
                            .success();
                        self.tabs[i].schema = Some(schema);
                    }
                    Err(e) => {
                        ui.toast(e).danger();
                    }
                }
            }
            if let Some(result) = Job::take(&mut self.tabs[i].task) {
                match result {
                    Ok(item) => self.record(i, item),
                    Err(e) => {
                        ui.toast(e).danger();
                    }
                }
            }
        }
    }
}
