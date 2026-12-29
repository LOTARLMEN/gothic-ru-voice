#![windows_subsystem = "windows"]
mod install;
mod update;
use rune::{App, AppHandle, AppSpec, CloseResponse, Color, Cx, El, TextStyle, col, el, row, text};
use std::path::PathBuf;
#[derive(Default)]
struct State {
    handle: Option<AppHandle<State>>,
    paths: Vec<PathBuf>,
    selected: usize,
    busy: bool,
    confirm: bool,
    progress: u32,
    status: String,
    failed: bool,
    bundle: bool,
}
fn initial() -> State {
    let mut paths = install::detect();
    if let Some(home) = update::home() {
        paths.retain(|p| p != &home);
        paths.insert(0, home);
    }
    State {
        paths,
        bundle: update::bundled(),
        ..State::default()
    }
}
impl State {
    fn sync(&mut self) {
        if self.busy || self.confirm {
            return;
        }
        let Some(h) = self.handle.clone() else { return };
        let Some(path) = self.paths.get(self.selected).cloned() else {
            return;
        };
        self.reset();
        self.busy = true;
        self.status = "Проверяем обновления на GitHub…".into();
        if rune::task::spawn("NaturalReader update", move || {
            let result = update::sync(&path, |progress, msg| {
                let msg = msg.to_string();
                h.update(move |s, tx| {
                    s.progress = progress;
                    s.status = msg;
                    tx.instant();
                });
            });
            h.update(move |s, tx| {
                s.busy = false;
                s.failed = result.is_err();
                s.progress = if s.failed { 0 } else { 100 };
                s.status = result.unwrap_or_else(|e| e.to_string());
                tx.instant();
            });
        })
        .is_err()
        {
            self.busy = false;
            self.status = "Не удалось проверить обновления.".into();
        }
    }
    fn reset(&mut self) {
        self.confirm = false;
        self.progress = 0;
        self.failed = false;
        self.status.clear();
    }
    fn start(&mut self, remove: bool) {
        if self.busy {
            return;
        }
        let Some(path) = self.paths.get(self.selected).cloned() else {
            self.status = "Выберите папку игры.".into();
            return;
        };
        if remove && !self.confirm {
            self.confirm = true;
            self.status = "Удалить компоненты? Словарь и настройки сохранятся.".into();
            return;
        }
        let Some(h) = self.handle.clone() else { return };
        self.reset();
        self.busy = true;
        self.status = "Проверяем папку игры…".into();
        if rune::task::spawn("NaturalReader", move || {
            let result = install::run(&path, remove, |p, msg| {
                let msg = msg.to_string();
                h.update(move |s, tx| {
                    s.progress = p;
                    s.status = msg;
                    tx.instant();
                });
            });
            h.update(move |s, tx| {
                s.busy = false;
                match result {
                    Ok(()) => {
                        s.progress = 100;
                        s.status = if remove {
                            "Удалено. Предыдущие файлы восстановлены."
                        } else {
                            "Готово! Откройте книгу или задание в игре и нажмите R."
                        }
                        .into();
                    }
                    Err(e) => {
                        s.failed = true;
                        s.progress = 0;
                        s.status = e.to_string();
                    }
                }
                tx.instant();
            });
        })
        .is_err()
        {
            self.busy = false;
            self.status = "Не удалось запустить установку.".into();
        }
    }
}
const GOLD: u32 = 0xf2c080;
fn label(s: impl Into<String>, size: f32, weight: f32, c: u32) -> El {
    text(s.into())
        .font(TextStyle::new(size, weight))
        .color(Color::srgb(c))
}
fn button(key: &'static str, title: &'static str, primary: bool, action: fn(&mut State)) -> El {
    el().key(key)
        .role("button")
        .label(title)
        .focusable(true)
        .center()
        .px(18.)
        .h(42.)
        .radius(8.)
        .fill(Color::srgb(if primary { GOLD } else { 0x283637 }))
        .hover(Color::srgb(if primary { 0xffdaae } else { 0x374b4c }))
        .on_press(action)
        .child(label(
            title,
            14.,
            600.,
            if primary { 0x192224 } else { 0xe0e9e6 },
        ))
}
fn view(s: &State, _: &mut Cx<State>) -> El {
    let game = s.paths.get(s.selected);
    let installed = game.is_some_and(|p| install::installed(p));
    let mut wave = row().gap(4.).center_y().h(56.);
    for height in [
        6., 14., 26., 12., 31., 54., 39., 18., 30., 47., 25., 13., 20., 9., 5.,
    ] {
        wave = wave.child(el().size(4., height).radius(2.).fill(Color::srgb(GOLD)));
    }
    let mut choices = col().gap(6.).w_full();
    if s.paths.is_empty() {
        choices = choices.child(label("Выберите корневую папку игры", 15., 400., 0xbacdc9))
    }
    for (i, p) in s.paths.iter().enumerate() {
        let chosen = i == s.selected;
        let path = p.display().to_string();
        choices = choices.child(
            row()
                .key(format!("path{i}"))
                .w_full()
                .center_y()
                .gap(12.)
                .padding(12.)
                .radius(8.)
                .role("radio")
                .label(path.clone())
                .checked(chosen)
                .focusable(true)
                .fill(Color::srgb(if chosen { 0x283e3c } else { 0x202c2f }))
                .on_press(move |s: &mut State| {
                    if !s.busy {
                        s.reset();
                        s.selected = i;
                    }
                })
                .child(
                    el().size(15., 15.)
                        .radius(8.)
                        .fill(Color::srgb(if chosen { GOLD } else { 0x607471 }))
                        .center()
                        .child(
                            el().size(if chosen { 5. } else { 11. }, if chosen { 5. } else { 11. })
                                .radius(6.)
                                .fill(Color::srgb(0x20302e)),
                        ),
                )
                .child(label(path, 13., 500., 0xf1f6f3).w(510.).wrap()),
        );
    }
    let mut actions = row().gap(10.).center_y();
    if !s.busy {
        if installed && !s.confirm {
            actions = actions.child(button("sync", "Обновить через GitHub", true, State::sync));
        }
        if s.bundle || s.confirm {
            actions = actions.child(button(
                "install",
                if s.confirm {
                    "Отмена"
                } else if installed {
                    "Переустановить"
                } else {
                    "Установить"
                },
                !s.confirm && !installed,
                |s| {
                    if s.confirm { s.reset() } else { s.start(false) }
                },
            ));
        }
        if installed {
            actions = actions.child(button(
                "remove",
                if s.confirm {
                    "Да, удалить"
                } else {
                    "Удалить"
                },
                s.confirm,
                |s| s.start(true),
            ))
        }
    }
    let mut pick = row()
        .w_full()
        .center_y()
        .h(42.)
        .child(label("Папка игры", 17., 600., 0xf7f1e4).w(503.));
    if !s.busy {
        pick = pick.child(button("browse", "Обзор…", false, |s| {
            if let Some(p) = rfd::FileDialog::new()
                .set_title("Выберите папку игры")
                .pick_folder()
            {
                s.reset();
                if let Some(i) = s.paths.iter().position(|v| *v == p) {
                    s.selected = i
                } else {
                    s.paths.insert(0, p);
                    s.paths.truncate(3);
                    s.selected = 0;
                }
            }
        }))
    }
    let status = if s.status.is_empty() {
        if installed {
            "Закройте игру перед обновлением."
        } else if s.bundle {
            "Закройте игру перед установкой. Требуется Union 1.0m."
        } else {
            "Для первой установки нужен полный NaturalReader_Setup.exe."
        }
    } else {
        &s.status
    };
    col()
        .w_full()
        .h_full()
        .padding(32.)
        .gap(14.)
        .fill(Color::srgb(0x121c1e))
        .child(
            row()
                .center_y()
                .child(
                    col()
                        .w(482.)
                        .gap(7.)
                        .child(label(
                            concat!(
                                "GOTHIC II    /    АРХОЛОС      •      ",
                                env!("CARGO_PKG_VERSION")
                            ),
                            12.,
                            600.,
                            GOLD,
                        ))
                        .child(label("NaturalReader", 36., 650., 0xfff6e8)),
                )
                .child(wave),
        )
        .child(label(
            "Книги, записки и дневник заданий  ·  Айдар и Евгений  ·  Офлайн",
            15.,
            400.,
            0xc3d4d0,
        ))
        .child(el().w_full().h(1.).fill(Color::srgb(0x354443)))
        .child(pick)
        .child(choices)
        .child(label(
            if installed {
                "Голоса и словарь сохраняются при обновлении через GitHub."
            } else if s.bundle {
                "Нужно 850 МБ свободного места. Python и модель Silero в комплекте."
            } else {
                "Выберите игру с установленным NaturalReader версии 0.3.0 или новее."
            },
            13.,
            400.,
            0xadc2c0,
        ))
        .child(
            el().w_full()
                .h(5.)
                .radius(3.)
                .fill(Color::srgb(0x2a3c3b))
                .child(
                    el().w(s.progress as f32 * 5.96)
                        .h(5.)
                        .radius(3.)
                        .fill(Color::srgb(GOLD)),
                ),
        )
        .child(
            label(
                status,
                14.,
                500.,
                if s.failed { 0xffada1 } else { 0xe6eee8 },
            )
            .w_full()
            .wrap(),
        )
        .child(actions)
        .child(label(
            "Silero v5   /   CC BY-NC-SA 4.0   /   Некоммерческое использование",
            12.,
            400.,
            0x98b1ac,
        ))
}
fn main() {
    let app = App::new(AppSpec::new("NaturalReader", (660., 570.), initial, view));
    let handle = app.handle();
    let ready = handle.clone();
    app.init(move || State {
        handle: Some(handle),
        ..initial()
    })
    .on_ready(move |_| {
        if update::home().is_some() {
            ready.update(|s, tx| {
                s.sync();
                tx.instant();
            });
        }
    })
    .on_close_request(|s, _| {
        if s.busy {
            CloseResponse::Defer
        } else {
            CloseResponse::Close
        }
    })
    .run();
}
#[test]
fn layout() {
    use rune::{
        Env, FramePixels, Runtime,
        render::cpu_boot::{CpuPainter, Scene, Target},
    };
    let mut s = initial();
    s.bundle = true;
    println!("Steam: {:?}", s.paths);
    let mut rt = Runtime::new(s, view, (660., 570.), Env::new(true, 1.));
    rt.frame(0.);
    let mut painter = CpuPainter::new(1);
    let mut buf = vec![0u8; 660 * 570 * 4];
    let core = rt.core_mut();
    painter.fill_masks(&mut core.text.atlas);
    let scene = Scene::new(
        &core.instances,
        &core.text.atlas,
        &core.images,
        (660, 570),
        core.clear_color(),
    )
    .srgb_blend(core.srgb_blend());
    painter
        .paint(
            &scene,
            &mut Target::with_stride(&mut buf, 660, 570, 660 * 4),
        )
        .unwrap();
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let px = FramePixels {
        width: 660,
        height: 570,
        scale: 1.,
        rgba: buf.into(),
    };
    std::fs::create_dir_all("work").unwrap();
    std::fs::write("work/setup.png", px.to_png().unwrap()).unwrap();
}
