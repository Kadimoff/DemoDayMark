//! Browser side of the DemoDay screens: JSON fetch, WebSocket with
//! reconnect + full resync, server clock, localStorage, beeps, pdf.js bridge.
//! Everything that touches the browser is compiled for `hydrate` only; on the
//! server the same functions are inert so components render the same markup.

use domain::demoday::api::{WsIn, WsMsg};
use leptos::prelude::*;
use serde::de::DeserializeOwned;

#[derive(Clone, Debug, PartialEq)]
pub struct Fail {
    pub status: u16,
    pub key: String,
    pub message: String,
}

impl Fail {
    pub fn net() -> Fail {
        Fail {
            status: 0,
            key: "dd.err.network".into(),
            message: String::new(),
        }
    }
}

/// Client wall clock (ms).
pub fn client_now() -> f64 {
    #[cfg(feature = "hydrate")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        0.0
    }
}

/// Server clock estimate: `offset` = server - client (ms), `now` ticks locally.
#[derive(Clone, Copy)]
pub struct Clock {
    pub offset: RwSignal<f64>,
    pub now: RwSignal<i64>,
}

impl Clock {
    /// `tick_ms`: how often screens recompute the timer (no server traffic).
    pub fn new(tick_ms: u64) -> Clock {
        let c = Clock {
            offset: RwSignal::new(0.0),
            now: RwSignal::new(0),
        };
        #[cfg(feature = "hydrate")]
        {
            let h = set_interval_with_handle(
                move || {
                    let off = c.offset.try_get_untracked().unwrap_or(0.0);
                    c.now.try_set((client_now() + off) as i64);
                },
                std::time::Duration::from_millis(tick_ms),
            );
            if let Ok(h) = h {
                on_cleanup(move || h.clear());
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = tick_ms;
        c
    }
    pub fn sync(&self, server_now: i64) {
        self.offset.try_set(server_now as f64 - client_now());
        self.now.try_set(server_now);
    }
}

/// JSON request; non-2xx answers become `Fail` with the server's i18n key.
pub async fn call<T: DeserializeOwned>(
    method: &str,
    url: &str,
    body: Option<String>,
) -> Result<T, Fail> {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        let init = web_sys::RequestInit::new();
        init.set_method(method);
        init.set_credentials(web_sys::RequestCredentials::SameOrigin);
        let headers = web_sys::Headers::new().map_err(|_| Fail::net())?;
        let _ = headers.set("accept", "application/json");
        if let Some(b) = &body {
            let _ = headers.set("content-type", "application/json");
            init.set_body(&wasm_bindgen::JsValue::from_str(b));
        }
        init.set_headers(&headers);
        let req = web_sys::Request::new_with_str_and_init(url, &init).map_err(|_| Fail::net())?;
        let w = web_sys::window().ok_or_else(Fail::net)?;
        let resp: web_sys::Response = JsFuture::from(w.fetch_with_request(&req))
            .await
            .map_err(|_| Fail::net())?
            .dyn_into()
            .map_err(|_| Fail::net())?;
        read(resp).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (method, url, body);
        Err(Fail::net())
    }
}

#[cfg(feature = "hydrate")]
async fn read<T: DeserializeOwned>(resp: web_sys::Response) -> Result<T, Fail> {
    use wasm_bindgen_futures::JsFuture;
    let status = resp.status();
    let text = match resp.text() {
        Ok(p) => JsFuture::from(p)
            .await
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    if resp.ok() {
        serde_json::from_str(&text).map_err(|_| Fail {
            status,
            key: "dd.err.network".into(),
            message: String::new(),
        })
    } else {
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        Err(Fail {
            status,
            key: v["error"].as_str().unwrap_or("err.internal").to_string(),
            message: v["message"].as_str().unwrap_or("").to_string(),
        })
    }
}

pub async fn get<T: DeserializeOwned>(url: &str) -> Result<T, Fail> {
    call("GET", url, None).await
}

pub async fn post<T: DeserializeOwned>(url: &str, body: serde_json::Value) -> Result<T, Fail> {
    call("POST", url, Some(body.to_string())).await
}

/// Multipart upload of a `<form>` (field `file`).
pub async fn upload(url: &str, form_id: &str) -> Result<serde_json::Value, Fail> {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        let doc = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(Fail::net)?;
        let form: web_sys::HtmlFormElement = doc
            .get_element_by_id(form_id)
            .and_then(|e| e.dyn_into().ok())
            .ok_or_else(Fail::net)?;
        let fd = web_sys::FormData::new_with_form(&form).map_err(|_| Fail::net())?;
        let init = web_sys::RequestInit::new();
        init.set_method("POST");
        init.set_credentials(web_sys::RequestCredentials::SameOrigin);
        init.set_body(&fd);
        let req = web_sys::Request::new_with_str_and_init(url, &init).map_err(|_| Fail::net())?;
        let w = web_sys::window().ok_or_else(Fail::net)?;
        let resp: web_sys::Response = JsFuture::from(w.fetch_with_request(&req))
            .await
            .map_err(|_| Fail::net())?
            .dyn_into()
            .map_err(|_| Fail::net())?;
        read(resp).await
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (url, form_id);
        Err(Fail::net())
    }
}

/// Fire-and-forget POST for control buttons; the error (if any) lands in `err`.
pub fn act(url: &'static str, body: serde_json::Value, err: RwSignal<Option<Fail>>) {
    act_then(url, body, err, || {});
}

pub fn act_then(
    url: &'static str,
    body: serde_json::Value,
    err: RwSignal<Option<Fail>>,
    then: impl FnOnce() + 'static,
) {
    #[cfg(feature = "hydrate")]
    leptos::task::spawn_local(async move {
        match post::<serde_json::Value>(url, body).await {
            Ok(_) => {
                err.try_set(None);
                then();
            }
            Err(e) => {
                err.try_set(Some(e));
            }
        }
    });
    #[cfg(not(feature = "hydrate"))]
    let _ = (url, body, err, then);
}

pub fn storage_get(key: &str) -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        web_sys::window()?
            .local_storage()
            .ok()??
            .get_item(key)
            .ok()?
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = key;
        None
    }
}

pub fn storage_set(key: &str, value: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(key, value);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (key, value);
}

pub fn storage_remove(key: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.remove_item(key);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = key;
}

/// Random id for idempotent score ops (`[A-Za-z0-9]{20}`).
pub fn op_id() -> String {
    #[cfg(feature = "hydrate")]
    {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        (0..20)
            .map(|_| A[(js_sys::Math::random() * A.len() as f64) as usize % A.len()] as char)
            .collect()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        "server000000000000000".into()
    }
}

pub fn go(path: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.location().assign(path);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = path;
}

pub fn reload() {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.location().reload();
    }
}

pub fn vibrate(ms: u32) {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.navigator().vibrate_with_duration(ms);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = ms;
}

pub fn print_page() {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.print();
    }
}

pub fn toggle_fullscreen() {
    #[cfg(feature = "hydrate")]
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        if d.fullscreen_element().is_some() {
            d.exit_fullscreen();
        } else if let Some(e) = d.document_element() {
            let _ = e.request_fullscreen();
        }
    }
}

/// Copies text to the clipboard (best effort).
pub fn copy_text(text: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(w) = web_sys::window() {
        let _ = w.navigator().clipboard().write_text(text);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = text;
}

// ---------- WebSocket ----------

/// A live connection to `/dd/ws`: reconnects with backoff (0.5 s -> 5 s), and
/// calls `on_open` after every (re)connect and when the page becomes visible
/// or the network comes back, so the screen fetches its full state again.
#[derive(Clone, Copy)]
pub struct Live {
    pub connected: RwSignal<bool>,
    #[cfg(feature = "hydrate")]
    inner: StoredValue<std::rc::Rc<imp::Inner>, LocalStorage>,
}

impl Live {
    pub fn send(&self, m: &WsIn) {
        #[cfg(feature = "hydrate")]
        if let Some(i) = self.inner.try_get_value() {
            i.send(&serde_json::to_string(m).unwrap_or_default());
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = m;
    }
}

pub fn live(query: String, on_msg: impl Fn(WsMsg) + 'static, on_open: impl Fn() + 'static) -> Live {
    let connected = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    {
        let inner = imp::start(
            query,
            connected,
            std::rc::Rc::new(on_msg),
            std::rc::Rc::new(on_open),
        );
        let sv = StoredValue::new_local(inner);
        on_cleanup(move || {
            if let Some(i) = sv.try_get_value() {
                i.close();
            }
        });
        Live {
            connected,
            inner: sv,
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (query, on_msg, on_open);
        Live { connected }
    }
}

#[cfg(feature = "hydrate")]
mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    type Cb = Closure<dyn FnMut(JsValue)>;
    type Listener = (String, bool, Cb);

    pub struct Inner {
        url: String,
        connected: RwSignal<bool>,
        sock: RefCell<Option<web_sys::WebSocket>>,
        closed: Cell<bool>,
        attempt: Cell<u32>,
        on_msg: Rc<dyn Fn(WsMsg)>,
        on_open: Rc<dyn Fn()>,
        keep: RefCell<Vec<Cb>>,
        listeners: RefCell<Vec<Listener>>,
        ping: Cell<Option<i32>>,
    }

    impl Inner {
        pub fn send(&self, text: &str) {
            if let Some(s) = self.sock.borrow().as_ref() {
                if s.ready_state() == web_sys::WebSocket::OPEN {
                    let _ = s.send_with_str(text);
                }
            }
        }
        pub fn close(&self) {
            self.closed.set(true);
            if let Some(s) = self.sock.borrow_mut().take() {
                s.set_onclose(None);
                let _ = s.close();
            }
            if let (Some(w), Some(h)) = (web_sys::window(), self.ping.take()) {
                w.clear_interval_with_handle(h);
            }
            let w = web_sys::window();
            let d = w.as_ref().and_then(|w| w.document());
            for (ev, on_doc, cb) in self.listeners.borrow_mut().drain(..) {
                if on_doc {
                    if let Some(d) = &d {
                        let _ =
                            d.remove_event_listener_with_callback(&ev, cb.as_ref().unchecked_ref());
                    }
                } else if let Some(w) = &w {
                    let _ = w.remove_event_listener_with_callback(&ev, cb.as_ref().unchecked_ref());
                }
            }
        }
        fn is_open(&self) -> bool {
            self.sock
                .borrow()
                .as_ref()
                .map(|s| s.ready_state() <= web_sys::WebSocket::OPEN)
                .unwrap_or(false)
        }
    }

    pub fn start(
        query: String,
        connected: RwSignal<bool>,
        on_msg: Rc<dyn Fn(WsMsg)>,
        on_open: Rc<dyn Fn()>,
    ) -> Rc<Inner> {
        let loc = web_sys::window().map(|w| w.location());
        let host = loc.as_ref().and_then(|l| l.host().ok()).unwrap_or_default();
        let proto = loc
            .as_ref()
            .and_then(|l| l.protocol().ok())
            .map(|p| if p == "https:" { "wss" } else { "ws" })
            .unwrap_or("ws");
        let inner = Rc::new(Inner {
            url: format!("{proto}://{host}/dd/ws?{query}"),
            connected,
            sock: RefCell::new(None),
            closed: Cell::new(false),
            attempt: Cell::new(0),
            on_msg,
            on_open,
            keep: RefCell::new(Vec::new()),
            listeners: RefCell::new(Vec::new()),
            ping: Cell::new(None),
        });
        open(inner.clone());
        // keep-alive ping (also refreshes the clock offset)
        if let Some(w) = web_sys::window() {
            let i2 = Rc::downgrade(&inner);
            let cb = Closure::<dyn FnMut()>::new(move || {
                if let Some(i) = i2.upgrade() {
                    i.send(r#"{"t":"ping"}"#);
                }
            });
            if let Ok(h) = w.set_interval_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                20_000,
            ) {
                inner.ping.set(Some(h));
            }
            cb.forget();
            // back from the background / network again: reconnect now or resync
            let mk = |i: std::rc::Weak<Inner>| {
                Closure::<dyn FnMut(JsValue)>::new(move |_| {
                    let Some(i) = i.upgrade() else { return };
                    if i.closed.get() {
                        return;
                    }
                    let hidden = web_sys::window()
                        .and_then(|w| w.document())
                        .map(|d| d.hidden())
                        .unwrap_or(false);
                    if hidden {
                        return;
                    }
                    if i.is_open() {
                        (i.on_open)();
                    } else {
                        i.attempt.set(0);
                        open(i.clone());
                    }
                })
            };
            let vis = mk(Rc::downgrade(&inner));
            if let Some(d) = w.document() {
                let _ = d.add_event_listener_with_callback(
                    "visibilitychange",
                    vis.as_ref().unchecked_ref(),
                );
            }
            let onl = mk(Rc::downgrade(&inner));
            let _ = w.add_event_listener_with_callback("online", onl.as_ref().unchecked_ref());
            let i3 = Rc::downgrade(&inner);
            let off = Closure::<dyn FnMut(JsValue)>::new(move |_| {
                if let Some(i) = i3.upgrade() {
                    i.connected.try_set(false);
                    if let Some(s) = i.sock.borrow().as_ref() {
                        let _ = s.close();
                    }
                }
            });
            let _ = w.add_event_listener_with_callback("offline", off.as_ref().unchecked_ref());
            inner
                .listeners
                .borrow_mut()
                .push(("offline".into(), false, off));
            inner
                .listeners
                .borrow_mut()
                .push(("visibilitychange".into(), true, vis));
            inner
                .listeners
                .borrow_mut()
                .push(("online".into(), false, onl));
        }
        inner
    }

    fn open(inner: Rc<Inner>) {
        if inner.closed.get() {
            return;
        }
        if let Some(old) = inner.sock.borrow_mut().take() {
            old.set_onclose(None);
            old.set_onmessage(None);
            let _ = old.close();
        }
        let Ok(ws) = web_sys::WebSocket::new(&inner.url) else {
            retry(inner);
            return;
        };
        let mut keep = Vec::new();
        let i1 = Rc::downgrade(&inner);
        let onopen = Closure::<dyn FnMut(JsValue)>::new(move |_| {
            if let Some(i) = i1.upgrade() {
                i.attempt.set(0);
                i.connected.try_set(true);
                (i.on_open)();
            }
        });
        ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
        keep.push(onopen);
        let i2 = Rc::downgrade(&inner);
        let onmsg = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
            let Some(i) = i2.upgrade() else { return };
            let Ok(e) = e.dyn_into::<web_sys::MessageEvent>() else {
                return;
            };
            if let Some(t) = e.data().as_string() {
                if let Ok(m) = serde_json::from_str::<WsMsg>(&t) {
                    (i.on_msg)(m);
                }
            }
        });
        ws.set_onmessage(Some(onmsg.as_ref().unchecked_ref()));
        keep.push(onmsg);
        let i3 = Rc::downgrade(&inner);
        let onclose = Closure::<dyn FnMut(JsValue)>::new(move |_| {
            if let Some(i) = i3.upgrade() {
                i.connected.try_set(false);
                retry(i);
            }
        });
        ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
        keep.push(onclose);
        *inner.keep.borrow_mut() = keep;
        *inner.sock.borrow_mut() = Some(ws);
    }

    fn retry(inner: Rc<Inner>) {
        if inner.closed.get() {
            return;
        }
        let n = inner.attempt.get();
        inner.attempt.set(n + 1);
        let ms = (500u64 << n.min(4)).min(5000);
        let w = Rc::downgrade(&inner);
        set_timeout(
            move || {
                if let Some(i) = w.upgrade() {
                    if !i.is_open() {
                        open(i);
                    }
                }
            },
            std::time::Duration::from_millis(ms),
        );
    }
}

// ---------- sound ----------

/// Short tones with WebAudio (browsers allow sound only after a user gesture).
#[derive(Clone, Copy)]
pub struct Beeper {
    #[cfg(feature = "hydrate")]
    ctx: StoredValue<Option<web_sys::AudioContext>, LocalStorage>,
}

impl Beeper {
    pub fn new() -> Beeper {
        Beeper {
            #[cfg(feature = "hydrate")]
            ctx: StoredValue::new_local(None),
        }
    }
    /// Creates / resumes the audio context (call from a click or key press).
    pub fn unlock(&self) {
        #[cfg(feature = "hydrate")]
        {
            let has = self.ctx.with_value(|c| c.is_some());
            if !has {
                if let Ok(c) = web_sys::AudioContext::new() {
                    self.ctx.set_value(Some(c));
                }
            }
            self.ctx.with_value(|c| {
                if let Some(c) = c {
                    let _ = c.resume();
                }
            });
        }
    }
    pub fn tone(&self, freq: f32, ms: f64, vol: f32, delay_ms: f64) {
        #[cfg(feature = "hydrate")]
        self.ctx.with_value(|c| {
            let Some(c) = c else { return };
            let (Ok(osc), Ok(gain)) = (c.create_oscillator(), c.create_gain()) else {
                return;
            };
            osc.set_type(web_sys::OscillatorType::Sine);
            osc.frequency().set_value(freq);
            let t = c.current_time() + delay_ms / 1000.0;
            let _ = gain.gain().set_value_at_time(vol, t);
            let _ = gain
                .gain()
                .exponential_ramp_to_value_at_time(0.0001, t + ms / 1000.0);
            let _ = osc.connect_with_audio_node(&gain);
            let _ = gain.connect_with_audio_node(&c.destination());
            let _ = osc.start_with_when(t);
            let _ = osc.stop_with_when(t + ms / 1000.0 + 0.05);
        });
        #[cfg(not(feature = "hydrate"))]
        let _ = (freq, ms, vol, delay_ms);
    }
    pub fn tick(&self) {
        self.tone(880.0, 90.0, 0.25, 0.0);
    }
    /// Pitch over, Q&A starts.
    pub fn chime(&self) {
        self.tone(660.0, 220.0, 0.3, 0.0);
        self.tone(880.0, 320.0, 0.3, 230.0);
    }
    /// Time is up: three alarms.
    pub fn alarm(&self) {
        for i in 0..3 {
            self.tone(520.0, 260.0, 0.35, i as f64 * 360.0);
        }
    }
}

impl Default for Beeper {
    fn default() -> Self {
        Beeper::new()
    }
}

// ---------- pdf.js bridge (public/dd/pdfview.js) ----------

/// Renders `page` of the PDF at `url` into the canvas `canvas_id`; returns the page count.
pub async fn pdf_show(canvas_id: &str, url: &str, page: i64) -> Option<i64> {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        let w = web_sys::window()?;
        let mut tries = 0;
        let api = loop {
            let v = js_sys::Reflect::get(&w, &"ddPdf".into()).ok()?;
            if !v.is_undefined() {
                break v;
            }
            tries += 1;
            if tries > 100 {
                return None;
            }
            sleep(50).await;
        };
        let f: js_sys::Function = js_sys::Reflect::get(&api, &"show".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let p = f
            .call3(&api, &canvas_id.into(), &url.into(), &(page as f64).into())
            .ok()?;
        let v = JsFuture::from(p.dyn_into::<js_sys::Promise>().ok()?)
            .await
            .ok()?;
        v.as_f64().map(|n| n as i64)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (canvas_id, url, page);
        None
    }
}

pub async fn sleep(ms: i32) {
    #[cfg(feature = "hydrate")]
    {
        let p = js_sys::Promise::new(&mut |res, _| {
            if let Some(w) = web_sys::window() {
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&res, ms);
            }
        });
        let _ = wasm_bindgen_futures::JsFuture::from(p).await;
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = ms;
}
