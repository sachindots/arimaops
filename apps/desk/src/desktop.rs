use crate::{
    bridge::{self, Client, Native, Terminal},
    common::*,
    terminal,
};
use gtk::{gdk, gio, glib, prelude::*, Orientation, ResponseType as R};
use javascriptcore::ValueExt;
use std::{cell::RefCell, rc::Rc, sync::mpsc};
use webkit2gtk::{
    NavigationPolicyDecision, NavigationPolicyDecisionExt, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType as Policy, URIRequestExt, UserContentManager, UserContentManagerExt,
    WebContext, WebView, WebViewExt,
};
fn policy(web: &WebView, allowed: impl Fn(&str) -> bool + 'static) {
    web.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    web.connect_decide_policy(move |_, decision, kind| {
        if kind == Policy::Response {
            return false;
        }
        let uri = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
            .and_then(|a| a.request())
            .and_then(|r| r.uri())
            .unwrap_or_default();
        if kind == Policy::NavigationAction && allowed(&uri) {
            return false;
        }
        decision.ignore();
        true
    });
}
pub(super) fn dialog(win: &gtk::Window, q: &V) -> V {
    let title = s(&q["title"]);
    let button = s(&q["button"]);
    if q["input"].is_string() {
        let name = s(&q["filename"]);
        let picker = gtk::FileChooserNative::new(
            Some(title),
            Some(win),
            if name.is_empty() {
                gtk::FileChooserAction::SelectFolder
            } else {
                gtk::FileChooserAction::Save
            },
            Some(button),
            Some("Cancel"),
        );
        picker.set_local_only(true);
        if !name.is_empty() {
            picker.set_current_name(name)
        }
        let ok = picker.run() == R::Accept;
        return json!({"ok":ok,"value":picker.filename()});
    }
    let d = gtk::Dialog::with_buttons(
        Some(title),
        Some(win),
        gtk::DialogFlags::MODAL,
        &[("Cancel", R::Cancel), (button, R::Accept)],
    );
    d.set_default_size(700, 430);
    let text = gtk::TextView::new();
    text.set_editable(false);
    text.set_wrap_mode(gtk::WrapMode::WordChar);
    text.set_left_margin(14);
    text.set_right_margin(14);
    text.buffer().unwrap().set_text(s(&q["detail"]));
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.add(&text);
    d.content_area().pack_start(&scroll, true, true, 10);
    d.show_all();
    let ok = d.run() == R::Accept;
    d.close();
    json!({"ok":ok})
}
#[derive(Clone)]
struct Dock {
    shell: gtk::Box,
    tabs: gtk::Box,
    stack: gtk::Stack,
    entries: Rc<RefCell<Vec<(String, String, String)>>>,
    client: Client,
}
impl Dock {
    fn new(client: Client) -> Self {
        let shell = gtk::Box::new(Orientation::Vertical, 3);
        let tabs = gtk::Box::new(Orientation::Horizontal, 5);
        let stack = gtk::Stack::new();
        shell.pack_start(&tabs, false, false, 0);
        shell.pack_start(&stack, true, true, 0);
        shell.set_size_request(-1, 190);
        Self {
            shell,
            tabs,
            stack,
            client,
            entries: Rc::default(),
        }
    }
    fn show(&self, id: &str) {
        let Some(w) = self.stack.child_by_name(id) else {
            return;
        };
        let entries = self.entries.borrow();
        let Some((_, k, _)) = entries.iter().find(|x| x.0 == id) else {
            return;
        };
        for child in self.tabs.children() {
            self.tabs.remove(&child)
        }
        for (tab, key, title) in entries.iter().filter(|x| x.1 == *k) {
            let button = gtk::Button::with_label(title);
            let dock = self.clone();
            let tab = tab.clone();
            button.connect_clicked(move |_| dock.show(&tab));
            self.tabs.pack_start(&button, false, false, 0);
            let _ = key;
        }
        let add = gtk::Button::with_label("+ Shell");
        let client = self.client.clone();
        let k = k.clone();
        add.connect_clicked(move |_| {
            let k = k.clone();
            client.queue(move |d| d.new_shell(&k))
        });
        self.tabs.pack_start(&add, false, false, 0);
        let hide = gtk::Button::with_label("Hide");
        let shell = self.shell.clone();
        hide.connect_clicked(move |_| shell.hide());
        self.tabs.pack_end(&hide, false, false, 0);
        self.shell.show_all();
        self.stack.set_visible_child(&w);
        w.grab_focus();
    }
    fn open(&self, win: &gtk::Window, t: Terminal) -> Result<()> {
        let w = terminal::open(&t)?;
        if t.auth {
            let d = gtk::Dialog::with_buttons(
                Some(&t.title),
                Some(win),
                gtk::DialogFlags::MODAL,
                &[("Close", R::Close)],
            );
            d.set_default_size(790, 510);
            let note=gtk::Label::new(Some("Complete sign-in here. Use Ctrl+Shift+V to paste. For Claude usage enter /usage, then /exit."));
            d.content_area().pack_start(&note, false, false, 12);
            d.content_area().pack_start(&w, true, true, 0);
            let weak = d.downgrade();
            w.connect_local("child-exited", false, move |args| {
                if let Some(d) = weak.upgrade() {
                    if args[1].get::<i32>() == Ok(0) && t.argv.len() > 1 && t.argv[1] != "usage" {
                        d.response(R::Ok)
                    } else {
                        note.set_text("Command finished. Check the output, then close.")
                    }
                }
                None
            });
            d.show_all();
            w.grab_focus();
            d.run();
            d.close();
            return Ok(());
        }
        self.entries
            .borrow_mut()
            .push((t.id.clone(), t.key.clone(), t.title));
        self.stack.add_named(&w, &t.id);
        let dock = self.clone();
        let id = t.id.clone();
        w.connect_local("child-exited", false, move |_| {
            if let Some(w) = dock.stack.child_by_name(&id) {
                let active = dock.stack.visible_child() == Some(w.clone());
                dock.stack.remove(&w);
                dock.entries.borrow_mut().retain(|x| x.0 != id);
                dock.client.ended(id.clone());
                if active && dock.shell.is_visible() {
                    let next = dock
                        .entries
                        .borrow()
                        .iter()
                        .rev()
                        .find(|x| x.1 == t.key)
                        .cloned();
                    if let Some((tab, _, _)) = next {
                        dock.show(&tab)
                    } else {
                        dock.shell.hide()
                    }
                }
            }
            None
        });
        self.show(&t.id);
        Ok(())
    }
    fn handle(&self, win: &gtk::Window, request: Native) -> Result<V> {
        match request {
            Native::Dialog(q) => return Ok(dialog(win, &q)),
            Native::Terminal(t) => self.open(win, t)?,
            Native::Hide => self.shell.hide(),
            Native::Show(id) => self.show(&id),
            Native::Preview(url) => {
                preview(Some(win), &url, bridge::preview);
            }
            Native::Page { root, path, .. } => {
                let (url, root) = page_urls(&root, &path)?;
                preview(Some(win), &url, move |u| u.starts_with(&root));
            }
        }
        Ok(V::Null)
    }
}
/// The file URL of a task page and the folder URL its links may stay inside.
pub(super) fn page_urls(root: &Path, path: &Path) -> Result<(String, String)> {
    let bad = |_| anyhow!("This file can't be previewed.");
    Ok((
        url::Url::from_file_path(path).map_err(bad)?.into(),
        url::Url::from_directory_path(root).map_err(bad)?.into(),
    ))
}
/// A separate window with its own empty browser storage; navigation stays where `allowed` says.
pub(super) fn preview(
    parent: Option<&gtk::Window>,
    url: &str,
    allowed: impl Fn(&str) -> bool + 'static,
) -> (gtk::Window, WebView) {
    let w = gtk::Window::new(gtk::WindowType::Toplevel);
    w.set_default_size(1024, 720);
    w.set_title("ArimaOps · Preview");
    w.set_transient_for(parent);
    w.set_destroy_with_parent(true);
    let view = WebView::with_context(&WebContext::new_ephemeral());
    policy(&view, allowed);
    w.add(&view);
    view.load_uri(url);
    w.show_all();
    (w, view)
}
pub(super) fn evaluate(web: &WebView, v: &V) {
    web.evaluate_javascript(
        &format!("window.arimaEvent?.({v})"),
        None,
        None,
        None::<&gio::Cancellable>,
        |_| {},
    );
}
pub fn run(state: &Path, roots: &[PathBuf], dot: bool, phone: &'static str) -> Result<()> {
    glib::set_prgname(Some("arimaops-desk"));
    glib::set_application_name("ArimaOps");
    gtk::init().map_err(|_| anyhow!("Open ArimaOps from your Ubuntu desktop session."))?;
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true)
    }
    let raised = Stop::default();
    signal_hook::flag::register(libc::SIGUSR2, raised.clone())?;
    let Some(_guard) = crate::lock(state, Some(dot))? else {
        return Ok(());
    };
    let (events, rx) = mpsc::channel();
    let (native, dialogs) = mpsc::channel();
    let client = bridge::start(
        state,
        roots,
        Arc::new(move |v| {
            let _ = events.send(v);
        }),
        Arc::new(move |request| {
            let (tx, rx) = mpsc::channel();
            native
                .send((request, tx))
                .map_err(|_| anyhow!("Window closed."))?;
            rx.recv().context("Window closed.")?
        }),
        dot,
        phone,
    )?;
    let mut seed = client.seed()?;
    seed["screenTools"] = crate::screen::capabilities();
    seed["extensions"] = crate::extensions::snapshot();
    seed["avatar"] = crate::extensions::load_avatar();
    let studio = crate::desktop_screen::Studio::default();
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("ArimaOps");
    win.set_icon_name(Some("arimaops-desk"));
    win.set_decorated(false);
    win.set_resizable(true);
    win.set_default_size(1400, 900);
    let manager = UserContentManager::new();
    ensure!(
        manager.register_script_message_handler("desk"),
        "Unable to register the desktop bridge."
    );
    let web = WebView::builder()
        .web_context(&WebContext::new_ephemeral())
        .user_content_manager(&manager)
        .build();
    let desk = client.clone();
    let native_screen = studio.clone();
    let window = win.downgrade();
    let view = web.downgrade();
    manager.connect_script_message_received(Some("desk"), move |_, result| {
        if let Some(value) = result.js_value() {
            if let Ok(q) = serde_json::from_str::<V>(&value.to_str()) {
                if q["type"] == "studio" {
                    if let (Some(w), Some(v)) = (window.upgrade(), view.upgrade()) {
                        native_screen.packet(&w, &v, &q);
                    }
                } else if q["type"] == "window" {
                    if let Some(w) = window.upgrade() {
                        match s(&q["op"]) {
                            "minimize" => w.iconify(),
                            "maximize" => {
                                if w.is_maximized() {
                                    w.unmaximize();
                                } else {
                                    w.maximize();
                                }
                            }
                            "close" => gtk::main_quit(),
                            "drag" => {
                                let pos = gdk::Display::default()
                                    .and_then(|d| d.default_seat())
                                    .and_then(|seat| seat.pointer())
                                    .map(|p| p.position());
                                if let Some((_, x, y)) = pos {
                                    w.begin_move_drag(1, x, y, gtk::current_event_time());
                                }
                            }
                            _ => {}
                        }
                    }
                } else if q["type"] == "extensions" {
                    if let Some(v) = view.upgrade() {
                        match crate::extensions::handle(&q) {
                            Ok(ext) => evaluate(&v, &json!({"type":"extensions","extensions":ext})),
                            Err(e) => {
                                evaluate(&v, &json!({"type":"extensions","error":e.to_string()}))
                            }
                        }
                    }
                } else {
                    desk.packet(q)
                }
            }
        }
    });
    let state_view = web.downgrade();
    win.connect_window_state_event(move |_, e| {
        if let Some(v) = state_view.upgrade() {
            let maxed = e.new_window_state().contains(gdk::WindowState::MAXIMIZED);
            evaluate(&v, &json!({"type":"window","maximized":maxed}));
        }
        glib::Propagation::Proceed
    });
    let crash = studio.clone();
    web.connect_web_process_terminated(move |_, _| {
        crash.stop();
    });
    policy(&web, |u| u == "about:blank");
    let pane = gtk::Paned::new(Orientation::Vertical);
    pane.pack1(&web, true, false);
    let dock = Dock::new(client.clone());
    pane.pack2(&dock.shell, false, false);
    win.add(&pane);
    let desk = client.clone();
    let focus = studio.clone();
    win.connect_focus_out_event(move |_, _| {
        focus.blur();
        desk.blur();
        glib::Propagation::Proceed
    });
    let view = web.clone();
    win.connect_key_press_event(move |_, e| {
        if e.state().contains(gdk::ModifierType::CONTROL_MASK)
            && e.keyval() == gdk::keys::constants::space
            && !view.has_focus()
        {
            view.grab_focus();
            evaluate(&view, &json!({"type":"dot"}));
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.connect_delete_event(|_, _| {
        gtk::main_quit();
        glib::Propagation::Stop
    });
    win.show_all();
    dock.shell.hide();
    web.load_html(&bridge::html(&seed), None);
    web.grab_focus();
    let wanted = state.join("open-dot");
    let stopping = crate::signals()?;
    let mut projects = seed["projects"].clone();
    let mut working = HashSet::new();
    let timer = glib::timeout_add_local(Duration::from_millis(20), move || {
        if stopping.load(Ordering::Relaxed) {
            gtk::main_quit();
            return glib::ControlFlow::Continue;
        }
        if raised.swap(false, Ordering::AcqRel) {
            win.present();
            if fs::remove_file(&wanted).is_ok() {
                web.grab_focus();
                evaluate(&web, &json!({"type":"dot"}))
            }
        }
        for v in rx.try_iter().take(64) {
            if v["projects"].is_array() {
                projects = v["projects"].clone();
            }
            if v["type"] == "run" {
                let run = &v["run"];
                let id = s(&run["id"]);
                if run["state"] == "working" {
                    working.insert(id.to_owned());
                } else if working.remove(id) && !win.is_active() {
                    notify(run, &projects);
                }
            }
            evaluate(&web, &v)
        }
        for (request, tx) in dialogs.try_iter() {
            let _ = tx.send(dock.handle(&win, request));
        }
        glib::ControlFlow::Continue
    });
    gtk::main();
    studio.stop();
    timer.remove();
    client.close();
    Ok(())
}

fn notify(run: &V, projects: &V) {
    let label = match s(&run["state"]) {
        "review" => "Ready for review",
        "answered" => "Finished",
        "failed" => "Stopped with a problem",
        _ => return,
    };
    let Some(project) = list(projects).iter().find(|p| p["id"] == run["project"]) else {
        return;
    };
    let title = s(&project["name"]).to_owned();
    thread::spawn(move || {
        let _ = crate::process::capture(
            Command::new("notify-send").args(["--app-name=ArimaOps", "--", &title, label]),
            &[],
            5,
            16384,
        );
    });
}
