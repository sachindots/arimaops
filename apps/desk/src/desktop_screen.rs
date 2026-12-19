//! Session control stays outside WebKit. The page cannot approve high-risk inputs.
use crate::{
    common::*,
    desktop::{dialog, evaluate},
    screen,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use gtk::{gdk_pixbuf::Pixbuf, glib, prelude::*, Orientation, ResponseType as R};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc,
};
use webkit2gtk::WebView;

struct Target {
    frame: Pixbuf,
    x: f64,
    y: f64,
}
impl Target {
    fn parse(v: &V) -> Option<Self> {
        let data = STANDARD.decode(s(&v["jpeg"])).ok()?;
        let frame = Pixbuf::from_read(std::io::Cursor::new(data)).ok()?;
        let x = v["x"].as_f64()? / 1000.;
        let y = v["y"].as_f64()? / 1000.;
        if !(0.0..=1.).contains(&x) || !(0.0..=1.).contains(&y) {
            return None;
        }
        Some(Self { frame, x, y })
    }
    fn paint(&self, canvas: &gtk::DrawingArea, c: &gtk::cairo::Context) {
        let (w, h) = (
            canvas.allocated_width() as f64,
            canvas.allocated_height() as f64,
        );
        let (iw, ih) = (self.frame.width() as f64, self.frame.height() as f64);
        let scale = (w / iw).min(h / ih);
        c.translate((w - iw * scale) / 2., (h - ih * scale) / 2.);
        c.scale(scale, scale);
        c.set_source_pixbuf(&self.frame, 0., 0.);
        let _ = c.paint();
        c.translate(self.x * (iw - 1.), self.y * (ih - 1.));
        c.scale(1. / scale, 1. / scale);
        for (thick, color) in [(4., (0., 0., 0.)), (2., (1., 0.65, 0.12))] {
            c.set_source_rgb(color.0, color.1, color.2);
            c.set_line_width(thick);
            c.arc(0., 0., 10., 0., std::f64::consts::TAU);
            c.move_to(-15., 0.);
            c.line_to(15., 0.);
            c.move_to(0., -15.);
            c.line_to(0., 15.);
            let _ = c.stroke();
        }
    }
}

fn ask_gemini_key(win: &gtk::Window) -> Option<String> {
    let d = gtk::Dialog::with_buttons(
        Some("Gemini API key"),
        Some(win),
        gtk::DialogFlags::MODAL,
        &[("Cancel", R::Cancel), ("Save key", R::Accept)],
    );
    d.set_default_size(480, 190);
    d.set_default_response(R::Accept);
    let note = gtk::Label::new(Some(
        "Gemini Live streams microphone audio to Google while listening.\nThe key is stored in your desktop keyring (secret-tool).",
    ));
    note.set_line_wrap(true);
    let entry = gtk::Entry::new();
    entry.set_visibility(false);
    entry.set_activates_default(true);
    entry.set_placeholder_text(Some("Paste your Gemini API key"));
    entry.set_input_purpose(gtk::InputPurpose::Password);
    let box_area = d.content_area();
    box_area.set_border_width(14);
    box_area.set_spacing(10);
    box_area.pack_start(&note, false, false, 0);
    box_area.pack_start(&entry, false, false, 0);
    d.show_all();
    let ok = d.run() == R::Accept;
    let secret = if ok {
        Some(entry.text().trim().to_owned())
    } else {
        None
    };
    entry.set_text("");
    d.close();
    secret.filter(|s| !s.is_empty())
}

#[derive(Default, Clone)]
pub struct Studio(
    Rc<RefCell<Option<Stop>>>,
    Rc<RefCell<Option<mpsc::Sender<screen::Action>>>>,
);
impl Studio {
    pub fn blur(&self) {
        // Keep Gemini Live active while the user works in Chrome or other windows.
    }
    pub fn stop(&self) {
        if let Some(flag) = self.0.borrow().as_ref() {
            flag.store(true, Ordering::Release)
        }
    }
    pub fn packet(&self, win: &gtk::Window, web: &WebView, q: &V) {
        let ticket = s(&q["ticket"]);
        match q["op"].as_str() {
            Some("stop") => {
                self.stop();
                return;
            }
            Some("live_talk") => {
                if let Some(tx) = self.1.borrow().as_ref() {
                    let _ = tx.send(screen::Action::Talk);
                }
                return;
            }
            Some("live_ask") => {
                let words = s(&q["words"]).trim().to_owned();
                if !words.is_empty() && words.chars().count() <= 1600 {
                    if let Some(tx) = self.1.borrow().as_ref() {
                        let _ = tx.send(screen::Action::Ask(words));
                    }
                }
                return;
            }
            Some("avatar_show") => {
                thread::spawn(|| {
                    let _ = screen::avatar_command("show");
                });
                return;
            }
            Some("avatar_hide") => {
                thread::spawn(|| {
                    let _ = screen::avatar_command("hide");
                });
                return;
            }
            Some("avatar_set") => {
                match crate::extensions::update_avatar(&q["patch"]) {
                    Ok(avatar) => {
                        if q["show"] == true {
                            thread::spawn(|| {
                                let _ = screen::avatar_command("show");
                            });
                        }
                        evaluate(web, &json!({"type":"avatar","avatar":avatar}));
                    }
                    Err(e) => {
                        evaluate(web, &json!({"type":"avatar","error":e.to_string()}));
                    }
                }
                return;
            }
            _ => {}
        }
        if let Err(e) = self.begin(win, web, q) {
            evaluate(
                web,
                &json!({"type":"studio","ticket":ticket,"end":true,"error":e.to_string()}),
            );
        }
    }
    fn begin(&self, win: &gtk::Window, web: &WebView, q: &V) -> Result<()> {
        let ticket = valid(s(&q["ticket"]))?.to_string();
        if q["op"] == "live_key" {
            let secret = ask_gemini_key(win).context("Key update cancelled.")?;
            screen::save_live_key(&secret)?;
            evaluate(
                web,
                &json!({"type":"studio","ticket":ticket,"liveKey":true,"end":true,"status":"Gemini API key saved"}),
            );
            return Ok(());
        }
        ensure!(self.0.borrow().is_none(), "A screen session is still open.");
        if q["op"] == "save" {
            let chosen = dialog(
                win,
                &json!({"title":"Export the marked image","button":"Save PNG","input":"File","filename":"screen.png"}),
            );
            let path = chosen["value"]
                .as_str()
                .filter(|_| chosen["ok"] == true)
                .context("Export cancelled.")?;
            screen::save(s(&q["data"]), Path::new(path))?;
            evaluate(
                web,
                &json!({"type":"studio","ticket":ticket,"end":true,"status":"PNG saved"}),
            );
            return Ok(());
        }
        let live = q["op"] == "live_start";
        let caps = screen::capabilities();
        if live {
            ensure!(
                caps["live"] == true,
                "Check the D helper, Antigravity, Bubblewrap and PipeWire audio."
            );
            ensure!(
                caps["liveKey"] == true,
                "Set your Gemini API key first before starting live D."
            );
        } else {
            ensure!(q["op"] == "capture", "Unknown screen operation.");
            let confirm = if caps["wayland"] == true {
                json!({"title":"Open the desktop screen picker?","button":"Pick an area","detail":"ArimaOps will minimize. GNOME may save the original screenshot locally. Only the image you select will open in Screen Studio."})
            } else {
                json!({"title":"Capture this display once?","button":"Capture once","detail":"ArimaOps will minimize. DeskDive will read the X11 display once, including other windows and notifications, using desktop_observe. The image stays local."})
            };
            ensure!(dialog(win, &confirm)["ok"] == true, "Cancelled.");
        }
        let (tx, rx) = mpsc::channel();
        let (action_tx, actions) = mpsc::channel();
        let events = tx.clone();
        let flag = Stop::default();
        self.0.replace(Some(flag.clone()));
        if live {
            self.1.replace(Some(action_tx.clone()));
        }
        let run = screen::Run {
            stop: flag.clone(),
            send: Arc::new(move |v| {
                let _ = events.send(v);
            }),
            actions,
        };
        let popup = gtk::Window::new(gtk::WindowType::Toplevel);
        popup.set_title("ArimaOps · Dot");
        popup.set_keep_above(true);
        popup.set_accept_focus(false);
        popup.set_focus_on_map(false);
        popup.set_resizable(false);
        popup.set_border_width(12);
        let column = gtk::Box::new(Orientation::Vertical, 8);
        let status = gtk::Label::new(Some(if live {
            "Dot · Starting live session…"
        } else {
            "Dot · Starting"
        }));
        status.set_max_width_chars(46);
        status.set_line_wrap(true);
        status.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
        column.add(&status);
        let canvas = gtk::DrawingArea::new();
        canvas.set_size_request(410, 215);
        let target = Rc::new(RefCell::new(None::<Target>));
        let frame = target.clone();
        canvas.connect_draw(move |area, c| {
            if let Some(t) = frame.borrow().as_ref() {
                t.paint(area, c);
            }
            glib::Propagation::Proceed
        });
        column.add(&canvas);
        let info = gtk::TextView::new();
        info.set_editable(false);
        info.set_wrap_mode(gtk::WrapMode::WordChar);
        let details = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
        details.set_size_request(410, 165);
        details.add(&info);
        column.add(&details);
        let row = gtk::Box::new(Orientation::Horizontal, 10);
        let cancel = gtk::Button::with_label("Stop Dot");
        cancel.style_context().add_class("destructive-action");
        cancel.set_height_request(46);
        let speak = gtk::Button::with_label("Speak");
        let refuse = gtk::Button::with_label("Refuse");
        let allow = gtk::Button::with_label("Allow once");
        row.pack_start(&cancel, true, true, 0);
        row.pack_start(&speak, false, false, 0);
        row.pack_start(&refuse, false, false, 0);
        row.pack_start(&allow, true, true, 0);
        column.add(&row);
        popup.add(&column);
        // Stop on the down edge even if the pointer leaves the button, the
        // panel resizes, or the compositor changes focus before release.
        let stop = flag.clone();
        let feedback = status.clone();
        let stop_now = move || {
            if !stop.swap(true, Ordering::AcqRel) {
                feedback.set_text("Dot · Stopping…");
            }
        };
        let press = stop_now.clone();
        cancel.connect_button_press_event(move |_, e| {
            if e.button() == 1 {
                press();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        cancel.connect_clicked(move |_| stop_now());
        let talk_tx = action_tx.clone();
        let talk_btn = speak.clone();
        speak.connect_clicked(move |_| {
            talk_btn.hide();
            let _ = talk_tx.send(screen::Action::Talk);
        });
        let stop = flag.clone();
        let mut shutdown = Some(popup.connect_delete_event(move |_, _| {
            stop.store(true, Ordering::Release);
            glib::Propagation::Stop
        }));
        let approval = Rc::new(Cell::new(None::<(u64, Instant)>));
        let pending = approval.clone();
        let accepted = action_tx.clone();
        let waiting = status.clone();
        let refuse_btn = refuse.clone();
        allow.connect_clicked(move |b| {
            if let Some((id, time)) = pending.get() {
                if time.elapsed() < Duration::from_millis(500) {
                    return;
                }
                pending.set(None);
                b.set_sensitive(false);
                refuse_btn.set_sensitive(false);
                waiting.set_text("Dot · Approved once. Keep the pointer still.");
                let _ = accepted.send(screen::Action::Allow(id));
            }
        });
        let pending = approval.clone();
        let declined = action_tx.clone();
        let waiting = status.clone();
        let allow_btn = allow.clone();
        refuse.connect_clicked(move |b| {
            if let Some((id, _)) = pending.get() {
                pending.set(None);
                b.set_sensitive(false);
                allow_btn.set_sensitive(false);
                waiting.set_text("Dot · Action refused.");
                let _ = declined.send(screen::Action::Refuse(id));
            }
        });
        if !live {
            win.hide();
        } else {
            popup.show_all();
            speak.hide();
            refuse.hide();
            allow.hide();
            details.hide();
            canvas.hide();
        }
        thread::spawn(move || {
            let result = if live {
                run.live()
            } else {
                screen::capture(&run.stop)
            };
            let mut event = result.unwrap_or_else(|e| json!({"error":e.to_string()}));
            event["end"] = json!(true);
            let _ = tx.send(event);
        });
        let (owner, view, studio) = (win.clone(), web.clone(), self.clone());
        let mut iconified = false;
        glib::timeout_add_local(Duration::from_millis(40), move || {
            loop {
                let mut v = match rx.try_recv() {
                    Ok(data) => data,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => json!({"end":true,"error":"Screen session closed."}),
                };
                let end = v["end"] == true;
                if flag.load(Ordering::Acquire) {
                    if !end {
                        continue;
                    }
                    v = json!({"end":true,"status":"Stopped"});
                }
                if live && v["hands"] == "working" && !iconified {
                    iconified = true;
                    owner.iconify();
                }
                if let Some(phase) = v["phase"].as_str() {
                    if phase == "ready" {
                        speak.show();
                    } else {
                        speak.hide();
                    }
                    let label = match phase {
                        "sharing" => "Waiting for screen sharing…",
                        "listening" => "Listening…",
                        "thinking" => "Thinking…",
                        "speaking" => "Speaking…",
                        "working" => "Working on screen…",
                        "ready" => "Paused — click Speak",
                        _ => phase,
                    };
                    status.set_text(&format!("Dot · {label}"));
                }
                if let Some(id) = v["dispatch"].as_u64() {
                    popup.set_urgency_hint(false);
                    popup.hide();
                    popup.set_accept_focus(false);
                    popup.set_focus_on_map(false);
                    canvas.hide();
                    details.hide();
                    refuse.hide();
                    allow.hide();
                    let ack = action_tx.clone();
                    glib::timeout_add_local_once(Duration::from_millis(350), move || {
                        let _ = ack.send(screen::Action::Hidden(id));
                    });
                    let stop_window = popup.downgrade();
                    glib::timeout_add_local_once(Duration::from_millis(950), move || {
                        if let Some(w) = stop_window.upgrade() {
                            w.show();
                        }
                    });
                    continue;
                }
                if let Some(id) = v["approval"].as_u64() {
                    if !v["target"].is_null() {
                        let Some(t) = Target::parse(&v["target"]) else {
                            flag.store(true, Ordering::Release);
                            continue;
                        };
                        target.replace(Some(t));
                        canvas.show();
                        canvas.queue_draw();
                    }
                    info.buffer().unwrap().set_text(s(&v["detail"]));
                    details.show_all();
                    details.vadjustment().set_value(0.);
                    approval.set(Some((id, Instant::now())));
                    allow.set_sensitive(true);
                    refuse.set_sensitive(true);
                    refuse.show();
                    allow.show();
                    speak.hide();
                    popup.hide();
                    popup.set_accept_focus(true);
                    popup.set_focus_on_map(true);
                    popup.set_urgency_hint(true);
                    popup.show();
                    popup.present();
                    cancel.grab_focus();
                    let panel = popup.downgrade();
                    let current = approval.clone();
                    let stopped = flag.clone();
                    glib::timeout_add_local_once(Duration::from_secs(2), move || {
                        if !stopped.load(Ordering::Acquire)
                            && current.get().is_some_and(|(seq, _)| seq == id)
                            && panel
                                .upgrade()
                                .is_some_and(|w| w.is_visible() && !w.is_active())
                        {
                            thread::spawn(|| {
                                let _ = crate::process::capture(
                                    Command::new("notify-send").args(["--app-name=ArimaOps","-t","5000","--","Dot needs your confirmation","Use Alt+Tab to find ArimaOps · Dot to review a high-risk action or press Stop Dot."]),
                                    &[],5,16384);
                            });
                        }
                    });
                    v = json!({"status":"Review this high-risk action"});
                }
                if v["released"] == true {
                    popup.show();
                }
                if v["status"] == "Approved once" || v["status"] == "Action refused" {
                    target.take();
                    info.buffer().unwrap().set_text("");
                    canvas.hide();
                    details.hide();
                    refuse.hide();
                    allow.hide();
                    popup.set_urgency_hint(false);
                    popup.set_accept_focus(false);
                    popup.set_focus_on_map(false);
                }
                if let Some(text) = v["status"].as_str().or_else(|| v["step"].as_str()) {
                    status.set_text(&format!("Dot · {}", limit(text, 95)));
                }
                v["type"] = json!("studio");
                v["ticket"] = json!(ticket);
                evaluate(&view, &v);
                if end {
                    studio.0.replace(None);
                    studio.1.replace(None);
                    popup.hide();
                    if let Some(id) = shutdown.take() {
                        popup.disconnect(id);
                    }
                    popup.close();
                    if !live || iconified {
                        owner.show();
                        owner.deiconify();
                        owner.present();
                    }
                    return glib::ControlFlow::Break;
                }
            }
            glib::ControlFlow::Continue
        });
        Ok(())
    }
}
