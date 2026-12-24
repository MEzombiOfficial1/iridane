use std::io::{Error, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KNOWN_FOLDER_FLAG};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, PostMessageW, RegisterWindowMessageW};

pub const APP: &str = "Iridane.exe";
const REMOVER: &str = "Uninstall.exe";
const ENTRY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Iridane");
const STARTUP: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const DETACHED: u32 = 0x8;

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload"));

fn known(id: &windows::core::GUID) -> Result<PathBuf> {
    unsafe {
        let text = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None)?;
        let path = text.to_string().map(PathBuf::from).map_err(Error::other);
        CoTaskMemFree(Some(text.0.cast()));
        path
    }
}

pub fn folder() -> Result<PathBuf> {
    match std::env::var_os("IRIDANE_TARGET") {
        Some(path) => Ok(path.into()),
        None => Ok(known(&FOLDERID_LocalAppData)?.join("Programs").join("Iridane")),
    }
}

fn testing() -> bool {
    std::env::var_os("IRIDANE_TARGET").is_some()
}

pub fn unpack(packed: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let raw = miniz_oxide::inflate::decompress_to_vec(packed).map_err(|_| Error::other("damaged setup file"))?;
    let (mut files, mut rest) = (vec![], &raw[..]);
    while !rest.is_empty() {
        let mut take = |count: usize| {
            let (part, after) = rest.split_at_checked(count).ok_or_else(|| Error::other("damaged setup file"))?;
            rest = after;
            Ok::<_, Error>(part)
        };
        let name = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        let size = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        files.push((String::from_utf8_lossy(take(name)?).into_owned(), take(size)?.to_vec()));
    }
    Ok(files)
}

fn patiently(mut work: impl FnMut() -> Result<()>) -> Result<()> {
    for wait in [100, 200, 400, 800, 1600] {
        if work().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(wait));
    }
    work()
}

fn close() {
    if testing() {
        return;
    }
    unsafe {
        let Ok(window) = FindWindowW(w!("IridaneTray"), None) else { return };
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else { return };
        let _ = PostMessageW(window, RegisterWindowMessageW(w!("IridaneQuit")), WPARAM(0), LPARAM(0));
        if WaitForSingleObject(process, 6000).0 != 0 {
            let _ = TerminateProcess(process, 0);
            WaitForSingleObject(process, 2000);
        }
        let _ = CloseHandle(process);
    }
}

fn shortcut(link: &Path, program: &Path) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(program))?;
        shell.SetWorkingDirectory(&HSTRING::from(program.parent().unwrap_or(program)))?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)?;
    }
    Ok(())
}

fn links() -> Vec<PathBuf> {
    [&FOLDERID_Programs, &FOLDERID_Desktop].iter().filter_map(|id| known(id).ok()).map(|f| f.join("Iridane.lnk")).collect()
}

fn register(folder: &Path, size: usize) -> Result<()> {
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() };
    let remover = folder.join(REMOVER);
    let texts = [
        (w!("DisplayName"), "Iridane".to_string()),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into()),
        (w!("Publisher"), "Iridane".into()),
        (w!("DisplayIcon"), folder.join(APP).display().to_string()),
        (w!("InstallLocation"), folder.display().to_string()),
        (w!("UninstallString"), format!("\"{}\" --uninstall", remover.display())),
        (w!("QuietUninstallString"), format!("\"{}\" --uninstall --silent", remover.display())),
        (w!("URLInfoAbout"), "https://github.com/MEzombiOfficial1/iridane".into()),
    ];
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyW(HKEY_CURRENT_USER, ENTRY, &mut key).ok()?;
        for (name, text) in texts {
            RegSetValueExW(key, name, 0, REG_SZ, Some(&wide(&text))).ok()?;
        }
        for (name, number) in [(w!("EstimatedSize"), size as u32 / 1024), (w!("NoModify"), 1), (w!("NoRepair"), 1)] {
            RegSetValueExW(key, name, 0, REG_DWORD, Some(&number.to_le_bytes())).ok()?;
        }
        let _ = RegCloseKey(key);
    }
    Ok(())
}

pub fn install(update: bool, progress: impl Fn(f32)) -> Result<()> {
    let folder = folder()?;
    let files = unpack(PAYLOAD)?;
    if files.is_empty() {
        return Err(Error::other("this setup was built without the app"));
    }
    progress(0.15);
    close();
    std::fs::create_dir_all(&folder)?;
    let total: usize = files.iter().map(|f| f.1.len()).sum();
    let mut done = 0;
    for (name, data) in &files {
        std::fs::write(folder.join(format!("{name}.new")), data)?;
        done += data.len();
        progress(0.2 + 0.5 * done as f32 / total as f32);
    }
    for (name, _) in &files {
        patiently(|| std::fs::rename(folder.join(format!("{name}.new")), folder.join(name)))?;
    }
    progress(0.8);
    let own = std::env::current_exe()?;
    patiently(|| std::fs::copy(&own, folder.join(REMOVER)).map(drop))?;
    if !testing() {
        for link in links() {
            if !update || link.exists() {
                shortcut(&link, &folder.join(APP))?;
            }
        }
        register(&folder, total)?;
    }
    progress(1.);
    Ok(())
}

pub fn uninstall(folder: &Path, progress: impl Fn(f32)) -> Result<()> {
    close();
    progress(0.3);
    let names = unpack(PAYLOAD)?.into_iter().map(|f| f.0);
    for name in names.chain([REMOVER.to_string()]) {
        let file = folder.join(name);
        if file.exists() {
            patiently(|| std::fs::remove_file(&file))?;
        }
    }
    progress(0.8);
    let _ = std::fs::remove_dir(folder);
    if !testing() {
        for link in links() {
            let _ = std::fs::remove_file(link);
        }
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY);
            let mut key = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, STARTUP, 0, KEY_SET_VALUE, &mut key).is_ok() {
                let _ = RegDeleteValueW(key, w!("Iridane"));
                let _ = RegCloseKey(key);
            }
        }
    }
    progress(1.);
    Ok(())
}

pub fn step_aside(folder: &Path, silent: bool) -> Result<()> {
    let copy = std::env::temp_dir().join("iridane-uninstall.exe");
    std::fs::copy(std::env::current_exe()?, &copy)?;
    let mut command = std::process::Command::new(copy);
    command.arg("--uninstall").arg("--from").arg(folder);
    if silent {
        command.arg("--silent");
    }
    command.creation_flags(DETACHED).current_dir(std::env::temp_dir()).spawn().map(drop)
}

pub fn launch() {
    if let Ok(folder) = folder() {
        let _ = std::process::Command::new(folder.join(APP)).current_dir(folder).creation_flags(DETACHED).spawn();
    }
}

#[test]
fn a_payload_opens_as_it_was_packed() {
    let mut raw = vec![];
    for (name, data) in [("a.txt", &b"hello"[..]), ("b.exe", &[7; 300][..])] {
        raw.extend((name.len() as u32).to_le_bytes());
        raw.extend((data.len() as u32).to_le_bytes());
        raw.extend(name.as_bytes());
        raw.extend(data);
    }
    let files = unpack(&miniz_oxide::deflate::compress_to_vec(&raw, 6)).unwrap();
    assert_eq!((files[0].0.as_str(), files[0].1.as_slice(), files[1].1.len()), ("a.txt", &b"hello"[..], 300));
    raw.truncate(60);
    assert!(unpack(&miniz_oxide::deflate::compress_to_vec(&raw, 6)).is_err());
}
