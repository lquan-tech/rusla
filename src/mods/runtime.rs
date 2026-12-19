//! A dedicated, bounded interpreter. No storage, session, network, or outbox handles enter it.

use super::{Permission, Plugin, MAX_DRAFT};
use rhai::packages::{BasicStringPackage, LogicPackage, Package};
use rhai::{Dynamic, Engine, Map, Scope, AST};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub enum Event {
    Message { chat: String, text: String },
    Command { id: String, args: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    Notice {
        id: String,
        chat: String,
        text: String,
    },
    Draft {
        id: String,
        text: String,
    },
    Error {
        id: String,
        reason: String,
        disabled: bool,
        command: bool,
    },
}

struct Runner {
    id: String,
    engine: Engine,
    ast: AST,
    receives_messages: bool,
    accepts_command: bool,
    notice: Rc<RefCell<Option<String>>>,
    start: Rc<Cell<Instant>>,
    failures: usize,
}

impl Runner {
    fn compile(plugin: &Plugin) -> Result<Self, String> {
        plugin.check_fields()?;
        let mut engine = Engine::new_raw();
        BasicStringPackage::new().register_into_engine(&mut engine);
        LogicPackage::new().register_into_engine(&mut engine);
        let start = Rc::new(Cell::new(Instant::now()));
        let clock = start.clone();
        engine
            .set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new())
            .disable_symbol("import")
            .disable_symbol("eval")
            .disable_symbol("print")
            .disable_symbol("debug")
            .set_allow_anonymous_fn(false)
            .set_optimization_level(rhai::OptimizationLevel::None)
            .set_max_operations(12_000)
            .set_max_expr_depths(32, 16)
            .set_max_call_levels(12)
            .set_max_variables(48)
            .set_max_functions(16)
            .set_max_array_size(64)
            .set_max_map_size(32)
            .set_max_string_size(16 * 1024)
            .on_progress(move |_| {
                (clock.get().elapsed() > Duration::from_millis(40)).then_some(Dynamic::UNIT)
            });
        engine.register_fn("contains", |s: &str, part: &str| s.contains(part));
        engine.register_fn("starts_with", |s: &str, part: &str| s.starts_with(part));
        engine.register_fn("ends_with", |s: &str, part: &str| s.ends_with(part));
        engine.register_fn("to_lower", |s: &str| s.to_lowercase());
        engine.register_fn("to_upper", |s: &str| s.to_uppercase());
        engine.register_fn("trim", |s: &str| s.trim().to_owned());
        engine.register_fn("len", |s: &str| s.chars().count() as i64);
        let notice = Rc::new(RefCell::new(None));
        if plugin.permissions.contains(&Permission::Notify) {
            let slot = notice.clone();
            engine.register_fn("notify", move |title: &str, body: &str| {
                let message = format!("{}: {}", title.trim(), body.trim());
                *slot.borrow_mut() = Some(
                    message
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(180)
                        .collect(),
                );
            });
        }
        let mut ast = engine.compile(&plugin.code).map_err(|err| {
            format!(
                "Lỗi cú pháp Rhai ở dòng {}.",
                err.position().line().unwrap_or(1)
            )
        })?;
        ast.clear_statements();
        let receives_messages = plugin.permissions.contains(&Permission::Messages);
        let accepts_command = plugin.permissions.contains(&Permission::Composer);
        for (name, required) in [
            ("on_message", receives_messages),
            ("on_command", accepts_command),
        ] {
            let mut callbacks = ast.iter_functions().filter(|f| f.name == name);
            let arity = callbacks.next().map(|f| f.params.len());
            if arity != required.then_some(1) || callbacks.next().is_some() {
                return Err(format!(
                    "Kiểm tra quyền và hàm {name} với đúng một tham số."
                ));
            }
        }
        Ok(Self {
            id: plugin.id.clone(),
            engine,
            ast,
            receives_messages,
            accepts_command,
            notice,
            start,
            failures: 0,
        })
    }

    fn call(&self, event: &Event) -> Result<Option<Output>, String> {
        let mut scope = Scope::new();
        self.start.set(Instant::now());
        self.notice.take();
        let explain = |err: Box<rhai::EvalAltResult>| {
            format!(
                "Không chạy được dòng {}. Kiểm tra hàm, kiểu dữ liệu và giới hạn thực thi.",
                err.position().line().unwrap_or(1)
            )
        };
        match event {
            Event::Message { chat, text } => {
                let mut message = Map::new();
                message.insert(
                    "text".into(),
                    text.chars().take(4096).collect::<String>().into(),
                );
                let _: Dynamic = self
                    .engine
                    .call_fn(&mut scope, &self.ast, "on_message", (message,))
                    .map_err(explain)?;
                Ok(self.notice.take().map(|text| Output::Notice {
                    id: self.id.clone(),
                    chat: chat.clone(),
                    text,
                }))
            }
            Event::Command { args, .. } => {
                if args.len() > MAX_DRAFT {
                    return Err("Tham số quá dài.".into());
                }
                let text: String = self
                    .engine
                    .call_fn(&mut scope, &self.ast, "on_command", (args.clone(),))
                    .map_err(explain)?;
                if text.trim().is_empty()
                    || text.len() > MAX_DRAFT
                    || text.trim_start().starts_with('/')
                {
                    return Err(
                        "Lệnh cần trả về văn bản từ 1 đến 4096 byte, không bắt đầu bằng /.".into(),
                    );
                }
                Ok(Some(Output::Draft {
                    id: self.id.clone(),
                    text,
                }))
            }
        }
    }

    fn handle(&mut self, event: &Event) -> Option<Output> {
        let command = match event {
            Event::Message { .. } if self.receives_messages => false,
            Event::Command { id, .. } if self.accepts_command && id == &self.id => true,
            _ => return None,
        };
        if self.failures >= 3 {
            return None;
        }
        match self.call(event) {
            Ok(output) => {
                self.failures = 0;
                output
            }
            Err(reason) => {
                self.failures += 1;
                Some(Output::Error {
                    id: self.id.clone(),
                    reason,
                    disabled: self.failures >= 3,
                    command,
                })
            }
        }
    }
}

pub(super) fn validate_code(plugin: &Plugin) -> Result<(), String> {
    Runner::compile(plugin).map(|_| ())
}

/// Preview uses only the supplied sample, with the same limits as live callbacks.
pub fn preview(plugin: &Plugin, sample: &str) -> Result<String, String> {
    let runner = Runner::compile(plugin)?;
    let mut lines = Vec::new();
    if runner.accepts_command {
        if let Some(Output::Draft { text, .. }) = runner.call(&Event::Command {
            id: plugin.id.clone(),
            args: sample.to_owned(),
        })? {
            lines.push(format!("Bản nháp: {text}"));
        }
    }
    if runner.receives_messages {
        let result = runner.call(&Event::Message {
            chat: String::new(),
            text: sample.to_owned(),
        })?;
        lines.push(match result {
            Some(Output::Notice { text, .. }) => format!("Thông báo: {text}"),
            _ => "Không có thông báo với dữ liệu mẫu này.".into(),
        });
    }
    Ok(lines.join("\n"))
}

/// Dropping this handle discards queued work and all late replies, including across accounts.
pub struct Runtime {
    requests: SyncSender<Event>,
    replies: Receiver<Output>,
    cancelled: Arc<AtomicBool>,
}

impl Runtime {
    pub fn start(plugins: Vec<Plugin>, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (requests, inbox) = sync_channel::<Event>(32);
        let (outbox, replies) = sync_channel(32);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        std::thread::Builder::new()
            .name("rusla-mods".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                let send = |reply| {
                    let delivered = outbox.send(reply).is_ok();
                    wake();
                    delivered
                };
                let mut runners = Vec::new();
                for plugin in plugins.into_iter().take(super::MAX_PLUGINS) {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match Runner::compile(&plugin) {
                        Ok(runner) => runners.push(runner),
                        Err(reason) => {
                            send(Output::Error {
                                id: plugin.id,
                                reason,
                                disabled: true,
                                command: false,
                            });
                        }
                    }
                }
                while let Ok(event) = inbox.recv() {
                    for runner in &mut runners {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Some(output) = runner.handle(&event) {
                            if !send(output) {
                                return;
                            }
                        }
                    }
                }
            })
            .map_err(|_| "Không khởi động được trình chạy plugin.")?;
        Ok(Self {
            requests,
            replies,
            cancelled,
        })
    }

    pub fn submit(&self, event: Event) -> bool {
        self.requests.try_send(event).is_ok()
    }

    pub fn try_next(&self) -> Result<Output, TryRecvError> {
        self.replies.try_recv()
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
