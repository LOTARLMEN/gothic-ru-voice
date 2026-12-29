use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::Storage::FileSystem::*;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
use zip::ZipArchive;

const DICT: &str = "NaturalReader_Dictionary.ini";
pub(crate) const FILES: [&str; 2] = ["NaturalReader.dll", "NATURALREADER.D"];
const MARK: &str = "NaturalReader-setup-v1";
fn error(s: &str) -> io::Error {
    io::Error::other(s)
}
pub fn installed(game: &Path) -> bool {
    fs::read_to_string(game.join("System/NaturalReader/runtime/.owner")).is_ok_and(|s| s == MARK)
}
fn libraries(steam: PathBuf) -> Vec<PathBuf> {
    let mut libs = vec![steam.clone()];
    if let Ok(data) = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for line in data.lines() {
            let fields: Vec<_> = line.split('"').collect();
            if fields.len() >= 5 && fields[1] == "path" {
                let dir = PathBuf::from(fields[3].replace("\\\\", "\\"));
                if dir.is_absolute() && !libs.contains(&dir) {
                    libs.push(dir)
                }
            }
        }
    }
    libs
}
fn candidates(libs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut games = Vec::new();
    for name in ["TheChroniclesOfMyrtana", "Gothic II"] {
        for lib in &libs {
            let p = lib.join("steamapps").join("common").join(name);
            if p.join("System/Gothic2.exe").is_file() && !games.contains(&p) {
                games.push(p)
            }
        }
    }
    games
}
pub fn detect() -> Vec<PathBuf> {
    let steam: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .and_then(|k| k.get_value("SteamPath"))
        .unwrap_or_else(|_| r"C:\Program Files (x86)\Steam".into());
    candidates(libraries(PathBuf::from(steam.replace('/', "\\"))))
}
fn compatible(path: &Path) -> bool {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // Windows owns the queried version pointer inside the live buffer.
    unsafe {
        let n = GetFileVersionInfoSizeW(wide.as_ptr(), std::ptr::null_mut());
        if n == 0 || n > 16 * 1024 * 1024 {
            return false;
        }
        let mut buf = vec![0u8; n as usize];
        let mut ptr = std::ptr::null_mut();
        let mut size = 0;
        if GetFileVersionInfoW(wide.as_ptr(), 0, n, buf.as_mut_ptr().cast()) == 0
            || VerQueryValueW(buf.as_ptr().cast(), [92, 0].as_ptr(), &mut ptr, &mut size) == 0
            || size < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32
            || ptr.is_null()
        {
            return false;
        }
        ptr.cast::<VS_FIXEDFILEINFO>()
            .read_unaligned()
            .dwFileVersionMS
            == 0x00020006
    }
}
fn space(bytes: u64) -> io::Result<()> {
    if bytes < 850 * 1024 * 1024 {
        Err(error("На диске игры нужно 850 МБ свободного места."))
    } else {
        Ok(())
    }
}
fn running(exe: &Path) -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{Diagnostics::ToolHelp::*, Threading::*},
    };
    let Some(filename) = exe.file_name() else {
        return false;
    };
    // Only query full paths of processes matching the selected executable name.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry);
        let mut hit = false;
        while more != 0 && !hit {
            let n = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..n])
                .eq_ignore_ascii_case(&filename.to_string_lossy())
            {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !handle.is_null() {
                    let mut path = [0u16; 2048];
                    let mut size = path.len() as u32;
                    if QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size) != 0 {
                        let found = PathBuf::from(String::from_utf16_lossy(&path[..size as usize]));
                        hit = found
                            .canonicalize()
                            .is_ok_and(|p| Some(p) == exe.canonicalize().ok());
                    }
                    CloseHandle(handle);
                }
            }
            more = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
        hit
    }
}
pub(crate) fn preflight(game: &Path, remove: bool, full: bool) -> io::Result<()> {
    let exe = game.join("System/Gothic2.exe");
    if !exe.is_file() {
        return Err(error("Выберите папку игры с файлом System\\Gothic2.exe."));
    }
    if running(&exe) {
        return Err(error("Сначала закройте игру."));
    }
    if !remove {
        if !compatible(&exe) {
            return Err(error("Нужна Gothic II версии 2.6 (fix)."));
        }
        if !game.join("Data/Union.vdf").is_file() {
            return Err(error("Сначала установите Union 1.0m в выбранную игру."));
        }
        if full {
            space(fs2::available_space(game)?)?;
        }
    }
    for path in [
        "System",
        "System/Autorun",
        "System/NaturalReader",
        "System/NaturalReader/runtime",
    ] {
        if game
            .join(path)
            .symlink_metadata()
            .is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0)
        {
            return Err(error(
                "Выберите папку игры без перенаправления системных каталогов.",
            ));
        }
    }
    if game.join("System/NaturalReader/runtime").exists() && !installed(game) {
        return Err(error(
            "В папке NaturalReader уже есть неизвестная среда. Перенесите её вручную.",
        ));
    }
    if remove && !installed(game) {
        return Err(error("Установка NaturalReader не найдена."));
    }
    for file in [
        "System/Gothic2.exe",
        "System/Autorun/NaturalReader.dll",
        "System/NaturalReader/runtime/python.exe",
    ] {
        let path = game.join(file);
        if path.exists() {
            OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(path)
                .map_err(|_| error("Закройте игру и проверьте доступ к её файлам."))?;
        }
    }
    Ok(())
}

fn validate(stage: &Path, root: &Path) -> io::Result<()> {
    let rt = stage.join("runtime");
    let log = File::create(root.join("setup.log"))?;
    let mut child = Command::new(rt.join("python.exe"))
        .args(["-I", "-B", "-X", "utf8", "check.py"])
        .current_dir(&rt)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(error(
                    "Проверка голосов не прошла. См. System\\NaturalReader\\setup.log.",
                ))
            };
        }
        if start.elapsed() > Duration::from_secs(150) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error(
                "Проверка заняла более 150 секунд. См. System\\NaturalReader\\setup.log.",
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// Move only named plugin files. Undo completed moves in reverse order on error.
pub(crate) fn commit(moves: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    for (i, (a, b)) in moves.iter().enumerate() {
        if let Err(e) = fs::rename(a, b) {
            let mut ok = true;
            for (src, dst) in moves[..i].iter().rev() {
                ok &= fs::rename(dst, src).is_ok()
            }
            return if ok {
                Err(e)
            } else {
                Err(error(
                    "Неполный откат. Сохранены копии в System\\NaturalReader\\stage.",
                ))
            };
        }
    }
    Ok(())
}
pub fn run(game: &Path, remove: bool, progress: impl Fn(u32, &str)) -> io::Result<()> {
    run_archive(game, remove, progress, &std::env::current_exe()?)
}
fn run_archive(
    game: &Path,
    remove: bool,
    progress: impl Fn(u32, &str),
    archive: &Path,
) -> io::Result<()> {
    preflight(game, remove, true)?;
    let root = game.join("System/NaturalReader");
    let autorun = game.join("System/Autorun");
    fs::create_dir_all(&root)?;
    fs::create_dir_all(&autorun)?;
    let stage = root.join("stage");
    fs::create_dir(&stage).map_err(|_|error("Проверьте доступ и папку System\\NaturalReader\\stage. Возможно, другая установка ещё работает."))?;
    let result = (|| -> io::Result<()> {
        let backup = stage.join("previous");
        fs::create_dir(&backup)?;
        let managed = installed(game);
        let mut moves = Vec::new();
        let exe = game.join(crate::update::EXE);
        let marker = root.join("launcher.version");
        if exe.exists() && !marker.exists() && !remove {
            return Err(error(
                "В папке игры уже есть другой NaturalReader.exe. Проверьте этот файл.",
            ));
        }
        let (plugin_v, launcher_v) = crate::update::versions(game);
        if !remove && plugin_v.max(launcher_v) > crate::update::current() {
            return Err(error(
                "Установлена более новая версия. Откройте NaturalReader.exe в папке игры.",
            ));
        }
        for (src, name) in [
            (root.join("launcher.removed"), "launcher.removed"),
            (root.join("launcher.previous"), "launcher.previous"),
            (marker.clone(), "launcher.version"),
            (root.join("plugin.version"), "plugin.version"),
            (exe.clone(), crate::update::EXE),
        ] {
            if src.is_file() && (src != exe || marker.is_file()) {
                if src == exe && crate::update::home().as_deref() == Some(game) {
                    moves.push((src, root.join("launcher.removed")));
                } else {
                    moves.push((src, backup.join(name)));
                }
            }
        }
        if !remove {
            let mut zip = ZipArchive::new(File::open(archive)?)?;
            let prefix = zip.offset();
            if prefix < 1024 {
                return Err(error("Не найден встроенный лаунчер."));
            }
            let launcher = stage.join(crate::update::EXE);
            io::copy(
                &mut std::io::Read::take(File::open(archive)?, prefix),
                &mut File::create_new(&launcher)?,
            )?;
            moves.push((launcher, exe));
            for name in ["launcher.version", "plugin.version"] {
                fs::write(stage.join(name), env!("CARGO_PKG_VERSION"))?;
                moves.push((stage.join(name), root.join(name)));
            }
            let len = zip.len();
            for i in 0..len {
                let mut entry = zip.by_index(i)?;
                let name = entry
                    .enclosed_name()
                    .ok_or_else(|| error("Недопустимый путь в архиве."))?;
                if !(name.starts_with("runtime")
                    || name == Path::new(DICT)
                    || FILES.iter().any(|f| name == Path::new(f)))
                {
                    return Err(error("Неизвестный компонент в архиве."));
                }
                let path = stage.join(name);
                fs::create_dir_all(path.parent().unwrap())?;
                io::copy(&mut entry, &mut File::create_new(path)?)?;
                if i % 150 == 0 {
                    progress(
                        5 + (i * 72 / len) as u32,
                        "Распаковываем голоса и библиотеки…",
                    )
                }
            }
            fs::write(stage.join("runtime/.owner"), MARK)?;
            progress(80, "Проверяем речь Айдара и Евгения…");
            validate(&stage, &root)?;
            let dict = root.join(DICT);
            if !dict.exists() {
                moves.push((stage.join(DICT), dict))
            }
        }
        progress(
            95,
            if remove {
                "Удаляем компоненты…"
            } else {
                "Подключаем плагин к Union…"
            },
        );
        if running(&game.join("System/Gothic2.exe")) {
            return Err(error("Закройте игру и повторите установку."));
        }
        let runtime = root.join("runtime");
        if managed {
            moves.push((runtime.clone(), backup.join("runtime")))
        }
        if !remove {
            moves.push((stage.join("runtime"), runtime))
        }
        let original = root.join("original");
        if !managed && FILES.iter().any(|f| autorun.join(f).exists()) {
            fs::create_dir_all(&original)?;
        }
        for f in FILES {
            let dst = autorun.join(f);
            if dst.exists() {
                let old = if managed {
                    backup.join(f)
                } else {
                    original.join(f)
                };
                if old.exists() || !dst.is_file() {
                    return Err(error(
                        "Проверьте резервные копии в System\\NaturalReader\\original.",
                    ));
                }
                moves.push((dst.clone(), old));
            }
            if !remove {
                moves.push((stage.join(f), dst))
            } else if original.join(f).is_file() {
                moves.push((original.join(f), dst))
            }
        }
        commit(&moves)
    })();
    // Preserve the staging directory if a failed rollback left originals in it.
    if result.is_ok()
        || !stage
            .join("previous")
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_check() {
        assert!(running(&std::env::current_exe().unwrap()));
        assert!(!running(Path::new("not-running-fixture.exe")));
    }
    #[test]
    fn discovery() {
        let root = std::env::temp_dir().join(format!("nr-detect-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let extra = root.join("steam2");
        let g = root.join("steamapps/common/Gothic II");
        let a = extra.join("steamapps/common/TheChroniclesOfMyrtana");
        let t = extra.join("steamapps/common/ArcholosASNK-Test");
        assert!(candidates(libraries(root.clone())).is_empty());
        for p in [&g, &a, &t] {
            fs::create_dir_all(p.join("System")).unwrap();
            fs::write(p.join("System/Gothic2.exe"), "test").unwrap();
        }
        assert_eq!(candidates(libraries(root.clone())), vec![g.clone()]);
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(r#""path" "{}""#, extra.display()),
        )
        .unwrap();
        assert_eq!(candidates(libraries(root.clone())), vec![a, g]);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn limits() {
        assert!(space(500_000_000).is_err());
        assert!(space(1_000_000_000).is_ok())
    }
    #[test]
    fn rollback() {
        let p = std::env::temp_dir().join(format!("nr-rollback-{}", std::process::id()));
        fs::create_dir(&p).unwrap();
        fs::write(p.join("old"), b"before").unwrap();
        assert!(
            commit(&[
                (p.join("old"), p.join("bak")),
                (p.join("missing"), p.join("old"))
            ])
            .is_err()
        );
        assert_eq!(fs::read(p.join("old")).unwrap(), b"before");
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    #[ignore = "requires a packaged installer, bridge-test.exe and NR_GAME_EXE"]
    fn packaged() {
        let game = std::env::temp_dir().join(format!("Архолос с пробелами {}", std::process::id()));
        fs::create_dir(&game).unwrap();
        fs::create_dir_all(game.join("System/Autorun")).unwrap();
        fs::create_dir(game.join("Data")).unwrap();
        fs::copy(
            std::env::var_os("NR_GAME_EXE").unwrap(),
            game.join("System/Gothic2.exe"),
        )
        .unwrap();
        let archive = Path::new("../releases/NaturalReader_Setup.exe")
            .canonicalize()
            .unwrap();
        let run = |remove| {
            run_archive(
                &game,
                remove,
                |p, msg| {
                    if p >= 80 {
                        println!("{p} {msg}")
                    }
                },
                &archive,
            )
        };
        let sys = game.join("System");
        let root = sys.join("NaturalReader");
        let dll = sys.join("Autorun/NaturalReader.dll");
        assert!(!game.join("Data/Union.vdf").exists());
        assert!(run(false).unwrap_err().to_string().contains("Union"));
        fs::write(game.join("Data/Union.vdf"), b"fixture").unwrap();
        fs::write(&dll, b"previous").unwrap();
        fs::write(sys.join("Autorun/Other.dll"), b"other").unwrap();
        run(false).unwrap();
        assert!(installed(&game));
        assert_eq!(
            fs::read(game.join("NaturalReader.exe")).unwrap(),
            fs::read("../releases/NaturalReader.exe").unwrap()
        );
        assert_eq!(
            crate::update::versions(&game),
            (crate::update::current(), crate::update::current())
        );
        assert_eq!(
            fs::read(&dll).unwrap(),
            fs::read("../Plugin/System/Autorun/NaturalReader.dll").unwrap()
        );
        fs::write(root.join(DICT), "Архолос=+Архолос").unwrap();
        run(false).unwrap();
        assert_eq!(
            fs::read_to_string(root.join(DICT)).unwrap(),
            "Архолос=+Архолос"
        );
        let status = Command::new("../bin/bridge-test.exe")
            .env("READER_TEST_DIR", root.join("runtime"))
            .status()
            .unwrap();
        assert!(status.success());
        run(true).unwrap();
        assert!(!installed(&game));
        assert!(!game.join("NaturalReader.exe").exists());
        assert_eq!(fs::read(&dll).unwrap(), b"previous");
        assert_eq!(fs::read(sys.join("Autorun/Other.dll")).unwrap(), b"other");
        assert_eq!(
            fs::read_to_string(root.join(DICT)).unwrap(),
            "Архолос=+Архолос"
        );
        fs::remove_dir_all(game).unwrap();
    }
}
