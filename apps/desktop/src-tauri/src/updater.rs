use anyhow::{Context, Result, bail};
use dnsplane_core::update_check::StagedUpdateInfo;
use std::fs;
use std::path::{Path, PathBuf};

const UPDATE_PS_SCRIPT: &str = r#"param(
    [int]$ParentPid,
    [string]$TargetExe,
    [string]$StagedDir,
    [string]$ZipPath,
    [int]$RestartService
)
$ErrorActionPreference = 'Stop'
for ($i = 0; $i -lt 100; $i++) {
    if (-not (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 150
}
Start-Sleep -Milliseconds 350
$targetDir = Split-Path -Parent $TargetExe
$newExe = "$TargetExe.new"
$bakExe = "$TargetExe.bak"
if ($RestartService -eq 1) {
    $svc = Get-Service -Name 'DNSPlaneService' -ErrorAction SilentlyContinue
    if ($svc -and $svc.Status -ne 'Stopped') {
        Stop-Service -Name 'DNSPlaneService' -Force -ErrorAction SilentlyContinue
        for ($j = 0; $j -lt 32; $j++) {
            Start-Sleep -Milliseconds 250
            $svc = Get-Service -Name 'DNSPlaneService' -ErrorAction SilentlyContinue
            if (-not $svc -or $svc.Status -eq 'Stopped') { break }
        }
    }
}
$swapped = $false
for ($attempt = 0; $attempt -lt 12; $attempt++) {
    try {
        Copy-Item -LiteralPath (Join-Path $StagedDir 'dnsplane.exe') -Destination $newExe -Force
        if (Test-Path -LiteralPath $bakExe) { Remove-Item -LiteralPath $bakExe -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $TargetExe) { Move-Item -LiteralPath $TargetExe -Destination $bakExe -Force }
        Move-Item -LiteralPath $newExe -Destination $TargetExe -Force
        $swapped = $true
        break
    } catch {
        if (-not (Test-Path -LiteralPath $TargetExe) -and (Test-Path -LiteralPath $bakExe)) {
            Move-Item -LiteralPath $bakExe -Destination $TargetExe -Force -ErrorAction SilentlyContinue
        }
        Start-Sleep -Milliseconds 250
    }
}
if (-not $swapped) { exit 1 }
foreach ($doc in @('README.md', 'README.en.md', 'LICENSE')) {
    $src = Join-Path $StagedDir $doc
    if (Test-Path -LiteralPath $src) {
        Copy-Item -LiteralPath $src -Destination (Join-Path $targetDir $doc) -Force -ErrorAction SilentlyContinue
    }
}
if (Test-Path -LiteralPath $bakExe) { Remove-Item -LiteralPath $bakExe -Force -ErrorAction SilentlyContinue }
if ($RestartService -eq 1) {
    Start-Service -Name 'DNSPlaneService' -ErrorAction SilentlyContinue
}
Start-Process -FilePath $TargetExe -WorkingDirectory $targetDir
if (Test-Path -LiteralPath $StagedDir) { Remove-Item -LiteralPath $StagedDir -Recurse -Force -ErrorAction SilentlyContinue }
if ($ZipPath -and (Test-Path -LiteralPath $ZipPath)) { Remove-Item -LiteralPath $ZipPath -Force -ErrorAction SilentlyContinue }
if ($PSCommandPath -and (Test-Path -LiteralPath $PSCommandPath)) { Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue }
"#;

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".dnsplane-update-probe.{}", std::process::id()));
    match fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn quote_cli_arg(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in raw.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn launch_staged_update_installer(
    staged: &StagedUpdateInfo,
    restart_service: bool,
) -> Result<()> {
    let staged_exe = Path::new(&staged.staged_exe_path);
    if !staged_exe.is_file() {
        bail!("Staged executable does not exist: {}", staged_exe.display());
    }

    let current_exe =
        std::env::current_exe().context("cannot determine current executable path")?;
    let target_dir = current_exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("current executable has no parent directory"))?;

    let script_dir: PathBuf = Path::new(&staged.staged_dir)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("DNSPlane"));
    fs::create_dir_all(&script_dir).with_context(|| {
        format!(
            "failed to create update script dir {}",
            script_dir.display()
        )
    })?;
    let script_path = script_dir.join("apply-update.ps1");
    fs::write(&script_path, UPDATE_PS_SCRIPT.as_bytes())
        .with_context(|| format!("failed to write {}", script_path.display()))?;

    let dir_writable = is_dir_writable(target_dir);
    let pid_str = std::process::id().to_string();
    let restart_str = if restart_service { "1" } else { "0" };

    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let script_str = script_path.to_string_lossy();
        let exe_str = current_exe.to_string_lossy();

        if dir_writable && !restart_service {
            std::process::Command::new("powershell.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    script_str.as_ref(),
                    "-ParentPid",
                    &pid_str,
                    "-TargetExe",
                    exe_str.as_ref(),
                    "-StagedDir",
                    &staged.staged_dir,
                    "-ZipPath",
                    &staged.zip_path,
                    "-RestartService",
                    restart_str,
                ])
                .spawn()
                .context("failed to launch background update helper")?;
        } else {
            let params = [
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &quote_cli_arg(script_str.as_ref()),
                "-ParentPid",
                &pid_str,
                "-TargetExe",
                &quote_cli_arg(exe_str.as_ref()),
                "-StagedDir",
                &quote_cli_arg(&staged.staged_dir),
                "-ZipPath",
                &quote_cli_arg(&staged.zip_path),
                "-RestartService",
                restart_str,
            ]
            .join(" ");

            let to_wide =
                |s: &OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
            let verb_w = to_wide(OsStr::new("runas"));
            let file_w = to_wide(OsStr::new("powershell.exe"));
            let params_w = to_wide(OsStr::new(&params));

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
                bail!(
                    "UAC elevation for update was cancelled or failed (ShellExecuteW code {})",
                    ret as isize
                );
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (dir_writable, pid_str, restart_str);
        bail!("In-app self-update is only supported on Windows");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_cli_arg_handles_spaces_quotes_and_trailing_backslashes() {
        assert_eq!(
            quote_cli_arg(r"C:\Apps\DNSPlane\dnsplane.exe"),
            r#""C:\Apps\DNSPlane\dnsplane.exe""#
        );
        assert_eq!(
            quote_cli_arg(r"C:\Program Files\DNSPlane\"),
            r#""C:\Program Files\DNSPlane\\""#
        );
        assert_eq!(quote_cli_arg(r#"a\"b\"#), r#""a\\\"b\\""#);
    }
}
