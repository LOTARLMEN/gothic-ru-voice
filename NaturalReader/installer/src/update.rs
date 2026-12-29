use crate::install::{self, FILES};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub const EXE: &str = "NaturalReader.exe";
const PATCH: &str = "NaturalReader-Update.zip";
const REPO: &str = "LOTARLMEN/gothic-ru-voice";
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap()
}
fn error(msg: &str) -> io::Error {
    io::Error::other(msg)
}
pub fn versions(game: &Path) -> (Version, Version) {
    let root = game.join("System/NaturalReader");
    let read = |name: &str| {
        fs::read_to_string(root.join(name))
            .ok()
            .and_then(|s| Version::parse(s.trim()).ok())
            .unwrap_or(Version::new(0, 0, 0))
    };
    (read("plugin.version"), read("launcher.version"))
}
pub fn home() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let game = exe.parent()?;
    (exe.file_name()?.eq_ignore_ascii_case(EXE)
        && install::installed(game)
        && game.join("System/Gothic2.exe").is_file())
    .then(|| game.to_owned())
}
pub fn bundled() -> bool {
    std::env::current_exe()
        .and_then(File::open)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .is_some_and(|mut z| z.by_name("runtime/v5_ru.pt").is_ok())
}

#[derive(Clone, Debug)]
struct Asset {
    v: Version,
    name: &'static str,
    hash: String,
    size: u64,
}
fn newest(list: &Value, name: &'static str) -> Option<Asset> {
    list.as_array()?
        .iter()
        .filter_map(|release| {
            if release["draft"].as_bool() != Some(false) {
                return None;
            }
            let tag = release["tag_name"]
                .as_str()?
                .strip_prefix("naturalreader-v")?;
            let v = Version::parse(tag).ok()?;
            if !v.pre.is_empty() || !v.build.is_empty() {
                return None;
            }
            let a = release["assets"]
                .as_array()?
                .iter()
                .find(|a| a["name"] == name && a["state"] == "uploaded")?;
            let hash = a["digest"].as_str()?.strip_prefix("sha256:")?;
            let size = a["size"].as_u64()?;
            let limit = if name == EXE { 100_000_000 } else { 10_000_000 };
            if size == 0
                || size > limit
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            Some(Asset {
                v,
                name,
                hash: hash.to_lowercase(),
                size,
            })
        })
        .max_by_key(|a| a.v.clone())
}

fn request(url: &str, secs: u64) -> io::Result<impl Read> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_global(Some(Duration::from_secs(secs)))
        .user_agent("NaturalReader-Windows")
        .build()
        .into();
    let response = agent
        .get(url)
        .call()
        .map_err(|e| error(&format!("GitHub недоступен ({e}). Повторите позже.")))?;
    Ok(response.into_body().into_reader())
}
fn releases() -> io::Result<Value> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=50");
    let mut bytes = Vec::new();
    request(&url, 15)?.take(4_000_000).read_to_end(&mut bytes)?;
    let list: Value = serde_json::from_slice(&bytes)?;
    if !list.is_array() {
        return Err(error("Нет списка релизов GitHub."));
    }
    Ok(list)
}
fn verify(data: &[u8], asset: &Asset) -> io::Result<()> {
    if data.len() as u64 != asset.size || format!("{:x}", Sha256::digest(data)) != asset.hash {
        return Err(error(
            "Контрольная сумма или размер файла не совпадают. Обновление отменено.",
        ));
    }
    Ok(())
}
fn download(a: &Asset) -> io::Result<Vec<u8>> {
    let url = format!(
        "https://github.com/{REPO}/releases/download/naturalreader-v{}/{}",
        a.v, a.name
    );
    let mut bytes = Vec::new();
    request(&url, 150)?
        .take(a.size + 1)
        .read_to_end(&mut bytes)?;
    verify(&bytes, a)?;
    Ok(bytes)
}
fn unpack(data: &[u8], stage: &Path) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(io::Cursor::new(data))?;
    if zip.len() != FILES.len() {
        return Err(error("Неизвестный формат обновления."));
    }
    for name in FILES {
        let mut entry = zip.by_name(name)?;
        let len = entry.size();
        if len == 0 || len > 8_000_000 {
            return Err(error("Неверный размер компонента."));
        }
        let mut out = File::create_new(stage.join(name))?;
        if io::copy(&mut entry.by_ref().take(len + 1), &mut out)? != len {
            return Err(error("Архив повреждён."));
        }
    }
    Ok(())
}
fn apply(
    game: &Path,
    plugin: Option<(&Asset, &[u8])>,
    launcher: Option<(&Asset, &[u8])>,
) -> io::Result<()> {
    install::preflight(game, false, false)?;
    if !install::installed(game) {
        return Err(error("Сначала установите полную версию NaturalReader."));
    }
    let root = game.join("System/NaturalReader");
    let stage = root.join("stage");
    fs::create_dir(&stage)
        .map_err(|_| error("Проверьте доступ к папке игры и закройте другие установки."))?;
    let result = (|| -> io::Result<()> {
        let old = stage.join("previous");
        fs::create_dir(&old)?;
        let mut moves = Vec::new();
        let mut replace = |path: PathBuf, name: &str| {
            if path.exists() {
                moves.push((path.clone(), old.join(name)))
            }
            moves.push((stage.join(name), path));
        };
        let (p, l) = versions(game);
        if let Some((a, data)) = plugin {
            if a.v <= p {
                return Err(error("Версия мода уже изменилась."));
            }
            verify(data, a)?;
            unpack(data, &stage)?;
            for f in FILES {
                replace(game.join("System/Autorun").join(f), f);
            }
            fs::write(stage.join("plugin.version"), a.v.to_string())?;
            replace(root.join("plugin.version"), "plugin.version");
        }
        if let Some((a, data)) = launcher {
            if a.v <= l || !data.starts_with(b"MZ") {
                return Err(error("Некорректная версия лаунчера."));
            }
            verify(data, a)?;
            File::create_new(stage.join(EXE))?.write_all(data)?;
            let dest = game.join(EXE);
            if dest.exists()
                && !root.join("launcher.version").exists()
                && home().as_deref() != Some(game)
            {
                return Err(error(
                    "В папке игры уже есть NaturalReader.exe. Запустите его оттуда.",
                ));
            }
            fs::write(stage.join("launcher.version"), a.v.to_string())?;
            replace(root.join("launcher.version"), "launcher.version");
            // Keep the mapped Windows executable outside the transient staging tree.
            let identical = dest.is_file() && fs::read(&dest).is_ok_and(|bytes| bytes == data);
            if dest.exists() && !identical {
                let prior = root.join("launcher.previous");
                if prior.is_file() {
                    moves.push((prior.clone(), old.join("older")));
                }
                moves.push((dest.clone(), prior));
            }
            if !identical {
                moves.push((stage.join(EXE), dest));
            }
        }
        install::preflight(game, false, false)?;
        install::commit(&moves)
    })();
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
pub fn sync(game: &Path, progress: impl Fn(u32, &str)) -> io::Result<String> {
    if !install::installed(game) {
        return Err(error("Сначала установите полную версию NaturalReader."));
    }
    let list = releases()?;
    let (p, l) = versions(game);
    let patch = newest(&list, PATCH).filter(|a| a.v > p);
    let launcher =
        newest(&list, EXE).filter(|a| a.v > l && (a.v >= current() || !game.join(EXE).exists()));
    if patch.is_none() && launcher.is_none() {
        return Ok(if p == Version::new(0, 0, 0) {
            "Совместимых обновлений на GitHub пока нет.".into()
        } else {
            format!("Обновлений нет. Версия мода {p}.")
        });
    }
    install::preflight(game, false, false)?;
    progress(25, "Загружаем обновление мода…");
    let patch_data = patch.as_ref().map(download).transpose()?;
    progress(55, "Проверяем лаунчер…");
    let exe_data = launcher
        .as_ref()
        .map(|a| {
            if a.v == current() && !bundled() {
                let data = fs::read(std::env::current_exe()?)?;
                if verify(&data, a).is_ok() {
                    return Ok(data);
                }
            }
            download(a)
        })
        .transpose()?;
    progress(90, "Применяем проверенные файлы…");
    apply(
        game,
        patch.as_ref().zip(patch_data.as_deref()),
        launcher.as_ref().zip(exe_data.as_deref()),
    )?;
    let (p, l) = versions(game);
    Ok(if launcher.is_some() {
        format!("Мод {p}. Лаунчер {l} будет активен со следующего запуска.")
    } else {
        format!("Мод обновлён до {p}. Можно запускать игру.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn asset(name: &'static str, data: &[u8]) -> Asset {
        Asset {
            v: current(),
            name,
            hash: format!("{:x}", Sha256::digest(data)),
            size: data.len() as u64,
        }
    }
    #[test]
    fn releases_are_scoped() {
        let item = |tag: &str, draft: bool| serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":true,"assets":[{"name":PATCH,"size":400,"state":"uploaded","digest":format!("sha256:{}","1".repeat(64))}]});
        let list = serde_json::json!([
            item("other-v9.0.0", false),
            item("naturalreader-v0.9.9", false),
            item("naturalreader-v0.10.0", false),
            item("naturalreader-v1.0.0", true)
        ]);
        assert_eq!(newest(&list, PATCH).unwrap().v, Version::new(0, 10, 0));
        assert!(newest(&list, EXE).is_none());
    }
    #[test]
    fn reject_bad_hash_and_zip() {
        assert!(verify(b"wrong", &asset(PATCH, b"right")).is_err());
        assert!(verify(b"right", &asset(PATCH, b"right")).is_ok());
        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(b"wrong", dir.path()).is_err());
    }
    #[test]
    #[ignore = "requires public GitHub"]
    fn github() {
        let list = releases().unwrap();
        assert!(
            list.as_array()
                .unwrap()
                .iter()
                .any(|r| r["tag_name"] == "naturalreader-v0.3.0")
        );
        if let Some(p) = newest(&list, PATCH) {
            let dir = tempfile::tempdir().unwrap();
            unpack(&download(&p).unwrap(), dir.path()).unwrap();
            println!("GitHub patch {} downloaded and verified", p.v);
        }
    }
    #[test]
    fn replace_running_launcher() {
        if std::env::var_os("NR_CHILD_TEST").is_none() {
            return;
        }
        let game = home().unwrap();
        assert!(game.join(".launcher-test").is_file());
        let data = fs::read("../releases/NaturalReader.exe").unwrap();
        apply(&game, None, Some((&asset(EXE, &data), &data))).unwrap();
        assert_eq!(fs::read(game.join(EXE)).unwrap(), data);
    }
    #[test]
    #[ignore = "requires NR_GAME_EXE and packaged assets"]
    fn upgrade() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();
        let root = game.join("System/NaturalReader");
        fs::create_dir_all(root.join("runtime")).unwrap();
        fs::create_dir_all(game.join("System/Autorun")).unwrap();
        fs::create_dir_all(game.join("Data")).unwrap();
        fs::copy(
            std::env::var_os("NR_GAME_EXE").unwrap(),
            game.join("System/Gothic2.exe"),
        )
        .unwrap();
        fs::write(game.join("Data/Union.vdf"), "fixture").unwrap();
        fs::write(root.join("runtime/.owner"), "NaturalReader-setup-v1").unwrap();
        fs::write(root.join("runtime/v5_ru.pt"), "preserved").unwrap();
        fs::write(root.join("NaturalReader_Dictionary.ini"), "my dictionary").unwrap();
        fs::write(root.join("launcher.version"), "0.3.0").unwrap();
        fs::write(game.join(EXE), "old").unwrap();
        fs::write(game.join("System/Autorun/NaturalReader.dll"), "original").unwrap();
        let zip = fs::read("../releases/NaturalReader-Update.zip").unwrap();
        let exe = fs::read("../releases/NaturalReader.exe").unwrap();
        let p = asset(PATCH, &zip);
        let l = asset(EXE, &exe);
        assert!(apply(game, Some((&p, &zip)), Some((&l, b"Mzbroken"))).is_err());
        assert_eq!(
            fs::read(game.join("System/Autorun/NaturalReader.dll")).unwrap(),
            b"original"
        );
        apply(game, Some((&p, &zip)), Some((&l, &exe))).unwrap();
        assert_eq!(versions(game), (current(), current()));
        assert_eq!(fs::read(game.join(EXE)).unwrap(), exe);
        assert_eq!(fs::read(root.join("launcher.previous")).unwrap(), b"old");
        assert_eq!(
            fs::read(root.join("runtime/v5_ru.pt")).unwrap(),
            b"preserved"
        );
        assert_eq!(
            fs::read(root.join("NaturalReader_Dictionary.ini")).unwrap(),
            b"my dictionary"
        );
        assert!(apply(game, Some((&p, &zip)), None).is_err());
        fs::copy(std::env::current_exe().unwrap(), game.join(EXE)).unwrap();
        fs::write(game.join(".launcher-test"), "test").unwrap();
        fs::write(root.join("launcher.version"), "0.3.0").unwrap();
        let result = std::process::Command::new(game.join(EXE))
            .arg("--exact")
            .arg("update::tests::replace_running_launcher")
            .env("NR_CHILD_TEST", "1")
            .status()
            .unwrap();
        assert!(result.success());
        assert_eq!(fs::read(game.join(EXE)).unwrap(), exe);
    }
}
