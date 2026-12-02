use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Launches the current `dnsplane.exe` binary elevated via UAC (`ShellExecuteW` `runas`, hidden window)
/// with `--internal-apply <plan_file> --result <result_file>` and awaits structured JSON result.
pub fn run_elevated_apply_plan<Req: Serialize, Res: for<'de> Deserialize<'de>>(
    plan: &Req,
    timeout: Duration,
) -> Result<Res> {
    let exe = std::env::current_exe().context("cannot resolve current executable path")?;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let dir = std::env::temp_dir().join("dnsplane-uac");
    fs::create_dir_all(&dir)?;
    let plan_path = dir.join(format!("plan-{id}.json"));
    let result_path = dir.join(format!("result-{id}.json"));

    let plan_json = serde_json::to_string_pretty(plan)?;
    fs::write(&plan_path, plan_json.as_bytes())?;

    let args = format!(
        "--internal-apply \"{}\" --result \"{}\"",
        plan_path.display(),
        result_path.display()
    );
    let verb_w = to_wide(OsStr::new("runas"));
    let file_w = to_wide(exe.as_os_str());
    let params_w = to_wide(OsStr::new(&args));

    let ret = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        )
    };

    if (ret as isize) <= 32 {
        let _ = fs::remove_file(&plan_path);
        bail!(
            "UAC elevation was cancelled or failed (ShellExecuteW code {})",
            ret as isize
        );
    }

    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if Path::new(&result_path).exists()
            && let Ok(raw) = fs::read_to_string(&result_path)
            && !raw.trim().is_empty()
            && let Ok(parsed) = serde_json::from_str::<Res>(&raw)
        {
            let _ = fs::remove_file(&plan_path);
            let _ = fs::remove_file(&result_path);
            return Ok(parsed);
        }
        std::thread::sleep(Duration::from_millis(120));
    }

    let _ = fs::remove_file(&plan_path);
    let _ = fs::remove_file(&result_path);
    bail!("elevated helper timed out waiting for result")
}

/// Opens a validated DNSPlane GitHub release/project URL in the user's default browser.
pub fn open_https_url_in_browser(url: &str) -> Result<()> {
    let validated = dnsplane_core::validate_release_url(url)?;
    let verb_w = to_wide(OsStr::new("open"));
    let file_w = to_wide(OsStr::new(&validated));
    let ret = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (ret as isize) <= 32 {
        bail!(
            "Could not open URL in default browser (ShellExecuteW code {})",
            ret as isize
        );
    }
    Ok(())
}
