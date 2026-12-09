use crate::game;
use crate::pack::{self, Module};
use crate::patcher::{self, InstallStatus};
use gpui::{
    App, AsyncApp, ClipboardItem, Context, FontWeight, Image, ImageFormat, IntoElement, ObjectFit,
    PathPromptOptions, ParentElement, Render, ScrollHandle, SharedString, Styled, WeakEntity,
    Window, div, img, prelude::*, px, relative, rgb, rgba,
};
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REPO_URL: &str = "https://github.com/ko1596/Unturned-TW-Patch";
const STEAM_LAUNCH_URL: &str = "steam://rungameid/304930";
const LAUNCH_OPT: &str = "-Language=Tchinese";
const FONT_LATIN: &str = "Liberation Sans";

static BG_UNTURNED_JPG: &[u8] = include_bytes!("../../assets/bg_unturned.jpg");
static FONT_LIBERATION_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf");
static FONT_LIBERATION_BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf");

// Unturned Glazier / Sleek Dark Theme Palette (aligned with SDG.Glazier SleekCustomization)
const SLEEK_PANEL: u32 = 0x121414dc; // Classic Unturned translucent dark box
const SLEEK_PANEL_STRONG: u32 = 0x0e1010eb;
const SLEEK_ITEM: u32 = 0x1c2020cc;
const SLEEK_ITEM_HOVER: u32 = 0x323838e6;
const SLEEK_INPUT: u32 = 0x0a0c0ce0;
const SLEEK_BORDER: u32 = 0xffffff28;
const SLEEK_BORDER_HOVER: u32 = 0xffffff66;
const SLEEK_BORDER_ACTIVE: u32 = 0x68c448aa;

// Unturned Signature 5-Bar HUD & Status Colors
const HUD_HEALTH_RED: u32 = 0xc82323; // Health / Bad (#bf1f1f)
const HUD_FOOD_ORANGE: u32 = 0xf08c28; // Food / Warn
const HUD_WATER_BLUE: u32 = 0x2896dc; // Water / Info accent
const HUD_VIRUS_GREEN: u32 = 0x50aa32; // Signature Unturned Zombie Green
const HUD_VIRUS_GREEN_HOVER: u32 = 0x62c440;
const HUD_STAMINA_GOLD: u32 = 0xe6c828; // Stamina / Gold

const TEXT_WHITE: u32 = 0xf5f7f5;
const TEXT_SILVER: u32 = 0xc8d0cc;
const TEXT_MUTED: u32 = 0x8f9994;

#[derive(Clone)]
struct LogLine {
    seq: usize,
    text: SharedString,
    kind: LogKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Info,
    Success,
    Warn,
    Error,
}

pub struct InstallerView {
    bg_image: Arc<Image>,
    ui_font: SharedString,
    game_path: Option<PathBuf>,
    game_valid: bool,
    steam_lang: Option<String>,
    status: InstallStatus,
    sel_ui: bool,
    sel_bundles: bool,
    sel_maps: bool,
    sel_econ: bool,
    busy: bool,
    copied_hint: bool,
    copied_logs_hint: bool,
    show_log_drawer: bool,
    progress_done: usize,
    progress_total: usize,
    next_seq: usize,
    logs: Vec<LogLine>,
    log_scroll: ScrollHandle,
}

impl InstallerView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let detected = game::find_game();
        let steam_lang = game::detect_steam_language();
        let bg_image = Arc::new(Image::from_bytes(
            ImageFormat::Jpeg,
            BG_UNTURNED_JPG.to_vec(),
        ));
        let fonts = cx.text_system().all_font_names();
        let ui_font: SharedString = if fonts.iter().any(|f| f == "Noto Sans TC") {
            "Noto Sans TC".into()
        } else {
            "Microsoft JhengHei UI".into()
        };

        let mut view = Self {
            bg_image,
            ui_font,
            game_path: detected,
            game_valid: false,
            steam_lang,
            status: InstallStatus::default(),
            sel_ui: true,
            sel_bundles: true,
            sel_maps: true,
            sel_econ: true,
            busy: false,
            copied_hint: false,
            copied_logs_hint: false,
            show_log_drawer: false,
            progress_done: 0,
            progress_total: 0,
            next_seq: 1,
            logs: Vec::new(),
            log_scroll: ScrollHandle::new(),
        };
        view.refresh_state();
        view.push_log(
            format!(
                "準備就緒（內建 v{} 全部 {} 檔），勾選項目後按「套用變更」。",
                pack::GAME_VERSION,
                pack::PACK_TOTAL_COUNT
            ),
            LogKind::Info,
        );
        view
    }

    fn push_log(&mut self, msg: impl Into<SharedString>, kind: LogKind) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.logs.push(LogLine {
            seq,
            text: msg.into(),
            kind,
        });
        if self.logs.len() > 200 {
            let drain = self.logs.len() - 200;
            self.logs.drain(0..drain);
        }
    }

    fn latest_log(&self) -> (&str, LogKind) {
        self.logs
            .last()
            .map(|l| (l.text.as_ref(), l.kind))
            .unwrap_or(("準備就緒。", LogKind::Info))
    }

    fn refresh_state(&mut self) {
        if let Some(ref p) = self.game_path {
            self.game_valid = game::is_game_dir(p);
            if self.game_valid {
                self.status = patcher::inspect_state(p);
                if self.status.tracked_files > 0 {
                    self.sel_ui = self.status.ui_installed;
                    self.sel_bundles = self.status.bundles_installed;
                    self.sel_maps = self.status.maps_installed;
                    self.sel_econ = self.status.econ_installed;
                } else {
                    self.sel_ui = true;
                    self.sel_bundles = true;
                    self.sel_maps = true;
                    self.sel_econ = true;
                }
            } else {
                self.status = InstallStatus::default();
            }
        } else {
            self.game_valid = false;
            self.status = InstallStatus::default();
        }
    }

    fn is_selected(&self, module: Module) -> bool {
        match module {
            Module::Ui => self.sel_ui,
            Module::Bundles => self.sel_bundles,
            Module::Maps => self.sel_maps,
            Module::Economy => self.sel_econ,
        }
    }

    fn toggle_module(&mut self, module: Module, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match module {
            Module::Ui => self.sel_ui = !self.sel_ui,
            Module::Bundles => self.sel_bundles = !self.sel_bundles,
            Module::Maps => self.sel_maps = !self.sel_maps,
            Module::Economy => self.sel_econ = !self.sel_econ,
        }
        cx.notify();
    }

    fn on_redetect(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.game_path = game::find_game();
        self.steam_lang = game::detect_steam_language();
        self.refresh_state();
        if let Some(ref p) = self.game_path {
            self.push_log(
                format!("已自動偵測到 Unturned：{}", p.display()),
                LogKind::Success,
            );
        } else {
            self.push_log(
                "未自動找到 Unturned 安裝位置，請點「瀏覽」手動選擇資料夾。",
                LogKind::Warn,
            );
        }
        cx.notify();
    }

    fn on_browse(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("選擇 Unturned 遊戲根目錄（內含 Unturned.exe）".into()),
        });

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                if let Some(chosen) = paths.into_iter().next() {
                    let _ = this.update(cx, |view, cx| {
                        view.game_path = Some(chosen.clone());
                        view.refresh_state();
                        if view.game_valid {
                            view.push_log(
                                format!("已選擇遊戲目錄：{}", chosen.display()),
                                LogKind::Success,
                            );
                        } else {
                            view.push_log(
                                format!(
                                    "目錄內找不到 Unturned.exe：{}（請選擇遊戲根目錄）",
                                    chosen.display()
                                ),
                                LogKind::Error,
                            );
                        }
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn on_copy_launch_opt(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(LAUNCH_OPT.to_string()));
        self.copied_hint = true;
        self.push_log(
            "已複製「-Language=Tchinese」，請貼到 Steam → Unturned → 內容 → 啟動選項。",
            LogKind::Info,
        );
        cx.notify();

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor()
                .timer(Duration::from_secs(2))
                .await;
            let _ = this.update(cx, |view, cx| {
                view.copied_hint = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn on_copy_logs(&mut self, cx: &mut Context<Self>) {
        let joined = self
            .logs
            .iter()
            .map(|l| format!("#{:02} {}", l.seq, l.text))
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(joined));
        self.copied_logs_hint = true;
        cx.notify();

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor()
                .timer(Duration::from_secs(2))
                .await;
            let _ = this.update(cx, |view, cx| {
                view.copied_logs_hint = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn on_execute(&mut self, restore_all: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(game_dir) = self.game_path.clone() else {
            self.push_log("尚未選擇 Unturned 遊戲位置。", LogKind::Error);
            cx.notify();
            return;
        };
        if !game::is_game_dir(&game_dir) {
            self.push_log("找不到 Unturned.exe，請先選擇正確的遊戲根目錄。", LogKind::Error);
            cx.notify();
            return;
        }
        if game::game_running() {
            self.push_log(
                "偵測到 Unturned.exe 正在執行，請先關閉遊戲再進行套用或還原。",
                LogKind::Warn,
            );
            cx.notify();
            return;
        }

        let want_ui = self.sel_ui;
        let want_bundles = self.sel_bundles;
        let want_maps = self.sel_maps;
        let want_econ = self.sel_econ;

        self.busy = true;
        self.progress_done = 0;
        self.progress_total = 1;
        self.push_log(
            if restore_all {
                "開始全部還原，正在清理已安裝的繁體中文語系檔……"
            } else {
                "正在寫入繁體中文語系檔，請稍候……"
            },
            LogKind::Info,
        );
        cx.notify();

        let done_counter = Arc::new(AtomicUsize::new(0));
        let total_counter = Arc::new(AtomicUsize::new(1));
        let finished_flag = Arc::new(AtomicBool::new(false));
        let live_notes: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        let d_bg = done_counter.clone();
        let t_bg = total_counter.clone();
        let f_bg = finished_flag.clone();
        let n_bg = live_notes.clone();

        let bg_task = cx.background_executor().spawn(async move {
            let res = patcher::sync_modules(
                &game_dir,
                want_ui,
                want_bundles,
                want_maps,
                want_econ,
                restore_all,
                |done, total, msg| {
                    d_bg.store(done, Ordering::Relaxed);
                    t_bg.store(total.max(1), Ordering::Relaxed);
                    if let Some(m) = msg {
                        if let Ok(mut guard) = n_bg.lock() {
                            guard.push(m.to_string());
                        }
                    }
                },
            );
            f_bg.store(true, Ordering::Release);
            res
        });

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while !finished_flag.load(Ordering::Acquire) {
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
                let done = done_counter.load(Ordering::Relaxed);
                let total = total_counter.load(Ordering::Relaxed);
                let drained: Vec<String> = live_notes
                    .lock()
                    .map(|mut g| g.drain(..).collect())
                    .unwrap_or_default();
                let updated = this.update(cx, |view, cx| {
                    view.progress_done = done;
                    view.progress_total = total;
                    for m in drained {
                        view.push_log(m, LogKind::Info);
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    return;
                }
            }

            let result = bg_task.await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.progress_done = total_counter.load(Ordering::Relaxed);
                view.progress_total = total_counter.load(Ordering::Relaxed);
                match result {
                    Ok(summary) => {
                        for note in summary.notes {
                            view.push_log(note, LogKind::Info);
                        }
                        if restore_all {
                            view.push_log(
                                format!(
                                    "全部還原完成（還原 {} 檔、移除 {} 檔），已恢復原版。",
                                    summary.restored, summary.removed
                                ),
                                LogKind::Success,
                            );
                        } else {
                            let mut parts = Vec::new();
                            if summary.written > 0 {
                                parts.push(format!("寫入 {} 檔", summary.written));
                            }
                            if summary.backed_up > 0 {
                                parts.push(format!("備份 {} 檔", summary.backed_up));
                            }
                            if summary.restored > 0 {
                                parts.push(format!("還原 {} 檔", summary.restored));
                            }
                            if summary.removed > 0 {
                                parts.push(format!("移除 {} 檔", summary.removed));
                            }
                            let detail = if parts.is_empty() {
                                "沒有需要變更的項目".to_string()
                            } else {
                                parts.join("、")
                            };
                            view.push_log(
                                format!("套用完成！{detail}。現在可直接啟動 Unturned！"),
                                LogKind::Success,
                            );
                        }
                    }
                    Err(err) => {
                        view.push_log(format!("發生錯誤：{err}"), LogKind::Error);
                    }
                }
                view.refresh_state();
                cx.notify();
            });
        })
        .detach();
    }

    /// Unturned MenuTitleUI 風格頂部方塊標題欄 + 經典 5 色生存 HUD 飾條
    fn render_title_box(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .rounded(px(2.0))
            .bg(rgba(SLEEK_PANEL_STRONG))
            .border_1()
            .border_color(rgba(SLEEK_BORDER))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                // Unturned 方塊頭像風格徽章（殭屍綠方塊）
                                div()
                                    .flex_shrink_0()
                                    .w(px(40.0))
                                    .h(px(40.0))
                                    .rounded(px(2.0))
                                    .bg(rgb(HUD_VIRUS_GREEN))
                                    .border_2()
                                    .border_color(rgb(0x82db60))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_lg()
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(0x0c1a08))
                                    .child("繁"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_baseline()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .font_family(FONT_LATIN)
                                                    .text_2xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_WHITE))
                                                    .child("UNTURNED"),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0x7ee05a))
                                                    .child("台灣繁體中文漢化補丁"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_SILVER))
                                            .child(format!(
                                                "完整 {} 個語系檔  ·  中文優先雙語武器  ·  相容 VAC / BattlEye",
                                                pack::PACK_TOTAL_COUNT
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        // Unturned 原版主選單右上角版本區塊
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .font_family(FONT_LATIN)
                                    .px_2()
                                    .py(px(1.0))
                                    .rounded(px(2.0))
                                    .bg(rgba(SLEEK_INPUT))
                                    .border_1()
                                    .border_color(rgba(SLEEK_BORDER))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_WHITE))
                                    .child(format!("GAME {}", pack::GAME_VERSION)),
                            )
                            .child(
                                div()
                                    .font_family(FONT_LATIN)
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("Patch v{}", env!("CARGO_PKG_VERSION"))),
                            ),
                    ),
            )
            // Unturned 招牌五色生存狀態飾條（血量紅 / 飢餓橘 / 水分藍 / 感染綠 / 體力黃）
            .child(
                div()
                    .w_full()
                    .h(px(3.0))
                    .flex()
                    .child(div().flex_1().h_full().bg(rgb(HUD_HEALTH_RED)))
                    .child(div().flex_1().h_full().bg(rgb(HUD_FOOD_ORANGE)))
                    .child(div().flex_1().h_full().bg(rgb(HUD_WATER_BLUE)))
                    .child(div().flex_1().h_full().bg(rgb(HUD_VIRUS_GREEN)))
                    .child(div().flex_1().h_full().bg(rgb(HUD_STAMINA_GOLD))),
            )
    }

    fn render_path_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let path_display = self
            .game_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "尚未偵測到 Unturned 遊戲資料夾".to_string());

        let (status_text, status_color) = if !self.game_valid {
            (
                "找不到 Unturned.exe，請點右側「瀏覽」選擇遊戲根目錄。".to_string(),
                rgb(0xff6b6b),
            )
        } else if self.status.legacy_detected {
            (
                "已偵測到 Unturned  ·  發現舊版手動安裝檔（按「套用變更」升級由本程式管理）"
                    .to_string(),
                rgb(HUD_FOOD_ORANGE),
            )
        } else {
            let labels = self.status.summary_labels();
            if labels.is_empty() {
                (
                    "已偵測到 Unturned（尚未安裝繁體中文補丁）".to_string(),
                    rgb(0x88e066),
                )
            } else {
                let ver = self
                    .status
                    .installed_version
                    .as_deref()
                    .map(|v| format!(" v{v}"))
                    .unwrap_or_default();
                (
                    format!(
                        "已偵測到 Unturned  ·  已套用{}：{}",
                        ver,
                        labels.join("、")
                    ),
                    rgb(0x88e066),
                )
            }
        };

        let is_steam_tchinese = self.steam_lang.as_deref() == Some("tchinese");
        let steam_bar = if is_steam_tchinese {
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py(px(4.0))
                .rounded(px(2.0))
                .bg(rgba(0x1f3a18cc))
                .border_1()
                .border_color(rgba(0x50aa3288))
                .text_xs()
                .text_color(rgb(0xa2ed82))
                .child("Steam 介面語言：繁體中文（安裝後直接啟動即可生效）")
        } else {
            let lang_note = match self.steam_lang.as_deref() {
                Some(l) => {
                    format!("Steam 語言目前為「{l}」，請於啟動選項加入：{LAUNCH_OPT}")
                }
                None => format!("若 Steam 非繁體中文，請於啟動選項加入：{LAUNCH_OPT}"),
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py(px(4.0))
                .rounded(px(2.0))
                .bg(rgba(0x3a260ecc))
                .border_1()
                .border_color(rgba(0xf08c2888))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(rgb(0xffb866))
                        .child(lang_note),
                )
                .child(
                    div()
                        .id("copy-launch-opt")
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px_2()
                        .py(px(2.0))
                        .rounded(px(2.0))
                        .bg(rgba(SLEEK_INPUT))
                        .border_1()
                        .border_color(rgb(HUD_FOOD_ORANGE))
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffc985))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x593914)))
                        .on_click(cx.listener(|this, _, _, cx| this.on_copy_launch_opt(cx)))
                        .child(if self.copied_hint {
                            "已複製 ✓"
                        } else {
                            "複製參數"
                        }),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p_3()
            .rounded(px(2.0))
            .bg(rgba(SLEEK_PANEL))
            .border_1()
            .border_color(rgba(SLEEK_BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_WHITE))
                            .child("遊戲資料夾"),
                    )
                    .child(
                        div()
                            .id("redetect-btn")
                            .px_2()
                            .py(px(1.0))
                            .rounded(px(2.0))
                            .text_xs()
                            .text_color(if self.busy {
                                rgb(TEXT_MUTED)
                            } else {
                                rgb(TEXT_SILVER)
                            })
                            .when(!self.busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgba(SLEEK_ITEM_HOVER)).text_color(rgb(TEXT_WHITE))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.on_redetect(cx)))
                            })
                            .child("↻ 重新偵測 Steam"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .py(px(6.0))
                            .rounded(px(2.0))
                            .bg(rgba(SLEEK_INPUT))
                            .border_1()
                            .border_color(if self.game_valid {
                                rgba(SLEEK_BORDER)
                            } else {
                                rgb(HUD_HEALTH_RED)
                            })
                            .text_xs()
                            .text_color(if self.game_path.is_some() {
                                rgb(TEXT_WHITE)
                            } else {
                                rgb(TEXT_MUTED)
                            })
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(path_display),
                    )
                    .child(
                        div()
                            .id("browse-btn")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px_3()
                            .py(px(6.0))
                            .rounded(px(2.0))
                            .bg(rgba(SLEEK_ITEM))
                            .border_1()
                            .border_color(rgba(SLEEK_BORDER))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if self.busy {
                                rgb(TEXT_MUTED)
                            } else {
                                rgb(TEXT_WHITE)
                            })
                            .when(!self.busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgba(SLEEK_ITEM_HOVER))
                                            .border_color(rgba(SLEEK_BORDER_HOVER))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.on_browse(cx)))
                            })
                            .child("瀏覽…"),
                    ),
            )
            .child(div().text_xs().text_color(status_color).child(status_text))
            .child(steam_bar)
    }

    /// Unturned ISleekToggle 風格方角模組勾選列
    fn render_module_row(
        &self,
        module: Module,
        idx: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let checked = self.is_selected(module);
        let applied = self.status.is_installed(module);

        div()
            .id(("module-row", idx))
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(7.0))
            .rounded(px(2.0))
            .bg(if checked {
                rgba(0x1b2c17d4)
            } else {
                rgba(SLEEK_ITEM)
            })
            .border_1()
            .border_color(if checked {
                rgba(SLEEK_BORDER_ACTIVE)
            } else {
                rgba(SLEEK_BORDER)
            })
            .when(!self.busy, |el| {
                el.cursor_pointer()
                    .hover(|s| {
                        s.bg(rgba(SLEEK_ITEM_HOVER))
                            .border_color(rgba(SLEEK_BORDER_HOVER))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_module(module, cx)))
            })
            .child(
                // Classic Unturned SleekToggle square box
                div()
                    .flex_shrink_0()
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(2.0))
                    .bg(rgba(SLEEK_INPUT))
                    .border_1()
                    .border_color(if checked {
                        rgb(0x82db60)
                    } else {
                        rgba(0xffffff55)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if checked {
                        div()
                            .w(px(14.0))
                            .h(px(14.0))
                            .rounded(px(1.0))
                            .bg(rgb(HUD_VIRUS_GREEN))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(rgb(TEXT_WHITE))
                            .child("✓")
                    } else {
                        div()
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT_WHITE))
                                    .child(module.title()),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(2.0))
                                    .bg(rgba(SLEEK_INPUT))
                                    .border_1()
                                    .border_color(rgba(SLEEK_BORDER))
                                    .text_xs()
                                    .text_color(rgb(TEXT_SILVER))
                                    .child(module.badge_label()),
                            )
                            .when(applied, |el| {
                                el.child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(0x285419))
                                        .border_1()
                                        .border_color(rgb(HUD_VIRUS_GREEN))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xa8f08c))
                                        .child("已安裝"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SILVER))
                            .child(module.description()),
                    ),
            )
    }

    fn render_modules_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p_3()
            .rounded(px(2.0))
            .bg(rgba(SLEEK_PANEL))
            .border_1()
            .border_color(rgba(SLEEK_BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_WHITE))
                            .child("安裝項目"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child("勾選＝套用 · 取消勾選後按「套用變更」即可單獨還原"),
                    ),
            )
            .child(self.render_module_row(Module::Ui, 0, cx))
            .child(self.render_module_row(Module::Bundles, 1, cx))
            .child(self.render_module_row(Module::Maps, 2, cx))
            .child(self.render_module_row(Module::Economy, 3, cx))
    }

    /// Unturned ISleekButton 風格動作按鈕列
    fn render_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let can_apply = self.game_valid && !self.busy;
        let can_restore = self.game_valid && !self.busy && self.status.any_installed();
        let pct = if self.progress_total > 0 {
            ((self.progress_done as f32) / (self.progress_total as f32)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .id("restore-all-btn")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px_4()
                    .py(px(10.0))
                    .rounded(px(2.0))
                    .bg(if can_restore {
                        rgba(0x4a1212e6)
                    } else {
                        rgba(SLEEK_PANEL)
                    })
                    .border_1()
                    .border_color(if can_restore {
                        rgb(HUD_HEALTH_RED)
                    } else {
                        rgba(SLEEK_BORDER)
                    })
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if can_restore {
                        rgb(0xff9494)
                    } else {
                        rgb(TEXT_MUTED)
                    })
                    .when(can_restore, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(rgb(HUD_HEALTH_RED)).text_color(rgb(TEXT_WHITE)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_execute(true, cx);
                            }))
                    })
                    .child("全部還原"),
            )
            .child(
                div()
                    .id("github-btn")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px_4()
                    .py(px(10.0))
                    .rounded(px(2.0))
                    .bg(rgba(SLEEK_PANEL_STRONG))
                    .border_1()
                    .border_color(rgba(SLEEK_BORDER))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_SILVER))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgba(SLEEK_ITEM_HOVER))
                            .border_color(rgba(SLEEK_BORDER_HOVER))
                            .text_color(rgb(TEXT_WHITE))
                    })
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.open_url(REPO_URL);
                    }))
                    .child("GitHub 專案 ↗"),
            )
            .child(
                div()
                    .id("apply-btn")
                    .flex_1()
                    .px_5()
                    .py(px(10.0))
                    .rounded(px(2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if can_apply {
                        rgb(HUD_VIRUS_GREEN)
                    } else {
                        rgba(SLEEK_PANEL)
                    })
                    .border_1()
                    .border_color(if can_apply {
                        rgb(0x82db60)
                    } else {
                        rgba(SLEEK_BORDER)
                    })
                    .text_sm()
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(if can_apply {
                        rgb(TEXT_WHITE)
                    } else {
                        rgb(TEXT_MUTED)
                    })
                    .when(can_apply, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(rgb(HUD_VIRUS_GREEN_HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_execute(false, cx);
                            }))
                    })
                    .child(if self.busy {
                        format!("安裝中… {}%", (pct * 100.0).round() as u32)
                    } else {
                        "套用變更".to_string()
                    }),
            )
    }

    /// Unturned Sleek 底部狀態列（附原版 HUD 載入進度條、一鍵啟動遊戲、浮動紀錄抽屜開關）
    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (latest_text, latest_kind) = self.latest_log();
        let latest_owned = latest_text.to_string();
        let pct = if self.progress_total > 0 {
            ((self.progress_done as f32) / (self.progress_total as f32)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let (badge_icon, accent, border_col) = if self.busy {
            ("⟳", HUD_VIRUS_GREEN, rgb(HUD_VIRUS_GREEN))
        } else {
            match latest_kind {
                LogKind::Success => ("✓", HUD_VIRUS_GREEN, rgb(HUD_VIRUS_GREEN)),
                LogKind::Warn => ("!", HUD_FOOD_ORANGE, rgb(HUD_FOOD_ORANGE)),
                LogKind::Error => ("✕", HUD_HEALTH_RED, rgb(HUD_HEALTH_RED)),
                LogKind::Info => ("●", HUD_WATER_BLUE, rgba(SLEEK_BORDER)),
            }
        };

        let show_launch = !self.busy && self.game_valid && self.status.any_installed();
        let log_count = self.logs.len();

        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py(px(10.0))
            .rounded(px(2.0))
            .bg(rgba(SLEEK_PANEL_STRONG))
            .border_1()
            .border_color(border_col)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(2.0))
                                    .bg(rgb(accent))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(rgb(TEXT_WHITE))
                                    .child(badge_icon),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(if latest_kind == LogKind::Info && !self.busy {
                                        FontWeight::NORMAL
                                    } else {
                                        FontWeight::BOLD
                                    })
                                    .text_color(if latest_kind == LogKind::Info && !self.busy {
                                        rgb(TEXT_SILVER)
                                    } else {
                                        rgb(TEXT_WHITE)
                                    })
                                    .child(latest_owned),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(show_launch, |el| {
                                el.child(
                                    div()
                                        .id("launch-game-btn")
                                        .whitespace_nowrap()
                                        .px_3()
                                        .py(px(5.0))
                                        .rounded(px(2.0))
                                        .bg(rgb(0x285419))
                                        .border_1()
                                        .border_color(rgb(0x82db60))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(TEXT_WHITE))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(HUD_VIRUS_GREEN)))
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.open_url(STEAM_LAUNCH_URL);
                                        }))
                                        .child("▶ 啟動 Unturned"),
                                )
                            })
                            .child(
                                div()
                                    .id("toggle-logs-btn")
                                    .whitespace_nowrap()
                                    .px_2()
                                    .py(px(5.0))
                                    .rounded(px(2.0))
                                    .bg(rgba(SLEEK_ITEM))
                                    .border_1()
                                    .border_color(rgba(SLEEK_BORDER))
                                    .text_xs()
                                    .text_color(rgb(TEXT_SILVER))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgba(SLEEK_ITEM_HOVER))
                                            .border_color(rgba(SLEEK_BORDER_HOVER))
                                            .text_color(rgb(TEXT_WHITE))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_log_drawer = !this.show_log_drawer;
                                        cx.notify();
                                    }))
                                    .child(format!("詳細紀錄 ({log_count}) ▴")),
                            ),
                    ),
            )
            // Unturned 原版 HUD 載入進度條
            .when(self.busy, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(7.0))
                        .rounded(px(2.0))
                        .bg(rgba(SLEEK_INPUT))
                        .border_1()
                        .border_color(rgba(SLEEK_BORDER))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(pct))
                                .bg(rgb(HUD_VIRUS_GREEN)),
                        ),
                )
            })
    }

    /// 浮動 Sleek 操作紀錄抽屜（不擠壓主介面、免拉視窗）
    fn render_log_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("log-drawer-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x000000aa))
            .flex()
            .flex_col()
            .justify_end()
            .p_4()
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_log_drawer = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("log-drawer-sheet")
                    .w_full()
                    .h(px(340.0))
                    .flex()
                    .flex_col()
                    .rounded(px(2.0))
                    .bg(rgba(SLEEK_PANEL_STRONG))
                    .border_1()
                    .border_color(rgba(SLEEK_BORDER_HOVER))
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(rgba(SLEEK_BORDER))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_WHITE))
                                            .child("操作紀錄"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!(
                                                "共 {} 筆（最新在最上方）",
                                                self.logs.len()
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("copy-logs-btn")
                                            .whitespace_nowrap()
                                            .px_2()
                                            .py(px(4.0))
                                            .rounded(px(2.0))
                                            .bg(rgba(SLEEK_ITEM))
                                            .border_1()
                                            .border_color(rgba(SLEEK_BORDER))
                                            .text_xs()
                                            .text_color(if self.copied_logs_hint {
                                                rgb(0x88e066)
                                            } else {
                                                rgb(TEXT_SILVER)
                                            })
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgba(SLEEK_ITEM_HOVER))
                                                    .border_color(rgba(SLEEK_BORDER_HOVER))
                                                    .text_color(rgb(TEXT_WHITE))
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_copy_logs(cx);
                                            }))
                                            .child(if self.copied_logs_hint {
                                                "已複製 ✓"
                                            } else {
                                                "複製全部"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("close-logs-btn")
                                            .whitespace_nowrap()
                                            .px_2()
                                            .py(px(4.0))
                                            .rounded(px(2.0))
                                            .bg(rgba(SLEEK_ITEM))
                                            .border_1()
                                            .border_color(rgba(SLEEK_BORDER_HOVER))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_WHITE))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(SLEEK_ITEM_HOVER)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_log_drawer = false;
                                                cx.notify();
                                            }))
                                            .child("收合 ▾"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("log-drawer-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .track_scroll(&self.log_scroll)
                            .p_3()
                            .bg(rgba(SLEEK_INPUT))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children(self.logs.iter().rev().map(|line| {
                                let (dot, color) = match line.kind {
                                    LogKind::Info => ("•", rgb(TEXT_SILVER)),
                                    LogKind::Success => ("✓", rgb(0x88e066)),
                                    LogKind::Warn => ("!", rgb(HUD_FOOD_ORANGE)),
                                    LogKind::Error => ("✕", rgb(0xff6b6b)),
                                };
                                div()
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .px_2()
                                    .py(px(4.0))
                                    .rounded(px(2.0))
                                    .bg(rgba(0x181c1caa))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!("#{:02}", line.seq)),
                                    )
                                    .child(
                                        div().flex_shrink_0().text_xs().text_color(color).child(dot),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(color)
                                            .child(line.text.clone()),
                                    )
                            })),
                    ),
            )
    }
}

impl Render for InstallerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .bg(rgb(0x121818))
            .font_family(self.ui_font.clone())
            .text_color(rgb(TEXT_WHITE))
            .overflow_hidden()
            // 全版 Unturned 低多邊形方塊島嶼主選單背景
            .child(
                img(self.bg_image.clone())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            // 柔和暗化遮罩，讓實景透出來同時確保文字清晰
            .child(div().absolute().inset_0().bg(rgba(0x080c0c42)))
            // 主內容區（漂浮在實景之上的 Unturned Sleek UI 方塊面板）
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(10.0))
                    .p_4()
                    .child(self.render_title_box())
                    .child(self.render_path_box(cx))
                    .child(self.render_modules_box(cx))
                    .child(self.render_actions(cx))
                    .child(self.render_status_bar(cx)),
            )
            .when(self.show_log_drawer, |el| {
                el.child(self.render_log_drawer(cx))
            })
    }
}

pub fn run() {
    gpui::Application::new().run(|cx: &mut App| {
        let _ = cx.text_system().add_fonts(vec![
            Cow::Borrowed(FONT_LIBERATION_REGULAR),
            Cow::Borrowed(FONT_LIBERATION_BOLD),
        ]);
        let bounds = gpui::Bounds::centered(None, gpui::size(px(820.0), px(720.0)), cx);
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(
                    format!(
                        "UNTURNED 台灣繁體中文漢化安裝程式 v{}",
                        env!("CARGO_PKG_VERSION")
                    )
                    .into(),
                ),
                ..Default::default()
            }),
            is_resizable: true,
            is_minimizable: true,
            window_min_size: Some(gpui::size(px(720.0), px(680.0))),
            ..Default::default()
        };

        cx.open_window(options, |_, cx| cx.new(InstallerView::new))
            .expect("failed to open installer window");
        cx.activate(true);
    });
}
