//! The numbers on the test panel: memory, CPU and which Windows this is.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// Memory only TaDock uses, in MB. The first number is what is in the laptop's
/// memory right now (the one Task Manager shows), the second is everything it asked for.
pub fn memory() -> (f32, f32) {
    // Newer Windows adds the Task Manager number at the end of the usual list.
    #[repr(C)]
    struct Newer {
        usual: PROCESS_MEMORY_COUNTERS_EX,
        private_now: usize,
        shared: u64,
    }
    let mb = |bytes: usize| bytes as f32 / 1024.0 / 1024.0;
    unsafe {
        let me = GetCurrentProcess();
        let mut m: Newer = zeroed();
        let list = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
        if K32GetProcessMemoryInfo(me, list, size_of::<Newer>() as u32) != 0 && m.private_now > 0 {
            return (mb(m.private_now), mb(m.usual.PrivateUsage));
        }
        K32GetProcessMemoryInfo(me, list, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        (mb(m.usual.WorkingSetSize.min(m.usual.PrivateUsage)), mb(m.usual.PrivateUsage))
    }
}

/// How long the processor has worked for TaDock since it started.
fn worked() -> Duration {
    unsafe {
        let (mut a, mut b, mut kernel, mut user): (FILETIME, FILETIME, FILETIME, FILETIME) = zeroed();
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut kernel, &mut user);
        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
    }
}

/// Adds up how long she slept, and how long the processor worked during those naps.
/// It only looks at the clock when a nap starts and ends, so measuring costs nothing.
#[derive(Default)]
pub struct Nap {
    pub asleep: Duration,
    pub busy: Duration,
    now: Option<(Instant, Duration)>,
}

impl Nap {
    pub fn start(&mut self) {
        self.now.get_or_insert_with(|| (Instant::now(), worked()));
    }

    pub fn end(&mut self) {
        if let Some((since, before)) = self.now.take() {
            self.asleep += since.elapsed();
            self.busy += worked().saturating_sub(before);
        }
    }

    /// The share of the whole processor, counted like Task Manager does.
    pub fn share(&self) -> f32 {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        self.busy.as_secs_f32() / self.asleep.as_secs_f32().max(0.001) / cores * 100.0
    }
}

/// For example ("11 24H2", 26100).
pub fn windows() -> (String, u32) {
    let mut v: OSVERSIONINFOW = unsafe { zeroed() };
    v.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
    unsafe { RtlGetVersion(&mut v) };
    let name = if v.dwBuildNumber >= 22000 { "11" } else { "10" };
    let mut text = [0u16; 32];
    let mut size = size_of_val(&text) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").as_ptr(),
            wide("DisplayVersion").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    let release = String::from_utf16_lossy(&text[..end]);
    let release = if found == ERROR_SUCCESS { format!(" {release}") } else { String::new() };
    (format!("{name}{release}"), v.dwBuildNumber)
}

/// True when the user picked dark for their apps in Windows.
pub fn dark() -> bool {
    number(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) == Some(0)
}

fn number(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let out = (&raw mut value).cast();
    let (path, name) = (wide(path), wide(name));
    let ok = unsafe {
        RegGetValueW(root, path.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), out, &mut size)
    };
    (ok == ERROR_SUCCESS).then_some(value)
}

/// Windows wants text as 16-bit letters with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
