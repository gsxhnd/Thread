use super::{Exchange, View, Workspace, job::Job};
use cpui::{Ui, Waker};
use std::sync::Arc;
use zerda_core::model::{Draft, Field};

#[derive(Default)]
pub struct Runner {
    pub rows: Vec<Case>,
    pub stop_on_failure: bool,
    pub environment: String,
    pub current: Option<usize>,
    vars: Arc<[Field]>,
    task: Option<Job<Exchange>>,
}

pub struct Case {
    pub draft: Arc<Draft>,
    pub selected: bool,
    pub result: Option<Summary>,
}

pub struct Summary {
    pub passed: bool,
    pub status: String,
    pub history: Option<usize>,
}

impl Runner {
    pub fn running(&self) -> bool {
        self.current.is_some()
    }

    pub fn stop(&mut self) {
        self.task = None;
        self.current = None;
        self.vars = Arc::default();
    }

    pub(super) fn update_history(&mut self, limit: usize) {
        for result in self.rows.iter_mut().filter_map(|r| r.result.as_mut()) {
            result.history = result.history.map(|i| i + 1).filter(|&i| i < limit);
        }
    }
}

impl Workspace {
    pub fn show_runner(&mut self) {
        self.view = View::Runner;
        self.settle_folders();
        let saved = self
            .folders
            .iter()
            .flat_map(|folder| self.saved.iter().filter(|d| d.group == *folder))
            .filter(|d| !d.protocol.live() && !d.subscription());
        if self.runner.running()
            || saved.clone().map(Arc::as_ptr).eq(self
                .runner
                .rows
                .iter()
                .map(|r| Arc::as_ptr(&r.draft)))
        {
            return;
        }
        self.runner.rows = saved
            .map(|d| Case {
                draft: d.clone(),
                selected: true,
                result: None,
            })
            .collect();
        self.runner.environment.clear();
    }

    pub fn start_run(&mut self, waker: Waker) {
        if self.busy() || self.runner.running() {
            return;
        }
        let env = &self.environments[self.environment];
        self.runner.environment.clone_from(&env.name);
        self.runner.vars = env.vars.clone().into();
        for row in &mut self.runner.rows {
            row.result = None;
        }
        self.run_next(0, waker);
    }

    fn run_next(&mut self, from: usize, waker: Waker) {
        let runner = &mut self.runner;
        let Some((i, row)) = runner
            .rows
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, row)| row.selected)
        else {
            runner.stop();
            return;
        };
        let client = self.client.clone();
        let draft = row.draft.clone();
        let vars = runner.vars.clone();
        runner.current = Some(i);
        runner.task = Some(Job::start(&self.runtime, waker, async move {
            let result = zerda_net::http::send(&client, &draft, &vars).await;
            Exchange {
                draft: (*draft).clone(),
                result,
            }
        }));
    }

    pub(super) fn receive_run(&mut self, ui: &mut Ui<'_>) {
        let Some(index) = self.runner.current else {
            return;
        };
        let Some(exchange) = Job::take(&mut self.runner.task) else {
            return;
        };
        let exchange = exchange.unwrap_or_else(|e| Exchange {
            draft: (*self.runner.rows[index].draft).clone(),
            result: Err(e),
        });
        let passed = exchange.result.as_ref().is_ok_and(|r| r.passed());
        let status = exchange.result.as_ref().map_or_else(
            |_| "请求失败".into(),
            |r| format!("{} · {} ms", r.status.as_u16(), r.elapsed.as_millis()),
        );
        self.push_history(exchange);
        self.runner.rows[index].result = Some(Summary {
            passed,
            status,
            history: Some(0),
        });
        if !passed && self.runner.stop_on_failure {
            self.runner.stop();
            ui.toast("出现失败，已停止集合测试").warning();
        } else {
            self.run_next(index + 1, ui.waker());
            if !self.runner.running() {
                ui.toast("集合测试已完成");
            }
        }
    }
}
