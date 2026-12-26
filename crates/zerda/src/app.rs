mod collections;
mod job;
mod live;
mod requests;
mod runner;
mod settings;
mod traffic;

pub use collections::{Change, Row, Slot};
use job::Job;
pub use live::Session;
pub use requests::{Editor, Exchange, Preview, Source, Tab};
#[cfg(test)]
pub use runner::Summary;
pub use settings::settings_window;
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use traffic::Traffic;

use cpui::Ui;
use tokio::runtime::Runtime;
use zerda_http::http;
use zerda_model::{Draft, Environment};
use zerda_settings::Settings;
use zerda_store as store;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum View {
    #[default]
    Collection,
    History,
    Environments,
    Capture,
    Runner,
}

type SaveResult = (Change, io::Result<(Vec<Arc<Draft>>, Vec<String>)>);

pub struct Workspace {
    pub runtime: Runtime,
    pub client: http::Client,
    saving: Option<Job<SaveResult>>,
    pub storage: Result<PathBuf, String>,
    pub saved: Vec<Arc<Draft>>,
    /// Every folder of the collection in the order they are shown; the first is the default one.
    pub folders: Vec<String>,
    pub rows: Vec<Row>,
    env_job: Option<Job<io::Result<()>>>,
    pub examples: [Draft; 6],
    pub history: VecDeque<Exchange>,
    pub runner: runner::Runner,
    pub import_command: String,
    pub import_error: String,
    pub pending_export: Option<Vec<u8>>,
    exporting: Option<Job<io::Result<()>>>,
    pub environments: Vec<Environment>,
    saved_environments: Vec<Environment>,
    pub pending_workspace: Option<PathBuf>,
    pub environment: usize,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub closing: usize,
    pub confirm_exit: bool,
    pub search: String,
    pub view: View,
    pub sidebar: bool,
    pub split: f32,
    /// The width of the request when the response sits beside it instead of below it.
    pub side_split: f32,
    revision: u64,

    pub settings: Settings,
    saved_settings: Settings,
    /// Where the preferences are stored; tests point this at a file of their own.
    pub settings_path: PathBuf,
    applied: Option<settings::Applied>,
    /// What a request looks like before anything is typed into it.
    blank: Draft,

    pub capture: Traffic,
    pub collapsed: std::collections::HashSet<String>,
    pub save_name: String,
    pub save_group: String,
    /// The folder being named by the dialog: a new one, or the one at this index.
    pub folder_index: Option<usize>,
    pub folder_name: String,
    pub folder_error: String,
    /// The folder the dialog asks to delete.
    pub removing: usize,
}

impl Workspace {
    pub fn new(path: io::Result<PathBuf>) -> Result<Self, Box<dyn std::error::Error>> {
        Self::with_settings(path, store::settings())
    }

    pub fn with_settings(
        path: io::Result<PathBuf>,
        settings: Settings,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut saved = Vec::new();
        let mut environments = Environment::defaults();
        let mut folders = Vec::new();
        let storage = path
            .and_then(|path| {
                environments = store::environments(&path)?;
                saved = store::read(&path)?;
                folders = store::folders(&path);
                Ok(path)
            })
            .map_err(|e| e.to_string());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .enable_all()
            .build()?;
        let settings = settings.sanitized();
        let mut app = Self {
            runtime,
            client: http::client()?,
            saving: None,
            storage,
            saved: saved.into_iter().map(Arc::new).collect(),
            folders: Vec::new(),
            rows: vec![],
            env_job: None,
            examples: Draft::examples(),
            history: VecDeque::new(),
            runner: Default::default(),
            import_command: String::new(),
            import_error: String::new(),
            pending_export: None,
            exporting: None,
            tabs: vec![Tab::default()],
            active: 0,
            closing: 0,
            confirm_exit: false,
            saved_environments: environments.clone(),
            pending_workspace: None,
            environments,
            environment: 0,
            search: String::new(),
            view: View::Collection,
            sidebar: true,
            split: 285.,
            side_split: 400.,
            revision: 0,

            settings: settings.clone(),
            saved_settings: settings,
            settings_path: store::settings_path()
                .unwrap_or_else(|_| std::env::temp_dir().join("zerda-settings.json")),
            applied: None,
            blank: Draft::default(),

            capture: Traffic::default(),
            collapsed: Default::default(),
            save_name: String::new(),
            save_group: String::new(),
            folder_index: None,
            folder_name: String::new(),
            folder_error: String::new(),
            removing: 0,
        };
        app.folders = collections::folders_of(&app.saved, folders);
        app.refresh_blank();
        app.tabs[0].draft = app.blank.clone();
        app.capture.proxy.port = app.settings.proxy_port;
        app.filter_saved();
        Ok(app)
    }
    pub fn busy(&self) -> bool {
        self.saving.is_some() || self.env_job.is_some() || self.exporting.is_some()
    }
    pub fn receive(&mut self, ui: &mut Ui<'_>) {
        self.capture.drain();
        self.receive_requests(ui);
        self.receive_run(ui);
        self.receive_saves(ui);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_shortcut_is_blocked_while_saving_a_tab() {
        let mut app =
            Workspace::with_settings(Err(io::Error::other("no storage")), Settings::default())
                .unwrap();
        app.open(Source::New);
        app.saving = Some(Job::start(
            &app.runtime,
            cpui::Waker::new(|| {}),
            std::future::pending(),
        ));
        let mut ctx = cpui::Context::new(crate::ui::light(&app.settings));
        let mut target = cpui::Offscreen::new(1120., 760., 1.).unwrap();
        ctx.input.shortcuts.push(cpui::Shortcut::command('w'));
        ctx.frame(&mut target, &mut app);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.active, 1);
    }
}
