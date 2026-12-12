//! Background MTProto worker.
//!
//! The GUI thread never touches protocol types. It sends [`Command`]s through
//! a channel and drains [`UiEvent`]s once per frame. All network I/O runs on a
//! small Tokio runtime in a dedicated thread.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use grammers_client::message::{InputMessage, InputReactions};
use grammers_client::session::storages::SqliteSession;
use grammers_client::session::types::PeerRef;
use grammers_client::update::Update;
use grammers_client::{Client, SenderPool};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::config::paths::session_path;
use crate::config::Settings;
use crate::features::ad_filter::AdFilter;
use crate::features::auto_reply::AutoReplyEngine;
use crate::features::ghost_mode::{apply_offline_status, GhostMode};
use crate::telegram::auth::{AuthState, LoginFlow, SignInOutcome};
use crate::telegram::models::{ChatSummary, MessageSummary};

/// Instructions sent from the UI to the worker.
pub enum Command {
    RequestCode { phone: String },
    SubmitCode { code: String },
    SubmitPassword { password: String },
    LoadDialogs,
    OpenChat { chat_id: String, limit: usize },
    LoadOlder { chat_id: String, oldest_id: i32, page: usize },
    SendMessage { chat_id: String, text: String, reply_to: Option<i32> },
    EditMessage { chat_id: String, id: i32, text: String },
    DeleteMessage { chat_id: String, id: i32 },
    ForwardMessage { chat_id: String, id: i32, target_id: String },
    React { chat_id: String, id: i32, emoji: String },
    MarkRead { chat_id: String },
    ApplySettings(Box<Settings>),
}

/// Results emitted by the worker for the UI to consume.
pub enum UiEvent {
    Auth(AuthState),
    LoggedIn,
    Dialogs(Vec<ChatSummary>),
    ChatHistory { chat_id: String, messages: Vec<MessageSummary> },
    OlderHistory { chat_id: String, messages: Vec<MessageSummary> },
    NewMessage { chat_id: String, message: MessageSummary },
    MessageEdited { chat_id: String, message: MessageSummary },
    MessagesDeleted { channel_id: Option<i64>, ids: Vec<i32> },
    AutoReplied { chat_id: String, rule: String, text: String },
    GhostApplied(bool),
    Status(String),
    Error(String),
}

struct Shared {
    settings: Mutex<Settings>,
    filter: Mutex<AdFilter>,
    auto_reply: Mutex<AutoReplyEngine>,
    ghost: Mutex<GhostMode>,
}

/// Handle owned by the GUI.
pub struct Worker {
    commands: UnboundedSender<Command>,
    events: std::sync::mpsc::Receiver<UiEvent>,
}

impl Worker {
    pub fn spawn(settings: Settings, ctx: egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = std::sync::mpsc::channel();

        let thread_ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("mtproto".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(err) => {
                        let _ = evt_tx.send(UiEvent::Error(format!("tokio runtime: {err}")));
                        thread_ctx.request_repaint();
                        return;
                    }
                };
                runtime.block_on(run(settings, cmd_rx, evt_tx, thread_ctx));
            });

        Self {
            commands: cmd_tx,
            events: evt_rx,
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn drain(&self) -> Vec<UiEvent> {
        self.events.try_iter().collect()
    }
}

fn emit(tx: &Sender<UiEvent>, ctx: &egui::Context, event: UiEvent) {
    let _ = tx.send(event);
    ctx.request_repaint();
}

async fn run(
    settings: Settings,
    mut commands: UnboundedReceiver<Command>,
    events: Sender<UiEvent>,
    ctx: egui::Context,
) {
    let session = match SqliteSession::open(session_path()).await {
        Ok(session) => session,
        Err(err) => {
            emit(
                &events,
                &ctx,
                UiEvent::Error(format!("cannot open local session: {err}")),
            );
            return;
        }
    };

    let SenderPool {
        runner,
        handle,
        updates,
    } = SenderPool::new(Arc::new(session), settings.api_id);

    tokio::spawn(runner.run());
    let client = Client::new(handle);

    let shared = Arc::new(Shared {
        filter: Mutex::new(AdFilter::new(&settings)),
        auto_reply: Mutex::new(AutoReplyEngine::new(&settings.auto_reply_rules)),
        ghost: Mutex::new(GhostMode::from_settings(&settings)),
        settings: Mutex::new(settings.clone()),
    });

    let mut peers: HashMap<String, PeerRef> = HashMap::new();
    let mut flow = LoginFlow::new(settings.api_hash.clone());
    let mut updates_opt = Some(updates);

    // Keep the account marked offline while ghost mode is active.
    {
        let offline_client = client.clone();
        let offline_shared = shared.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(75));
            loop {
                ticker.tick().await;
                let global = offline_shared
                    .ghost
                    .lock()
                    .map(|ghost| ghost.global)
                    .unwrap_or(false);
                if global {
                    let _ = apply_offline_status(&offline_client, true).await;
                }
            }
        });
    }

    match LoginFlow::is_authorized(&client).await {
        Ok(true) => {
            emit(&events, &ctx, UiEvent::Auth(AuthState::Authorized));
            emit(&events, &ctx, UiEvent::LoggedIn);

            if settings.ghost_mode {
                let _ = apply_offline_status(&client, true).await;
            }
            if let Some(receiver) = updates_opt.take() {
                spawn_updates(
                    client.clone(),
                    receiver,
                    events.clone(),
                    ctx.clone(),
                    shared.clone(),
                );
            }
            refresh_dialogs(&client, &events, &ctx, &mut peers, &shared).await;
        }
        Ok(false) => {
            emit(&events, &ctx, UiEvent::Auth(AuthState::NeedsPhone));
        }
        Err(err) => {
            emit(&events, &ctx, UiEvent::Auth(AuthState::NeedsPhone));
            emit(&events, &ctx, UiEvent::Error(err));
        }
    }

    while let Some(command) = commands.recv().await {
        match command {
            Command::RequestCode { phone } => {
                match flow.request_code(&client, &phone).await {
                    Ok(()) => {
                        if let Ok(mut current) = shared.settings.lock() {
                            current.phone = phone;
                        }
                        emit(&events, &ctx, UiEvent::Auth(AuthState::NeedsCode));
                        emit(&events, &ctx, UiEvent::Status("Login code requested.".into()));
                    }
                    Err(err) => emit(&events, &ctx, UiEvent::Error(err)),
                }
            }
            Command::SubmitCode { code } => match flow.submit_code(&client, &code).await {
                Ok(SignInOutcome::Authorized) => {
                    emit(&events, &ctx, UiEvent::Auth(AuthState::Authorized));
                    emit(&events, &ctx, UiEvent::LoggedIn);
                    if let Some(receiver) = updates_opt.take() {
                        spawn_updates(
                            client.clone(),
                            receiver,
                            events.clone(),
                            ctx.clone(),
                            shared.clone(),
                        );
                    }
                    refresh_dialogs(&client, &events, &ctx, &mut peers, &shared).await;
                }
                Ok(SignInOutcome::PasswordRequired) => {
                    emit(&events, &ctx, UiEvent::Auth(AuthState::NeedsPassword));
                }
                Err(err) => emit(&events, &ctx, UiEvent::Error(err)),
            },
            Command::SubmitPassword { password } => {
                match flow.submit_password(&client, &password).await {
                    Ok(()) => {
                        emit(&events, &ctx, UiEvent::Auth(AuthState::Authorized));
                        emit(&events, &ctx, UiEvent::LoggedIn);
                        if let Some(receiver) = updates_opt.take() {
                            spawn_updates(
                                client.clone(),
                                receiver,
                                events.clone(),
                                ctx.clone(),
                                shared.clone(),
                            );
                        }
                        refresh_dialogs(&client, &events, &ctx, &mut peers, &shared).await;
                    }
                    Err(err) => emit(&events, &ctx, UiEvent::Error(err)),
                }
            }
            Command::LoadDialogs => {
                refresh_dialogs(&client, &events, &ctx, &mut peers, &shared).await;
            }
            Command::OpenChat { chat_id, limit } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    let settings = shared
                        .settings
                        .lock()
                        .map(|s| s.clone())
                        .unwrap_or_default();
                    match load_history(&client, peer, limit.min(200), None, &settings).await {
                        Ok(messages) => emit(
                            &events,
                            &ctx,
                            UiEvent::ChatHistory { chat_id, messages },
                        ),
                        Err(err) => emit(&events, &ctx, UiEvent::Error(err)),
                    }
                }
            }
            Command::LoadOlder {
                chat_id,
                oldest_id,
                page,
            } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    let settings = shared
                        .settings
                        .lock()
                        .map(|s| s.clone())
                        .unwrap_or_default();
                    match load_history(&client, peer, page.min(100), Some(oldest_id), &settings).await {
                        Ok(messages) => emit(
                            &events,
                            &ctx,
                            UiEvent::OlderHistory { chat_id, messages },
                        ),
                        Err(err) => emit(&events, &ctx, UiEvent::Error(err)),
                    }
                }
            }
            Command::SendMessage {
                chat_id,
                text,
                reply_to,
            } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    let mut input = InputMessage::new().text(text);
                    if let Some(id) = reply_to {
                        input = input.reply_to(Some(id));
                    }
                    match client.send_message(peer, input).await {
                        Ok(message) => {
                            let summary = {
                                let filter = shared.filter.lock().unwrap_or_else(|e| e.into_inner());
                                MessageSummary::from_message(&message, &filter)
                            };
                            emit(
                                &events,
                                &ctx,
                                UiEvent::NewMessage {
                                    chat_id,
                                    message: summary,
                                },
                            );
                        }
                        Err(err) => {
                            emit(&events, &ctx, UiEvent::Error(format!("send failed: {err:?}")))
                        }
                    }
                }
            }
            Command::EditMessage { chat_id, id, text } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    let input = InputMessage::new().text(text);
                    match client.edit_message(peer, id, input).await {
                        Ok(()) => emit(&events, &ctx, UiEvent::Status("Message edited.".into())),
                        Err(err) => {
                            emit(&events, &ctx, UiEvent::Error(format!("edit failed: {err:?}")))
                        }
                    }
                }
            }
            Command::DeleteMessage { chat_id, id } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    match client.delete_messages(peer, &[id]).await {
                        Ok(_) => emit(&events, &ctx, UiEvent::Status("Message deleted.".into())),
                        Err(err) => {
                            emit(&events, &ctx, UiEvent::Error(format!("delete failed: {err:?}")))
                        }
                    }
                }
            }
            Command::ForwardMessage {
                chat_id,
                id,
                target_id,
            } => {
                if let (Some(source), Some(target)) =
                    (peers.get(&chat_id).copied(), peers.get(&target_id).copied())
                {
                    match client.forward_messages(target, &[id], source).await {
                        Ok(_) => emit(&events, &ctx, UiEvent::Status("Message forwarded.".into())),
                        Err(err) => emit(
                            &events,
                            &ctx,
                            UiEvent::Error(format!("forward failed: {err:?}")),
                        ),
                    }
                } else {
                    emit(&events, &ctx, UiEvent::Error("Unknown forward target.".into()));
                }
            }
            Command::React { chat_id, id, emoji } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    match client
                        .send_reactions(peer, id, InputReactions::emoticon(emoji.as_str()))
                        .await
                    {
                        Ok(()) => emit(&events, &ctx, UiEvent::Status("Reaction sent.".into())),
                        Err(err) => emit(
                            &events,
                            &ctx,
                            UiEvent::Error(format!("reaction failed: {err:?}")),
                        ),
                    }
                }
            }
            Command::MarkRead { chat_id } => {
                if let Some(peer) = peers.get(&chat_id).copied() {
                    match client.mark_as_read(peer).await {
                        Ok(()) => {
                            emit(&events, &ctx, UiEvent::Status("Chat marked as read.".into()))
                        }
                        Err(err) => {
                            emit(&events, &ctx, UiEvent::Error(format!("mark read: {err:?}")))
                        }
                    }
                }
            }
            Command::ApplySettings(new_settings) => {
                let settings = *new_settings;
                if let Ok(mut current) = shared.settings.lock() {
                    *current = settings.clone();
                }
                if let Ok(mut filter) = shared.filter.lock() {
                    filter.reload(&settings);
                }
                if let Ok(mut engine) = shared.auto_reply.lock() {
                    engine.reload(&settings.auto_reply_rules);
                }
                if let Ok(mut ghost) = shared.ghost.lock() {
                    *ghost = GhostMode::from_settings(&settings);
                }
                let _ = apply_offline_status(&client, settings.ghost_mode).await;
                emit(&events, &ctx, UiEvent::GhostApplied(settings.ghost_mode));
            }
        }
    }
}

fn spawn_updates(
    client: Client,
    receiver: tokio::sync::mpsc::Receiver<grammers_client::session::updates::UpdatesLike>,
    events: Sender<UiEvent>,
    ctx: egui::Context,
    shared: Arc<Shared>,
) {
    tokio::spawn(async move {
        let configuration = grammers_client::sender::UpdatesConfiguration::default();
        let mut stream = match client.stream_updates(receiver, configuration).await {
            Ok(stream) => stream,
            Err(err) => {
                emit(&events, &ctx, UiEvent::Error(format!("updates: {err}")));
                return;
            }
        };

        loop {
            let update = match stream.next().await {
                Ok(update) => update,
                Err(err) => {
                    emit(&events, &ctx, UiEvent::Error(format!("updates stopped: {err:?}")));
                    break;
                }
            };

            match update {
                Update::NewMessage(message) => {
                    let chat_id = message.peer_id().to_string();
                    let summary = {
                        let filter = shared.filter.lock().unwrap_or_else(|e| e.into_inner());
                        MessageSummary::from_message(&message, &filter)
                    };
                    if summary.hidden {
                        continue;
                    }
                    emit(
                        &events,
                        &ctx,
                        UiEvent::NewMessage {
                            chat_id: chat_id.clone(),
                            message: summary,
                        },
                    );

                    maybe_auto_reply(&client, &events, &ctx, &shared, &message, &chat_id).await;
                }
                Update::MessageEdited(message) => {
                    let chat_id = message.peer_id().to_string();
                    let summary = {
                        let filter = shared.filter.lock().unwrap_or_else(|e| e.into_inner());
                        MessageSummary::from_message(&message, &filter)
                    };
                    emit(&events, &ctx, UiEvent::MessageEdited { chat_id, message: summary });
                }
                Update::MessageDeleted(deletion) => {
                    let channel_id = deletion.channel_id();
                    let ids = deletion.messages().to_vec();
                    emit(
                        &events,
                        &ctx,
                        UiEvent::MessagesDeleted { channel_id, ids },
                    );
                }
                _ => {}
            }
        }
    });
}

async fn maybe_auto_reply(
    client: &Client,
    events: &Sender<UiEvent>,
    ctx: &egui::Context,
    shared: &Arc<Shared>,
    message: &grammers_client::message::Message,
    chat_id: &str,
) {
    if message.outgoing() {
        return;
    }
    let enabled = shared
        .settings
        .lock()
        .map(|settings| settings.auto_reply_enabled)
        .unwrap_or(false);
    if !enabled {
        return;
    }

    let reply = {
        let mut engine = shared.auto_reply.lock().unwrap_or_else(|e| e.into_inner());
        engine.reply_for(chat_id, message.text())
    };
    let Some((rule, text)) = reply else {
        return;
    };

    let peer = match message.peer_ref().await {
        Ok(Some(peer)) => peer,
        _ => return,
    };

    match client
        .send_message(peer, InputMessage::new().text(text.clone()))
        .await
    {
        Ok(sent) => {
            emit(
                events,
                ctx,
                UiEvent::AutoReplied {
                    chat_id: chat_id.to_string(),
                    rule,
                    text,
                },
            );
            let summary = {
                let filter = shared.filter.lock().unwrap_or_else(|e| e.into_inner());
                MessageSummary::from_message(&sent, &filter)
            };
            emit(
                events,
                ctx,
                UiEvent::NewMessage {
                    chat_id: chat_id.to_string(),
                    message: summary,
                },
            );
        }
        Err(err) => emit(
            events,
            ctx,
            UiEvent::Error(format!("auto-reply failed: {err:?}")),
        ),
    }
}

async fn refresh_dialogs(
    client: &Client,
    events: &Sender<UiEvent>,
    ctx: &egui::Context,
    peers: &mut HashMap<String, PeerRef>,
    shared: &Arc<Shared>,
) {
    let mut dialogs = client.iter_dialogs();
    let mut summaries = Vec::new();
    let mut count = 0usize;

    loop {
        match dialogs.next().await {
            Ok(Some(dialog)) => {
                count += 1;
                let id = dialog.peer_id().to_string();
                peers.insert(id, dialog.peer_ref());
                let summary = {
                    let filter = shared.filter.lock().unwrap_or_else(|e| e.into_inner());
                    ChatSummary::from_dialog(&dialog, &filter)
                };
                summaries.push(summary);
                // Keep memory bounded even for accounts with huge chat lists.
                if count >= 400 {
                    break;
                }
            }
            Ok(None) => break,
            Err(err) => {
                emit(events, ctx, UiEvent::Error(format!("dialogs: {err:?}")));
                break;
            }
        }
    }

    summaries.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.last_secs.cmp(&a.last_secs))
    });

    emit(events, ctx, UiEvent::Dialogs(summaries));
}

async fn load_history(
    client: &Client,
    peer: PeerRef,
    limit: usize,
    older_than: Option<i32>,
    settings: &Settings,
) -> Result<Vec<MessageSummary>, String> {
    let mut iter = client.iter_messages(peer).limit(limit);
    if let Some(offset) = older_than {
        iter = iter.offset_id(offset);
    }

    let filter = AdFilter::new(settings);
    let mut messages = Vec::new();
    loop {
        match iter.next().await {
            Ok(Some(message)) => {
                let summary = MessageSummary::from_message(&message, &filter);
                // Ad / keyword filtering happens at the render layer: hide
                // matches, never silently alter stored history.
                if !summary.hidden {
                    messages.push(summary);
                }
            }
            Ok(None) => break,
            Err(err) => return Err(format!("history: {err:?}")),
        }
    }
    messages.reverse();
    Ok(messages)
}
