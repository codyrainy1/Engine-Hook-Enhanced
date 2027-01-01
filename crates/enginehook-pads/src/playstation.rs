use crate::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};

#[cfg(any(windows, test))]
pub(crate) mod battery;
#[cfg(any(windows, test))]
pub mod bluetooth;
#[cfg(any(windows, test))]
pub(crate) mod out;
#[cfg(any(windows, test))]
mod trigger;
pub mod touch;

const SONY: u16 = 0x054C;
const DONGLE: u16 = 0x0BA0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sony {
    DualShock4,
    DualSense,
}

impl Sony {
    pub(crate) fn of(vendor: u16, product: u16) -> Option<Sony> {
        match (vendor, product) {
            (SONY, 0x05C4 | 0x09CC | DONGLE) => Some(Sony::DualShock4),
            (SONY, 0x0CE6 | 0x0DF2) => Some(Sony::DualSense),
            _ => None,
        }
    }

    #[cfg(windows)]
    fn full_reports_feature(self) -> u8 {
        match self {
            Sony::DualShock4 => 0x02,
            Sony::DualSense => 0x05,
        }
    }

    #[cfg(windows)]
    fn pairing_feature(self) -> u8 {
        match self {
            Sony::DualShock4 => 0x12,
            Sony::DualSense => 0x09,
        }
    }

    #[cfg(windows)]
    /// A light bar and the shapes on both; triggers that push back on the
    /// DualSense alone. There is no motor in them.
    fn can(self) -> crate::Can {
        crate::Can { light: true, trigger_effects: self == Sony::DualSense, trigger_motors: false, shapes: true }
    }

    fn name(self) -> &'static str {
        match self {
            Sony::DualShock4 => "DualShock 4",
            Sony::DualSense => "DualSense",
        }
    }
}

fn hat(value: u8) -> u32 {
    match value & 0xF {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => RIGHT | DOWN,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => LEFT | UP,
        _ => 0,
    }
}

const BUTTONS: [(usize, u8, u32); 11] = [
    (0, 0x10, X),
    (0, 0x20, A),
    (0, 0x40, B),
    (0, 0x80, Y),
    (1, 0x01, LEFT_SHOULDER),
    (1, 0x02, RIGHT_SHOULDER),
    (1, 0x10, VIEW),
    (1, 0x20, MENU),
    (1, 0x40, LEFT_STICK),
    (1, 0x80, RIGHT_STICK),
    (2, 0x02, VIEW),
];

pub(crate) fn parse(pad: Sony, report: &[u8], bluetooth: bool) -> Option<PadState> {
    let (sticks, triggers, buttons) = match (pad, report.first()?, bluetooth) {
        (Sony::DualSense, 0x01, false) => (1, 5, 8),
        (Sony::DualSense, 0x31, true) => (2, 6, 9),
        (Sony::DualSense, 0x01, true) => (1, 8, 5),
        (Sony::DualShock4, 0x01, _) => (1, 8, 5),
        (Sony::DualShock4, 0x11, _) => (3, 10, 7),
        _ => return None,
    };
    if report.len() < sticks + 4 || report.len() < triggers + 2 || report.len() < buttons + 3 {
        return None;
    }
    let bytes = &report[buttons..buttons + 3];
    let axis = |v: u8| ((f32::from(v) - 127.5) / 127.5).clamp(-1.0, 1.0);
    Some(PadState {
        buttons: BUTTONS
            .iter()
            .filter(|&&(byte, mask, _)| bytes[byte] & mask != 0)
            .fold(hat(bytes[0]), |all, &(_, _, bit)| all | bit),
        left_trigger: f32::from(report[triggers]) / 255.0,
        right_trigger: f32::from(report[triggers + 1]) / 255.0,
        left_x: axis(report[sticks]),
        left_y: -axis(report[sticks + 1]),
        right_x: axis(report[sticks + 2]),
        right_y: -axis(report[sticks + 3]),
    })
}

fn mac(pairing: &[u8]) -> Option<[u8; 6]> {
    let mac: [u8; 6] = pairing.get(1..7)?.try_into().ok()?;
    (mac != [0; 6]).then_some(mac)
}

fn serial_mac(serial: &str) -> Option<[u8; 6]> {
    let digits: Vec<u8> = serial
        .bytes()
        .filter(|c| !matches!(c, b':' | b'-'))
        .map(|c| char::from(c).to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    if digits.len() != 12 {
        return None;
    }
    let mut mac = [0u8; 6];
    for (byte, pair) in mac.iter_mut().rev().zip(digits.chunks(2)) {
        *byte = pair[0] << 4 | pair[1];
    }
    (mac != [0; 6]).then_some(mac)
}

fn dongle_empty(report: &[u8]) -> bool {
    report.len() >= 64 && report[0] == 0x01 && report[31] & 0x04 != 0
}

#[cfg(windows)]
pub(crate) use host::{battery, can, hid_paths, look_into, order, pads_into, rumble, stop};
#[cfg(windows)]
pub use host::Stream;

#[cfg(windows)]
pub fn present() -> bool {
    crate::settings::sony() != crate::settings::Mode::Off
        && hid_paths()
            .iter()
            .any(|path| in_path(&String::from_utf16_lossy(path)).is_some())
}

/// Whether a PlayStation pad is attached, read by us or not: another program may hand
/// its buttons on as an Xbox pad's. Looked at when a device comes or goes
/// ([`crate::scan`]), never by the caller: a look can take tens of milliseconds.
#[cfg(windows)]
pub fn attached() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ATTACHED: AtomicBool = AtomicBool::new(false);
    fn look() -> bool {
        let there = hid_paths().iter().any(|path| in_path(&String::from_utf16_lossy(path)).is_some());
        ATTACHED.store(there, Ordering::Relaxed);
        false
    }
    static STARTED: std::sync::LazyLock<()> = std::sync::LazyLock::new(|| crate::scan::want(look));
    std::sync::LazyLock::force(&STARTED);
    ATTACHED.load(Ordering::Relaxed)
}

/// Whether a DualSense is attached and the PlayStation pad family is enabled.
/// Unlike [`present`], a DualShock 4 alone does not count: it has no
/// audio-driven haptics to replace the rumble tracks with.
#[cfg(windows)]
pub fn dualsense_present() -> bool {
    crate::settings::sony() != crate::settings::Mode::Off
        && hid_paths()
            .iter()
            .any(|path| in_path(&String::from_utf16_lossy(path)) == Some(Sony::DualSense))
}

pub(crate) fn in_path(path: &str) -> Option<Sony> {
    let path = path.to_ascii_lowercase();
    let hex = |key: &str| -> Option<u16> {
        let at = path.find(key)? + key.len();
        u16::from_str_radix(path.get(at..at + 4)?, 16).ok()
    };
    let vendor = hex("vid_").or_else(|| hex("vid&0002"))?;
    let product = hex("pid_").or_else(|| hex("pid&"))?;
    Sony::of(vendor, product)
}

#[cfg(windows)]
mod host {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS, HidD_FreePreparsedData,
        HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid, HidD_GetPreparsedData,
        HidD_GetSerialNumberString, HidP_GetCaps,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::IO::{
        CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
    };
    use windows_sys::Win32::System::Threading::CreateEventW;

    use crate::motors::Motors;
    use crate::battery::Battery;
    use super::out::Out;
    use super::{DONGLE, PadState, SONY, Sony, dongle_empty, mac, parse, serial_mac};

    const QUIET_MS: u32 = 500;

    const WRITE_MS: u32 = 100;

    struct Pad {
        id: u64,
        kind: Sony,
        path: Vec<u16>,
        mac: Option<[u8; 6]>,
        state: Option<PadState>,
        /// What the pad is to do, for its reader to write.
        out: Out,
        /// As its last full report said it.
        battery: Option<Battery>,
        bluetooth: bool,
        /// Headphones are in its jack (known over Bluetooth alone).
        headphones: bool,
    }

    static PADS: Mutex<Vec<Pad>> = Mutex::new(Vec::new());

    fn lock() -> std::sync::MutexGuard<'static, Vec<Pad>> {
        PADS.lock().unwrap_or_else(crate::kept)
    }

    static TWINS: Mutex<Vec<(Vec<u16>, [u8; 6])>> = Mutex::new(Vec::new());

    #[cfg(test)]
    pub(crate) fn pads() -> Vec<(u64, PadState)> {
        let mut out = Vec::new();
        pads_into(&mut out);
        out
    }

    /// Appends the connected pads' latest states to `out`; the poll passes
    /// a buffer it reuses, so a connected pad costs no allocation per poll.
    pub(crate) fn pads_into(out: &mut Vec<(u64, PadState)>) {
        LOOKED_AT.store(false, Ordering::Relaxed);
        states_into(out);
    }

    /// The same for pads another program may hand on to us: nothing is written
    /// to them, for their light and triggers are that program's.
    pub(crate) fn look_into(out: &mut Vec<(u64, PadState)>) {
        LOOKED_AT.store(true, Ordering::Relaxed);
        states_into(out);
    }

    /// The pads are only looked at ([`look_into`]).
    static LOOKED_AT: AtomicBool = AtomicBool::new(false);

    fn states_into(out: &mut Vec<(u64, PadState)>) {
        static STARTED: LazyLock<()> = LazyLock::new(|| crate::scan::want(scan));
        LazyLock::force(&STARTED);
        out.extend(lock().iter().filter_map(|pad| Some((pad.id, pad.state?))));
    }

    pub(crate) fn battery(id: u64) -> Option<Battery> {
        lock().iter().find(|pad| pad.id == id)?.battery
    }

    /// What the pad `id` can do; nothing when it is gone.
    pub(crate) fn can(id: u64) -> crate::Can {
        lock().iter().find(|pad| pad.id == id).map_or(crate::Can::default(), |pad| pad.kind.can())
    }

    /// Hands the pad `id` its orders; its reader writes what changed.
    pub(crate) fn order(id: u64, orders: crate::orders::Orders) {
        if let Some(pad) = lock().iter_mut().find(|pad| pad.id == id) {
            pad.out.light = super::out::shown(crate::settings::light(), orders.light, crate::settings::title_light());
            pad.out.triggers = if crate::settings::trigger_effects() {
                let strength = crate::settings::trigger_strength();
                let boost = crate::settings::trigger_boost();
                orders.triggers.map(|effect| effect.with_feel(strength, boost))
            } else {
                Default::default()
            };
        }
    }

    /// The grip motors of the pad `id`. A trigger here has effects, no motor:
    /// the title's level for one goes nowhere, as in its PS5 build.
    pub(crate) fn rumble(id: u64, motors: Motors) {
        if let Some(pad) = lock().iter_mut().find(|pad| pad.id == id) {
            pad.out.motors = motors.grips();
            if pad.kind == Sony::DualSense {
                // While haptic audio streams, the adapter plays these as a hum.
                crate::haptics::set_motors(motors.low, motors.high);
            }
        }
    }

    /// Stops every motor and frees every trigger; whether one was running
    /// or held, so that the caller gives the readers the time to write it.
    pub(crate) fn stop() -> bool {
        let mut pads = lock();
        let mut any = false;
        for pad in pads.iter_mut() {
            let still = Out { light: pad.out.light, ..Out::default() };
            any |= std::mem::replace(&mut pad.out, still) != still;
        }
        if any {
            crate::haptics::set_motors(0, 0);
        }
        any
    }

    struct Reports {
        input: Vec<u8>,
        feature: Vec<u8>,
        output: usize,
    }

    impl Reports {
        fn for_device(handle: HANDLE) -> Option<Self> {
            let mut data = 0;
            if unsafe { HidD_GetPreparsedData(handle, &mut data) } == 0 {
                return None;
            }
            let mut caps = HIDP_CAPS::default();
            let status = unsafe { HidP_GetCaps(data, &mut caps) };
            unsafe { HidD_FreePreparsedData(data) };
            if status != HIDP_STATUS_SUCCESS
                || caps.InputReportByteLength == 0
                || caps.FeatureReportByteLength == 0
            {
                return None;
            }
            Some(Self {
                input: vec![0; usize::from(caps.InputReportByteLength)],
                feature: vec![0; usize::from(caps.FeatureReportByteLength)],
                output: usize::from(caps.OutputReportByteLength),
            })
        }
    }

    fn feature(handle: HANDLE, id: u8, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        buffer[0] = id;
        unsafe { HidD_GetFeature(handle, buffer.as_mut_ptr().cast(), buffer.len() as u32) != 0 }
    }

    fn full_reports(handle: HANDLE, pad: Sony, buffer: &mut [u8]) -> bool {
        feature(handle, pad.full_reports_feature(), buffer)
    }

    fn address(handle: HANDLE, pad: Sony, bluetooth: bool, buffer: &mut [u8]) -> Option<[u8; 6]> {
        if pad == Sony::DualShock4 && bluetooth {
            let mut serial = [0u16; 128];
            let ok = unsafe {
                HidD_GetSerialNumberString(
                    handle,
                    serial.as_mut_ptr().cast(),
                    size_of_val(&serial) as u32,
                )
            };
            let end = serial.iter().position(|&c| c == 0).unwrap_or(serial.len());
            return (ok != 0)
                .then(|| serial_mac(&String::from_utf16_lossy(&serial[..end])))
                .flatten();
        }
        feature(handle, pad.pairing_feature(), buffer)
            .then(|| mac(buffer))
            .flatten()
    }

    fn write(handle: HANDLE, event: HANDLE, report: &[u8]) -> bool {
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = event;
        let mut put = 0;
        let started = unsafe {
            WriteFile(
                handle,
                report.as_ptr(),
                report.len() as u32,
                std::ptr::null_mut(),
                &mut overlapped,
            )
        };
        if started == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
            return false;
        }
        if unsafe { GetOverlappedResultEx(handle, &overlapped, &mut put, WRITE_MS, 0) } != 0 {
            return true;
        }
        unsafe {
            CancelIoEx(handle, &overlapped);
            GetOverlappedResult(handle, &overlapped, &mut put, 1);
        }
        false
    }

    /// A report on its way to a pad while its reader goes on reading. Windows
    /// writes and reads at the same place in memory until it has ended, so both
    /// stay where they are.
    struct Letter {
        overlapped: Box<OVERLAPPED>,
        report: Vec<u8>,
        event: HANDLE,
        since: Option<Instant>,
    }

    impl Letter {
        fn new(event: HANDLE) -> Letter {
            Letter { overlapped: Box::new(unsafe { std::mem::zeroed() }), report: Vec::new(), event, since: None }
        }

        fn on_its_way(&self) -> bool {
            self.since.is_some()
        }

        /// Whether it was taken. Only when none is on its way.
        fn send(&mut self, handle: HANDLE, report: Vec<u8>) -> bool {
            self.report = report;
            *self.overlapped = unsafe { std::mem::zeroed() };
            self.overlapped.hEvent = self.event;
            let taken = unsafe {
                WriteFile(handle, self.report.as_ptr(), self.report.len() as u32, std::ptr::null_mut(), &mut *self.overlapped)
            } != 0
                || unsafe { GetLastError() } == ERROR_IO_PENDING;
            self.since = taken.then(Instant::now);
            taken
        }

        /// How the one on its way ended, once, and how long it took; it is
        /// given up after [`WRITE_MS`]. Never waits for it otherwise.
        fn ended(&mut self, handle: HANDLE) -> Option<(bool, Duration)> {
            let took = self.since?.elapsed();
            let mut put = 0;
            if unsafe { GetOverlappedResult(handle, &*self.overlapped, &mut put, 0) } != 0 {
                self.since = None;
                return Some((true, took));
            }
            if unsafe { GetLastError() } == ERROR_IO_INCOMPLETE && took < Duration::from_millis(WRITE_MS.into()) {
                return None;
            }
            Some((self.given_up(handle), took))
        }

        /// Nothing of it is in use after this. Whether it went out all the same.
        fn given_up(&mut self, handle: HANDLE) -> bool {
            if self.since.take().is_none() {
                return false;
            }
            let mut put = 0;
            unsafe {
                CancelIoEx(handle, &*self.overlapped);
                GetOverlappedResult(handle, &*self.overlapped, &mut put, 1) != 0
            }
        }
    }

    /// What a minute with the pad was like, for the log: late input shows here.
    struct Minute {
        since: Instant,
        last: Option<Instant>,
        reports: u32,
        gap: Duration,
        sent: u32,
        slowest: Duration,
    }

    impl Minute {
        fn new() -> Minute {
            Minute { since: Instant::now(), last: None, reports: 0, gap: Duration::ZERO, sent: 0, slowest: Duration::ZERO }
        }

        fn report(&mut self, pad: &'static str, bluetooth: bool) {
            let now = Instant::now();
            self.gap = self.gap.max(self.last.replace(now).map_or(Duration::ZERO, |last| now - last));
            self.reports += 1;
            if now - self.since < Duration::from_secs(60) {
                return;
            }
            tracing::info!(
                pad,
                bluetooth,
                reports = self.reports,
                longest_gap_ms = self.gap.as_millis() as u64,
                sent = self.sent,
                slowest_send_ms = self.slowest.as_millis() as u64,
                "PlayStation pad, last 60 s: what it told and was told"
            );
            *self = Minute { last: self.last, ..Minute::new() };
        }
    }

    /// A DualSense on Bluetooth, opened once more to send it haptics and
    /// sound: Windows queues these beside its reader's own reports.
    pub struct Stream {
        id: u64,
        handle: HANDLE,
        event: HANDLE,
        length: usize,
    }

    // SAFETY: a file and an event handle of its own, used by whoever holds it.
    unsafe impl Send for Stream {}

    impl Stream {
        /// The first one connected; `None` without any.
        pub fn open() -> Option<Stream> {
            let (id, path) = lock()
                .iter()
                .find(|pad| pad.kind == Sony::DualSense && pad.bluetooth && pad.state.is_some())
                .map(|pad| (pad.id, pad.path.clone()))?;
            let (handle, reports, _, _) = open(&path)?;
            // SAFETY: an unnamed event of ours.
            let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
            let stream = Stream { id, handle, event, length: reports.output };
            (!event.is_null() && reports.output != 0).then_some(stream)
        }

        /// What Windows takes as one output report of this pad.
        pub fn length(&self) -> usize {
            self.length
        }

        pub fn headphones(&self) -> bool {
            lock().iter().any(|pad| pad.id == self.id && pad.headphones)
        }

        pub fn connected(&self) -> bool {
            lock().iter().any(|pad| pad.id == self.id)
        }

        /// Whether the report went out.
        pub fn send(&self, report: &[u8]) -> bool {
            write(self.handle, self.event, report)
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: both are this stream's alone.
            unsafe {
                if !self.event.is_null() {
                    CloseHandle(self.event);
                }
                CloseHandle(self.handle);
            }
        }
    }

    fn scan() -> bool {
        let mut silent = false;
        let paths = hid_paths();
        {
            let pads = lock();
            TWINS
                .lock()
                .unwrap_or_else(crate::kept)
                .retain(|(path, mac)| {
                    paths.contains(path) && pads.iter().any(|pad| pad.mac == Some(*mac))
                });
        }
        for path in paths {
            let lower = String::from_utf16_lossy(&path).to_ascii_lowercase();
            if !lower.contains("054c") {
                continue;
            }
            if lock().iter().any(|pad| pad.path == path)
                || TWINS
                    .lock()
                    .unwrap_or_else(crate::kept)
                    .iter()
                    .any(|(twin, _)| *twin == path)
            {
                continue;
            }
            let Some((handle, mut reports, pad, dongle)) = open(&path) else {
                silent = true;
                continue;
            };
            let bluetooth = lower.contains("{00001124-") || reports.input.len() > 64;
            let link = Link {
                pad,
                dongle,
                bluetooth,
            };
            let name = pad.name();
            if !full_reports(handle, pad, &mut reports.feature) {
                tracing::debug!(pad = name, "PlayStation pad listed but not answering");
                unsafe { CloseHandle(handle) };
                silent = true;
                continue;
            }
            let mac = address(handle, pad, bluetooth, &mut reports.feature);
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let id = {
                let mut pads = lock();
                let twin = mac.is_some() && pads.iter().any(|pad| pad.mac == mac);
                (!twin).then(|| {
                    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                    pads.push(Pad {
                        id,
                        kind: pad,
                        path: path.clone(),
                        mac,
                        state: None,
                        out: Out { light: crate::settings::light(), ..Out::default() },
                        battery: None,
                        bluetooth,
                        headphones: false,
                    });
                    id
                })
            };
            let Some(id) = id else {
                tracing::info!(pad = name, bluetooth, "PlayStation pad already open over the other transport");
                if let Some(mac) = mac {
                    TWINS
                        .lock()
                        .unwrap_or_else(crate::kept)
                        .push((path, mac));
                }
                unsafe { CloseHandle(handle) };
                continue;
            };
            tracing::info!(pad = name, bluetooth, "PlayStation pad connected");
            let raw = handle as usize;
            if let Err(error) = std::thread::Builder::new()
                .name("PlayStation pad reader".into())
                .spawn(move || read(raw as HANDLE, id, link, reports))
            {
                lock().retain(|pad| pad.id != id);
                unsafe { CloseHandle(handle) };
                tracing::warn!(%error, "could not start a PlayStation pad reader");
            }
        }
        silent
    }

    #[derive(Clone, Copy)]
    struct Link {
        pad: Sony,
        dongle: bool,
        bluetooth: bool,
    }

    fn read(handle: HANDLE, id: u64, link: Link, mut reports: Reports) {
        let Link {
            pad: kind,
            dongle,
            bluetooth,
        } = link;
        let set = |state: Option<PadState>| {
            lock().iter_mut().find(|pad| pad.id == id).map(|pad| {
                pad.state = state;
                pad.out
            })
        };
        let (event, wrote) = unsafe {
            (
                CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()),
                CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()),
            )
        };
        // What the pad does before anything is written to it, as far as known
        // here: nothing runs, and its light is its own.
        let (mut sent, mut wanted) = (Out::default(), Out::default());
        // Whether the pad's own glow is ended, so that a colour shows.
        let mut light_started = false;
        // When a report last changed the light.
        let mut lit: Option<Instant> = None;
        let mut battery = None;
        let mut headphones = false;
        let (touchpad, mut trail) = (crate::settings::touchpad(), super::touch::Trail::default());
        let mut write_failed = false;
        // The pad is read while a report goes out to it: one that waited would
        // leave its input lying for as long. What the one on its way says;
        // `None`: it ends the pad's own glow.
        let (mut letter, mut says) = (Letter::new(wrote), None::<Out>);
        let mut minute = Minute::new();
        let (mut attempts, mut tried) = (super::out::Attempts::default(), None::<Instant>);
        let why = 'pad: loop {
            if event.is_null() {
                break 'pad "no event";
            }
            if crate::scan::resting() {
                break 'pad "nobody reads the pads";
            }
            // The haptic stream (USB audio or Bluetooth reports) owns the DualSense's grip actuators while it is
            // streaming; toggle the output mode in the report as it starts/ends.
            wanted.haptics = kind == Sony::DualSense && crate::haptics::streaming_over(bluetooth);
            // Where the pad's sound goes is told only to a pad that got sound.
            if kind == Sony::DualSense && bluetooth {
                let speaker = wanted.haptics && crate::haptics::bluetooth_speaker();
                if speaker || wanted.speaker.is_some() {
                    wanted.speaker = Some(speaker);
                }
            }
            let mut failed = false;
            if let Some((went, took)) = letter.ended(handle) {
                match says.take() {
                    Some(out) if went => sent = out,
                    None if went => light_started = true,
                    _ => {}
                }
                failed = !went;
                attempts.went(went);
                minute.sent += 1;
                minute.slowest = minute.slowest.max(took);
            }
            if wanted != sent
                && !letter.on_its_way()
                && !LOOKED_AT.load(Ordering::Relaxed)
                && reports.output > 0
                && !wrote.is_null()
                && super::out::due(&sent, &wanted, lit.map(|lit| lit.elapsed()))
                && attempts.may(tried.map(|tried| tried.elapsed()))
            {
                if wanted.light != sent.light {
                    lit = Some(Instant::now());
                }
                // What did not go out is not done: it stays due. A colour under
                // the pad's own glow would not show, so it waits for that report.
                let start = match wanted.light.is_some() && !light_started {
                    true => super::out::light_start(kind, bluetooth, reports.output),
                    false => None,
                };
                light_started |= wanted.light.is_some() && start.is_none();
                says = start.is_none().then_some(wanted);
                let report = start.unwrap_or_else(|| super::out::report(kind, bluetooth, reports.output, &wanted));
                if !letter.send(handle, report) {
                    says = None;
                    failed = true;
                    attempts.went(false);
                }
                tried = Some(Instant::now());
            }
            if failed && !write_failed {
                write_failed = true;
                tracing::info!(
                    pad = kind.name(),
                    bluetooth,
                    "a report to a PlayStation pad did not go out; it is tried again"
                );
            }
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            overlapped.hEvent = event;
            let mut got = 0;
            let started = unsafe {
                ReadFile(
                    handle,
                    reports.input.as_mut_ptr(),
                    reports.input.len() as u32,
                    std::ptr::null_mut(),
                    &mut overlapped,
                )
            };
            if started == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
                break 'pad "read failed";
            }
            loop {
                let done =
                    unsafe { GetOverlappedResultEx(handle, &overlapped, &mut got, QUIET_MS, 0) };
                if done != 0 {
                    if got == 0 {
                        break 'pad "read nothing";
                    }
                    break;
                }
                if unsafe { GetLastError() } != WAIT_TIMEOUT {
                    break 'pad "read failed";
                }
                set(None);
                if !full_reports(handle, kind, &mut reports.feature) {
                    unsafe {
                        CancelIoEx(handle, &overlapped);
                        GetOverlappedResult(handle, &overlapped, &mut got, 1);
                    }
                    break 'pad "not answering";
                }
            }
            minute.report(kind.name(), bluetooth);
            let report = &reports.input[..got as usize];
            // The lock is taken for it only when the level changes.
            let level = if dongle && dongle_empty(report) {
                None
            } else {
                super::battery::sony(kind, report, bluetooth)
            };
            if level != battery {
                battery = level;
                if let Some(pad) = lock().iter_mut().find(|pad| pad.id == id) {
                    pad.battery = level;
                }
            }
            if bluetooth && kind == Sony::DualSense && report.first() == Some(&0x31) {
                let now = super::bluetooth::headphones(report);
                if now != headphones {
                    headphones = now;
                    if let Some(pad) = lock().iter_mut().find(|pad| pad.id == id) {
                        pad.headphones = now;
                    }
                }
            }
            if touchpad && let Some(finger) = super::touch::finger(kind, report, bluetooth) {
                super::touch::went(trail.step(finger));
            }
            let state = if dongle && dongle_empty(report) {
                Some(None)
            } else {
                parse(kind, report, bluetooth).map(Some)
            };
            if let Some(state) = state
                && let Some(asked) = set(state)
            {
                // The speaker's path is this reader's, not the title's.
                wanted = Out { speaker: wanted.speaker, ..asked };
            }
        };
        tracing::info!(
            why,
            pad = kind.name(),
            bluetooth,
            "PlayStation pad disconnected"
        );
        lock().retain(|pad| pad.id != id);
        letter.given_up(handle);
        unsafe {
            for event in [event, wrote] {
                if !event.is_null() {
                    CloseHandle(event);
                }
            }
            CloseHandle(handle);
        }
    }

    fn open(path: &[u16]) -> Option<(HANDLE, Reports, Sony, bool)> {
        let mut name = path.to_vec();
        name.push(0);
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut attributes = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        let ours = (unsafe { HidD_GetAttributes(handle, &mut attributes) } != 0)
            .then(|| Sony::of(attributes.VendorID, attributes.ProductID))
            .flatten();
        if let Some(pad) = ours
            && let Some(reports) = Reports::for_device(handle)
        {
            let dongle = attributes.VendorID == SONY && attributes.ProductID == DONGLE;
            return Some((handle, reports, pad, dongle));
        }
        unsafe { CloseHandle(handle) };
        None
    }

    pub(crate) fn hid_paths() -> Vec<Vec<u16>> {
        let mut paths = Vec::new();
        unsafe {
            let mut guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut guid);
            let set = SetupDiGetClassDevsW(
                &guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if set == INVALID_HANDLE_VALUE as isize {
                return paths;
            }
            for index in 0.. {
                let mut interface = SP_DEVICE_INTERFACE_DATA {
                    cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    ..std::mem::zeroed()
                };
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut interface)
                    == 0
                {
                    break;
                }
                let mut size = 0;
                SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    std::ptr::null_mut(),
                    0,
                    &mut size,
                    std::ptr::null_mut(),
                );
                if size == 0 {
                    continue;
                }
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let detail = buffer
                    .as_mut_ptr()
                    .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    detail,
                    size,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }
                let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
                let room = (size as usize
                    - std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath))
                    / 2;
                let wide = std::slice::from_raw_parts(start, room);
                let end = wide.iter().position(|&c| c == 0).unwrap_or(room);
                paths.push(wide[..end].to_vec());
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        paths
    }

    /// A pipe stands for the pad: what is sent waits until somebody reads it.
    #[test]
    fn a_report_goes_out_while_the_pad_is_read_and_one_nobody_takes_is_given_up() {
        use windows_sys::Win32::System::Pipes::CreateNamedPipeW;
        let name: Vec<u16> = format!(r"\\.\pipe\enginehook-pad-{}", std::process::id()).encode_utf16().chain([0]).collect();
        // SAFETY: a name with an end; handles of this test's own, closed at its end.
        unsafe {
            // (Both ways, one at a time, no room to keep anything.)
            let pad = CreateNamedPipeW(name.as_ptr(), 3 | FILE_FLAG_OVERLAPPED, 0, 1, 0, 0, 0, std::ptr::null());
            let other = CreateFileW(name.as_ptr(), GENERIC_READ, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
            assert!(pad != INVALID_HANDLE_VALUE && other != INVALID_HANDLE_VALUE);
            let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            let mut letter = Letter::new(event);
            assert!(letter.ended(pad).is_none() && !letter.on_its_way());

            assert!(letter.send(pad, vec![7; 78]));
            assert!(letter.ended(pad).is_none() && letter.on_its_way(), "nobody took it yet");
            let (mut got, mut bytes) = (0, [0u8; 78]);
            assert!(ReadFile(other, bytes.as_mut_ptr(), 78, &mut got, std::ptr::null_mut()) != 0);
            assert_eq!((got, bytes), (78, [7; 78]));
            let until = Instant::now() + Duration::from_secs(5);
            let went = loop {
                match letter.ended(pad) {
                    Some((went, _)) => break went,
                    None => assert!(Instant::now() < until),
                }
            };
            assert!(went && !letter.on_its_way());

            assert!(letter.send(pad, vec![1; 78]));
            let (mut longest, begun) = (Duration::ZERO, Instant::now());
            let went = loop {
                let look = Instant::now();
                let ended = letter.ended(pad);
                if let Some((went, _)) = ended {
                    break went;
                }
                longest = longest.max(look.elapsed());
                assert!(begun.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(1));
            };
            assert!(!went && !letter.on_its_way() && begun.elapsed() >= Duration::from_millis(WRITE_MS.into()));
            assert!(longest < Duration::from_millis(50), "the reader waited {longest:?}");
            for handle in [event, other, pad] {
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_playstation_pad_is_found_by_its_device_path() {
        use super::{Sony, in_path};
        let usb = r"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1a2b3c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let bluetooth = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#9&2b3c4d&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let edge = r"\\?\HID#VID_054C&PID_0DF2#7&aa&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let ds4 = r"\\?\HID#VID_054C&PID_09CC#7&bb&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let xbox =
            r"\\?\HID#VID_045E&PID_0B13&IG_00#7&cc&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let sony_other =
            r"\\?\HID#VID_054C&PID_1234#7&dd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(in_path(usb), Some(Sony::DualSense));
        assert_eq!(in_path(bluetooth), Some(Sony::DualSense));
        assert_eq!(in_path(edge), Some(Sony::DualSense));
        assert_eq!(in_path(ds4), Some(Sony::DualShock4));
        assert_eq!(in_path(xbox), None);
        assert_eq!(in_path(sony_other), None);
        let headphones = r"\\?\hid#{0000111e-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0d58#a&2&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(in_path(headphones), None);
        assert_eq!(in_path("no ids here"), None);
    }

    use super::*;

    #[test]
    fn the_pairing_report_holds_the_address() {
        let mut pairing = [0u8; 20];
        pairing[0] = 0x09;
        pairing[1..7].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        assert_eq!(mac(&pairing), Some([1, 2, 3, 4, 5, 6]));
        assert_eq!(mac(&[0x09; 1]), None);
        assert_eq!(mac(&[0x09, 0, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn a_usb_report_reads_as_a_pad() {
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[1..5].copy_from_slice(&[0, 255, 128, 128]);
        report[5] = 255;
        report[8] = 0x20 | 2;
        report[9] = 0x20 | 0x01;
        let pad = parse(Sony::DualSense, &report, false).unwrap();
        assert_eq!(pad.buttons, A | RIGHT | MENU | LEFT_SHOULDER);
        assert_eq!(
            (pad.left_x, pad.left_y, pad.left_trigger),
            (-1.0, -1.0, 1.0)
        );
        assert!(pad.right_x.abs() < 0.01 && pad.right_y.abs() < 0.01);
    }

    #[test]
    fn bluetooth_reports_read_one_byte_further_in() {
        let mut report = [0u8; 78];
        report[0] = 0x31;
        report[2..6].copy_from_slice(&[128, 0, 255, 128]);
        report[7] = 255;
        report[9] = 0x80 | 8;
        let pad = parse(Sony::DualSense, &report, true).unwrap();
        assert_eq!(pad.buttons, Y);
        assert_eq!(
            (pad.left_y, pad.right_x, pad.right_trigger),
            (1.0, 1.0, 1.0)
        );
        assert_eq!(parse(Sony::DualSense, &report, false), None);
    }

    #[test]
    fn the_short_bluetooth_report_reads_too() {
        let mut report = [0u8; 78];
        report[0] = 0x01;
        report[1..5].copy_from_slice(&[128; 4]);
        report[5] = 0x40 | 4;
        report[7] = 0x02;
        report[8] = 128;
        let pad = parse(Sony::DualSense, &report, true).unwrap();
        assert_eq!(pad.buttons, B | DOWN | VIEW);
        assert!((pad.left_trigger - 0.5).abs() < 0.01);
    }

    fn dualsense_usb(sticks: [u8; 4], triggers: [u8; 2], buttons: [u8; 3]) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&sticks);
        r[5..7].copy_from_slice(&triggers);
        r[8..11].copy_from_slice(&buttons);
        r
    }

    fn at_rest(v: f32) -> bool {
        v.abs() < 0.01
    }

    #[test]
    fn a_dualsense_on_usb_reads_as_a_console_pad() {
        let r = dualsense_usb([0, 0, 128, 128], [255, 0], [0x20 | 5, 0x02 | 0x20, 0]);
        let pad = parse(Sony::DualSense, &r, false).unwrap();
        assert_eq!(pad.buttons, A | RIGHT_SHOULDER | MENU | DOWN | LEFT);
        assert_eq!((pad.left_x, pad.left_y), (-1.0, 1.0));
        assert!(at_rest(pad.right_x) && at_rest(pad.right_y));
        assert_eq!((pad.left_trigger, pad.right_trigger), (1.0, 0.0));
    }

    #[test]
    fn a_dualsense_on_bluetooth_reads_in_both_report_forms() {
        let usb = dualsense_usb([255, 255, 0, 255], [0, 128], [0x80 | 8, 0x40, 0x02]);
        let mut full = vec![0x31, 0x00];
        full.extend(&usb[1..]);
        full.resize(78, 0);
        let pad = parse(Sony::DualSense, &full, true).unwrap();
        assert_eq!(pad, parse(Sony::DualSense, &usb, false).unwrap());
        assert_eq!(pad.buttons, Y | LEFT_STICK | VIEW);
        assert_eq!(
            (pad.left_x, pad.left_y, pad.right_x, pad.right_y),
            (1.0, -1.0, -1.0, -1.0)
        );
        let short = [0x01, 128, 128, 128, 128, 0x10, 0x01, 0, 0, 255];
        let pad = parse(Sony::DualSense, &short, true).unwrap();
        assert_eq!(pad.buttons, X | UP | LEFT_SHOULDER);
        assert_eq!(pad.right_trigger, 1.0);
    }

    #[test]
    fn a_dualshock_4_reads_on_usb_and_bluetooth() {
        let mut usb = vec![0u8; 64];
        usb[0] = 0x01;
        usb[1..5].copy_from_slice(&[128, 128, 255, 0]);
        usb[5] = 0x40 | 2;
        usb[6] = 0x10 | 0x80;
        usb[7] = 0x02;
        usb[8] = 0;
        usb[9] = 255;
        let pad = parse(Sony::DualShock4, &usb, false).unwrap();
        assert_eq!(pad.buttons, B | RIGHT | VIEW | RIGHT_STICK);
        assert_eq!(
            (pad.right_x, pad.right_y, pad.right_trigger),
            (1.0, 1.0, 1.0)
        );
        assert!(at_rest(pad.left_x) && at_rest(pad.left_y) && pad.left_trigger == 0.0);
        assert_eq!(parse(Sony::DualShock4, &usb[..10], true), Some(pad));
        let mut bt = vec![0x11, 0xC0, 0x00];
        bt.extend(&usb[1..]);
        bt.resize(547, 0);
        assert_eq!(parse(Sony::DualShock4, &bt, true), Some(pad));
        assert_eq!(parse(Sony::DualShock4, &[0x05, 0, 0], false), None);
        assert_eq!(parse(Sony::DualShock4, &usb[..9], false), None);
        assert_eq!(parse(Sony::DualSense, &[], false), None);
        assert_eq!(parse(Sony::DualSense, &bt, true), None);
        assert_eq!(parse(Sony::DualShock4, &[0x31; 78], true), None);
    }

    #[test]
    fn the_adapter_without_a_pad_reads_as_no_pad() {
        let mut report = [0u8; 64];
        report[0] = 0x01;
        assert!(!dongle_empty(&report));
        report[31] = 0x04;
        assert!(dongle_empty(&report));
        assert!(!dongle_empty(&report[..32]));
    }

    #[test]
    fn a_bluetooth_serial_number_holds_the_address_last_byte_first() {
        let pairing = Some([0x56, 0x34, 0x12, 0xEF, 0xCD, 0xAB]);
        assert_eq!(serial_mac("abcdef123456"), pairing);
        assert_eq!(serial_mac("AB:CD:EF:12:34:56"), pairing);
        assert_eq!(serial_mac("ab-cd-ef-12-34-56"), pairing);
        assert_eq!(serial_mac("000000000000"), None);
        assert_eq!(serial_mac("abcdef12345"), None);
        assert_eq!(serial_mac("abcdef1234567"), None);
        assert_eq!(serial_mac("Wireless Controller"), None);
        assert_eq!(serial_mac(""), None);
    }

    #[test]
    fn sony_pads_are_known_by_vendor_and_product() {
        assert_eq!(Sony::of(0x054C, 0x0CE6), Some(Sony::DualSense));
        assert_eq!(Sony::of(0x054C, 0x0DF2), Some(Sony::DualSense));
        assert_eq!(Sony::of(0x054C, 0x05C4), Some(Sony::DualShock4));
        assert_eq!(Sony::of(0x054C, 0x09CC), Some(Sony::DualShock4));
        assert_eq!(Sony::of(0x054C, 0x0BA0), Some(Sony::DualShock4));
        assert_eq!(Sony::of(0x054C, 0x0268), None);
        assert_eq!(Sony::of(0x045E, 0x0B12), None);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs a pad: cargo test -p enginehook-hle connected_playstation_pads -- --ignored --nocapture"]
    fn connected_playstation_pads() {
        use super::host::pads;
        use crate::motors::Motors;
        use std::time::{Duration, Instant};
        let found = Instant::now();
        while pads().is_empty() && found.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let ids: Vec<u64> = pads().iter().map(|&(id, _)| id).collect();
        eprintln!("PlayStation pads: {ids:?}");
        for &id in &ids {
            rumble(id, Motors { low: 0xFFFF, high: 0x8000, left: 0xFFFF, right: 0xFFFF });
        }
        std::thread::sleep(Duration::from_secs(1));
        for &id in &ids {
            rumble(id, Motors::OFF);
        }
        let seconds = std::env::var("ENGINEHOOK_PAD_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);
        let end = Instant::now() + Duration::from_secs(seconds);
        let mut last = Vec::new();
        while Instant::now() < end {
            let now = pads();
            if now != last {
                for (id, pad) in &now {
                    eprintln!(
                        "pad {id}: buttons {:#06x} lt {:.2} rt {:.2} left ({:.2}, {:.2}) right ({:.2}, {:.2})",
                        pad.buttons,
                        pad.left_trigger,
                        pad.right_trigger,
                        pad.left_x,
                        pad.left_y,
                        pad.right_x,
                        pad.right_y
                    );
                }
                last = now;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}
