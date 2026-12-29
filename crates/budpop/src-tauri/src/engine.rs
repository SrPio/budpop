//! Background engine: owns the device watchers and the headset tracker,
//! publishes state changes to the UI and decides when to show the popup.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use budpop_bt::capture::CaptureWriter;
use budpop_bt::{now_ms, BatterySource, HeadsetState, RawAdvertisement, Tracker};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::i18n::tr;
use crate::popup::{self, PopupPayload, PopupReason};
use crate::AppState;

pub const EVENT_HEADSET_UPDATED: &str = "headset-updated";
pub const EVENT_HEADSET_REMOVED: &str = "headset-removed";
pub const EVENT_STATUS: &str = "engine-status";

/// Wait after a connection before showing the popup, so battery values
/// from advertisements have time to arrive.
const POPUP_DELAY: Duration = Duration::from_millis(1500);
/// How often the battery level reported by Windows is refreshed.
const WINDOWS_BATTERY_REFRESH: Duration = Duration::from_secs(60);
/// How often the Bluetooth scan is checked.
const SCAN_CHECK: Duration = Duration::from_secs(5);
/// A scan that finds nothing at all for this long is started again. With
/// devices around, pauses are of a few seconds.
const SCAN_SILENCE: Duration = Duration::from_secs(20);
/// Hysteresis before a low battery alert can fire again.
const LOW_BATTERY_RESET_MARGIN: u8 = 10;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStatus {
    pub path: String,
    pub records: usize,
    pub remaining_secs: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub scanning: bool,
    pub devices_ready: bool,
    pub error: Option<String>,
    pub capture: Option<CaptureStatus>,
}

enum Message {
    Advertisement(RawAdvertisement),
    #[cfg(windows)]
    Device(budpop_bt::win::DeviceEvent),
    #[cfg(windows)]
    Resolved {
        resolved: budpop_bt::win::ResolvedDevice,
        initial: bool,
    },
    #[cfg(windows)]
    Gamepad(budpop_bt::GamepadEvent),
    WindowsBattery {
        id: String,
        level: Option<u8>,
    },
    ShowPopup {
        id: String,
        reason: PopupReason,
    },
    StartCapture {
        seconds: u64,
        reply: Sender<Result<PathBuf, String>>,
    },
    CaptureNote(String),
}

/// Handle used by commands to talk to the engine thread.
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Message>,
    headsets: Arc<Mutex<Vec<HeadsetState>>>,
    status: Arc<Mutex<EngineStatus>>,
    /// Shared with the controller watcher.
    playstation_full_reports: Arc<AtomicBool>,
}

impl Engine {
    pub fn start(app: AppHandle, captures_dir: PathBuf) -> Engine {
        let (tx, rx) = mpsc::channel();
        let settings = app.state::<AppState>().settings();
        let engine = Engine {
            tx: tx.clone(),
            headsets: Arc::default(),
            status: Arc::default(),
            playstation_full_reports: Arc::new(AtomicBool::new(
                settings.playstation_bluetooth_battery,
            )),
        };
        let worker = Worker {
            app,
            tx,
            tracker: Tracker::new(),
            headsets: engine.headsets.clone(),
            status: engine.status.clone(),
            playstation_full_reports: engine.playstation_full_reports.clone(),
            containers: HashMap::new(),
            ignored: HashSet::new(),
            low_battery_alerted: HashSet::new(),
            capture: None,
            captures_dir,
            #[cfg(windows)]
            scan: None,
            last_heard: Instant::now(),
            scan_failed: false,
        };
        thread::Builder::new()
            .name("budpop-engine".into())
            .spawn(move || worker.run(rx))
            .expect("failed to spawn engine thread");
        engine
    }

    pub fn headsets(&self) -> Vec<HeadsetState> {
        self.headsets.lock().unwrap().clone()
    }

    pub fn status(&self) -> EngineStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn set_playstation_full_reports(&self, on: bool) {
        self.playstation_full_reports.store(on, Ordering::Relaxed);
    }

    pub fn show_popup(&self, id: String, reason: PopupReason) {
        let _ = self.tx.send(Message::ShowPopup { id, reason });
    }

    pub fn start_capture(&self, seconds: u64) -> Result<PathBuf, String> {
        let (reply, response) = mpsc::channel();
        self.tx
            .send(Message::StartCapture { seconds, reply })
            .map_err(|e| e.to_string())?;
        response
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| e.to_string())?
    }

    pub fn capture_note(&self, text: String) {
        let _ = self.tx.send(Message::CaptureNote(text));
    }
}

struct ActiveCapture {
    writer: CaptureWriter,
    ends_at: Instant,
    last_report: Instant,
}

struct Worker {
    app: AppHandle,
    tx: Sender<Message>,
    tracker: Tracker,
    headsets: Arc<Mutex<Vec<HeadsetState>>>,
    status: Arc<Mutex<EngineStatus>>,
    #[cfg_attr(not(windows), allow(dead_code))]
    playstation_full_reports: Arc<AtomicBool>,
    /// Device id -> PnP container id, used for the Windows battery fallback.
    containers: HashMap<String, String>,
    /// Connected devices that are not headsets (mice, keyboards, ...).
    ignored: HashSet<String>,
    low_battery_alerted: HashSet<String>,
    capture: Option<ActiveCapture>,
    captures_dir: PathBuf,
    #[cfg(windows)]
    scan: Option<budpop_bt::win::AdvertisementWatcher>,
    /// Last advertisement, or start of the scan if there was none yet.
    last_heard: Instant,
    /// The error in the status is about the scan.
    scan_failed: bool,
}

impl Worker {
    fn run(mut self, rx: Receiver<Message>) {
        // Watchers must stay alive for the lifetime of the loop.
        #[cfg(windows)]
        let _watchers = self.start_watchers();

        let mut next_refresh = Instant::now() + WINDOWS_BATTERY_REFRESH;
        let mut next_scan_check = Instant::now() + SCAN_CHECK;
        loop {
            let timeout = self.next_wakeup(next_refresh.min(next_scan_check));
            match rx.recv_timeout(timeout) {
                Ok(message) => self.handle(message),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if Instant::now() >= next_refresh {
                self.refresh_windows_batteries();
                next_refresh = Instant::now() + WINDOWS_BATTERY_REFRESH;
            }
            if Instant::now() >= next_scan_check {
                self.check_scan();
                next_scan_check = Instant::now() + SCAN_CHECK;
            }
            self.tick_capture();
        }
    }

    fn next_wakeup(&self, next_task: Instant) -> Duration {
        let mut wake = next_task;
        if let Some(capture) = &self.capture {
            wake = wake
                .min(capture.ends_at)
                .min(capture.last_report + Duration::from_secs(1));
        }
        wake.saturating_duration_since(Instant::now())
            .max(Duration::from_millis(50))
    }

    #[cfg(windows)]
    fn start_watchers(
        &mut self,
    ) -> (
        Option<budpop_bt::win::DeviceWatcher>,
        Option<budpop_bt::win::GamepadWatcher>,
    ) {
        use budpop_bt::win::{DeviceWatcher, GamepadWatcher};

        self.start_scan();

        let (dev_tx, dev_rx) = mpsc::channel();
        forward(dev_rx, self.tx.clone(), Message::Device);
        let devices = match DeviceWatcher::start(dev_tx) {
            Ok(w) => Some(w),
            Err(e) => {
                self.set_error(format!(
                    "{}: {}",
                    tr(
                        "Cannot watch paired devices",
                        "No se pueden vigilar los dispositivos emparejados"
                    ),
                    e.message()
                ));
                None
            }
        };

        let (pad_tx, pad_rx) = mpsc::channel();
        forward(pad_rx, self.tx.clone(), Message::Gamepad);
        let gamepads = GamepadWatcher::start(pad_tx, self.playstation_full_reports.clone())
            .inspect_err(|e| log::error!("cannot watch controllers: {e}"))
            .ok();

        (devices, gamepads)
    }

    /// Starts listening to advertisements, replacing the previous scan.
    #[cfg(windows)]
    fn start_scan(&mut self) {
        // Stop the old one first.
        self.scan = None;
        self.last_heard = Instant::now();
        let (tx, rx) = mpsc::channel::<RawAdvertisement>();
        forward(rx, self.tx.clone(), Message::Advertisement);
        match budpop_bt::win::AdvertisementWatcher::start(tx) {
            Ok(scan) => {
                self.scan = Some(scan);
                if std::mem::take(&mut self.scan_failed) {
                    self.update_status(|s| s.error = None);
                }
            }
            // Tried again by `check_scan`, but reported once.
            Err(e) if !self.scan_failed => {
                self.scan_failed = true;
                self.set_error(format!(
                    "{}: {}",
                    tr(
                        "Bluetooth scanning is unavailable",
                        "La búsqueda por Bluetooth no está disponible"
                    ),
                    e.message()
                ));
            }
            Err(_) => {}
        }
        self.publish_scanning();
    }

    #[cfg(windows)]
    fn is_scanning(&self) -> bool {
        self.scan.as_ref().is_some_and(|scan| scan.is_running())
    }

    #[cfg(windows)]
    fn publish_scanning(&self) {
        let scanning = self.is_scanning();
        if self.status.lock().unwrap().scanning != scanning {
            self.update_status(|s| s.scanning = scanning);
        }
    }

    /// Windows ends the scan for good when the Bluetooth adapter restarts,
    /// for example after sleep. Without it only the single level known to
    /// Windows is left, so it has to be started again.
    fn check_scan(&mut self) {
        #[cfg(windows)]
        if scan_is_dead(self.is_scanning(), self.last_heard.elapsed()) {
            log::info!("restarting the Bluetooth scan");
            self.start_scan();
        } else {
            self.publish_scanning();
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Advertisement(adv) => self.on_advertisement(adv),
            #[cfg(windows)]
            Message::Device(event) => self.on_device_event(event),
            #[cfg(windows)]
            Message::Resolved { resolved, initial } => self.on_resolved(resolved, initial),
            #[cfg(windows)]
            Message::Gamepad(event) => self.on_gamepad_event(event),
            Message::WindowsBattery { id, level } => {
                if let Some(state) = self.tracker.set_windows_battery(&id, level) {
                    self.publish(state);
                }
            }
            Message::ShowPopup { id, reason } => self.show_popup(&id, reason),
            Message::StartCapture { seconds, reply } => {
                let _ = reply.send(self.start_capture(seconds));
            }
            Message::CaptureNote(text) => {
                if let Some(capture) = &mut self.capture {
                    let _ = capture.writer.note(now_ms(), &text);
                }
            }
        }
    }

    fn on_advertisement(&mut self, adv: RawAdvertisement) {
        self.last_heard = Instant::now();
        if let Some(capture) = &mut self.capture {
            if let Err(e) = capture.writer.write(&adv) {
                log::warn!("capture write failed: {e}");
            }
        }
        for state in self.tracker.on_advertisement(&adv, adv.timestamp_ms) {
            self.publish(state);
        }
    }

    #[cfg(windows)]
    fn on_device_event(&mut self, event: budpop_bt::win::DeviceEvent) {
        use budpop_bt::win::DeviceEvent;
        match event {
            DeviceEvent::Connected { id, initial } => {
                let tx = self.tx.clone();
                thread::spawn(move || match budpop_bt::win::resolve_device(&id) {
                    Ok(resolved) => {
                        let _ = tx.send(Message::Resolved { resolved, initial });
                    }
                    Err(e) => log::warn!("cannot resolve {id}: {e}"),
                });
            }
            DeviceEvent::Disconnected { id } => {
                self.ignored.remove(&id);
                self.containers.remove(&id);
                if self.tracker.on_disconnected(&id).is_some() {
                    self.unpublish(&id);
                    self.note(&format!("disconnected {id}"));
                }
            }
            DeviceEvent::Ready => self.update_status(|s| s.devices_ready = true),
        }
    }

    #[cfg(windows)]
    fn on_gamepad_event(&mut self, event: budpop_bt::GamepadEvent) {
        use budpop_bt::GamepadEvent;
        match event {
            GamepadEvent::Connected { state, initial } => {
                let id = state.id.clone();
                self.publish(state);
                // The battery is already known, so there is nothing to wait for.
                // With a low battery, `publish` has just shown the alert.
                let settings = self.app.state::<AppState>().settings();
                if !initial && settings.show_on_connect && !self.low_battery_alerted.contains(&id) {
                    self.show_popup(&id, PopupReason::Connected);
                }
            }
            GamepadEvent::Updated(state) => self.publish(state),
            GamepadEvent::Disconnected { id } => self.unpublish(&id),
        }
    }

    #[cfg(windows)]
    fn on_resolved(&mut self, resolved: budpop_bt::win::ResolvedDevice, initial: bool) {
        let id = resolved.device.id.clone();
        if !resolved.is_audio {
            self.ignored.insert(id);
            return;
        }
        self.note(&format!(
            "connected \"{}\" vendor={:?} product={:?}",
            resolved.device.name, resolved.device.vendor_id, resolved.device.product_id
        ));
        let state = self.tracker.on_connected(resolved.device, now_ms());
        self.publish(state);

        if let Some(container) = resolved.container_id {
            self.containers.insert(id.clone(), container.clone());
            self.query_windows_battery(id.clone(), container);
        }

        let settings = self.app.state::<AppState>().settings();
        if !initial && settings.show_on_connect {
            let tx = self.tx.clone();
            thread::spawn(move || {
                thread::sleep(POPUP_DELAY);
                let _ = tx.send(Message::ShowPopup {
                    id,
                    reason: PopupReason::Connected,
                });
            });
        }
    }

    #[cfg(windows)]
    fn query_windows_battery(&self, id: String, container: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let level = budpop_bt::win::windows_battery_level(&container);
            let _ = tx.send(Message::WindowsBattery { id, level });
        });
    }

    fn refresh_windows_batteries(&self) {
        #[cfg(windows)]
        for state in self.tracker.all() {
            if matches!(state.source, BatterySource::None | BatterySource::Windows) {
                if let Some(container) = self.containers.get(&state.id) {
                    self.query_windows_battery(state.id.clone(), container.clone());
                }
            }
        }
    }

    fn publish(&mut self, state: HeadsetState) {
        {
            let mut headsets = self.headsets.lock().unwrap();
            match headsets.iter_mut().find(|h| h.id == state.id) {
                Some(existing) => *existing = state.clone(),
                None => headsets.push(state.clone()),
            }
        }
        let _ = self.app.emit(EVENT_HEADSET_UPDATED, &state);
        crate::tray::refresh(&self.app);
        crate::taskbar::refresh(&self.app);
        self.check_low_battery(&state);
    }

    #[cfg(windows)]
    fn unpublish(&mut self, id: &str) {
        self.low_battery_alerted.remove(id);
        self.headsets.lock().unwrap().retain(|h| h.id != id);
        let _ = self.app.emit(EVENT_HEADSET_REMOVED, id);
        crate::tray::refresh(&self.app);
        crate::taskbar::refresh(&self.app);
    }

    fn check_low_battery(&mut self, state: &HeadsetState) {
        let settings = self.app.state::<AppState>().settings();
        let Some(level) = state.lowest_bud_level() else {
            return;
        };
        let charging = state.left.charging || state.right.charging || state.single_charging;
        if level
            > settings
                .low_battery_threshold
                .saturating_add(LOW_BATTERY_RESET_MARGIN)
        {
            self.low_battery_alerted.remove(&state.id);
        } else if settings.low_battery_alert
            && !charging
            && level <= settings.low_battery_threshold
            && self.low_battery_alerted.insert(state.id.clone())
        {
            self.show_popup(&state.id, PopupReason::LowBattery);
        }
    }

    fn show_popup(&self, id: &str, reason: PopupReason) {
        let state = self
            .headsets
            .lock()
            .unwrap()
            .iter()
            .find(|h| h.id == id)
            .cloned();
        let Some(state) = state else { return };
        let settings = self.app.state::<AppState>().settings();
        let payload = PopupPayload::new(state, &settings, reason);
        let app = self.app.clone();
        // Window calls must run on the main thread.
        let _ = self
            .app
            .run_on_main_thread(move || popup::show(&app, payload));
    }

    fn start_capture(&mut self, seconds: u64) -> Result<PathBuf, String> {
        if let Some(active) = self.capture.take() {
            let _ = active.writer.finish();
        }
        let started = now_ms();
        let path = self
            .captures_dir
            .join(format!("capture-{}.jsonl", started / 1000));
        let mut writer = CaptureWriter::create(&path, started).map_err(|e| e.to_string())?;
        let _ = writer.note(started, "capture started");
        for state in self.tracker.all() {
            let _ = writer.note(
                started,
                &format!("already connected \"{}\" ({})", state.name, state.model),
            );
        }
        self.capture = Some(ActiveCapture {
            writer,
            ends_at: Instant::now() + Duration::from_secs(seconds.clamp(5, 600)),
            last_report: Instant::now(),
        });
        self.report_capture();
        Ok(path)
    }

    fn tick_capture(&mut self) {
        let Some(capture) = &self.capture else { return };
        if Instant::now() >= capture.ends_at {
            let capture = self.capture.take().unwrap();
            let count = capture.writer.count();
            match capture.writer.finish() {
                Ok(path) => {
                    let _ = self.app.emit(
                        "capture-finished",
                        serde_json::json!({ "path": path, "records": count }),
                    );
                }
                Err(e) => {
                    self.set_error(format!("{}: {e}", tr("Capture failed", "La captura falló")))
                }
            }
            self.update_status(|s| s.capture = None);
        } else if capture.last_report.elapsed() >= Duration::from_secs(1) {
            self.report_capture();
        }
    }

    fn report_capture(&mut self) {
        let Some(capture) = &mut self.capture else {
            return;
        };
        capture.last_report = Instant::now();
        let info = CaptureStatus {
            path: capture.writer.path().display().to_string(),
            records: capture.writer.count(),
            remaining_secs: capture
                .ends_at
                .saturating_duration_since(Instant::now())
                .as_secs(),
        };
        self.update_status(|s| s.capture = Some(info));
    }

    fn note(&mut self, text: &str) {
        if let Some(capture) = &mut self.capture {
            let _ = capture.writer.note(now_ms(), text);
        }
    }

    fn set_error(&self, error: String) {
        log::error!("{error}");
        self.update_status(|s| s.error = Some(error));
    }

    fn update_status(&self, change: impl FnOnce(&mut EngineStatus)) {
        let snapshot = {
            let mut status = self.status.lock().unwrap();
            change(&mut status);
            status.clone()
        };
        let _ = self.app.emit(EVENT_STATUS, &snapshot);
    }
}

/// Whether the scan must be started again. One that starts right after another
/// ends sometimes claims to be running but never hears anything.
#[cfg_attr(not(windows), allow(dead_code))]
fn scan_is_dead(running: bool, silence: Duration) -> bool {
    !running || silence >= SCAN_SILENCE
}

/// Moves items from a typed channel into the engine channel.
fn forward<T: Send + 'static>(rx: Receiver<T>, tx: Sender<Message>, wrap: fn(T) -> Message) {
    thread::spawn(move || {
        for item in rx {
            if tx.send(wrap(item)).is_err() {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_a_stopped_or_deaf_scan() {
        assert!(!scan_is_dead(true, Duration::from_secs(5)));
        assert!(scan_is_dead(false, Duration::from_secs(5)));
        assert!(scan_is_dead(true, SCAN_SILENCE));
    }
}
