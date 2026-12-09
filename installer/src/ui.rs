use crate::game;
use crate::pack::{self, Module};
use crate::patcher::{self, InstallStatus};
use gpui::{
    App, AsyncApp, ClipboardItem, Context, FontWeight, IntoElement, PathPromptOptions,
    ParentElement, Render, ScrollHandle, SharedString, Styled, WeakEntity, Window, div, prelude::*,
    px, relative, rgb, rgba,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REPO_URL: &str = "https://github.com/ko1596/Unturned-TW-Patch";
const STEAM_LAUNCH_URL: &str = "steam://rungameid/304930";
const LAUNCH_OPT: &str = "-Language=Tchinese";
const FONT_FAMILY: &str = "Microsoft JhengHei UI";

// Unturned Tactical Survival Dark Palette
const BG_APP: u32 = 0x0d1210;
const BG_PANEL: u32 = 0x151d19;
const BG_INPUT: u32 = 0x0e1411;
const BG_ROW_HOVER: u32 = 0x1c2822;
const BORDER_SUBTLE: u32 = 0x25352d;
const BORDER_STRONG: u32 = 0x355042;
const TEXT_PRIMARY: u32 = 0xeef5f0;
const TEXT_SECONDARY: u32 = 0x94a89d;
const TEXT_MUTED: u32 = 0x6b7f74;
const ACCENT_GREEN: u32 = 0x22c55e;
const ACCENT_GREEN_HOVER: u32 = 0x16a34a;
const ACCENT_MINT: u32 = 0x4ade80;
const ACCENT_AMBER: u32 = 0xfbbf24;
const ACCENT_RED: u32 = 0xf87171;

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
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let detected = game::find_game();
        let steam_lang = game::detect_steam_language();

        let mut view = Self {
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
                "未自動找到 Unturned 安裝位置，請點「瀏覽資料夾」手動選擇。",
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
            "已複製「-Language=Tchinese」到剪貼簿，可貼到 Steam → Unturned → 內容 → 啟動選項。",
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
                "開始套用變更，請稍候……"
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
                                    "全部還原完成（還原原檔 {} 個、移除 {} 個），已恢復為原版狀態。",
                                    summary.restored, summary.removed
                                ),
                                LogKind::Success,
                            );
                        } else {
                            let mut parts = Vec::new();
                            if summary.written > 0 {
                                parts.push(format!("寫入 {} 個繁體中文檔", summary.written));
                            }
                            if summary.backed_up > 0 {
                                parts.push(format!("備份原有檔案 {} 個", summary.backed_up));
                            }
                            if summary.restored > 0 {
                                parts.push(format!("還原原檔 {} 個", summary.restored));
                            }
                            if summary.removed > 0 {
                                parts.push(format!("移除 {} 個", summary.removed));
                            }
                            let detail = if parts.is_empty() {
                                "沒有需要變更的項目".to_string()
                            } else {
                                parts.join("、")
                            };
                            view.push_log(
                                format!("套用完成！{detail}。現在可以直接啟動 Unturned 遊玩了！"),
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

    fn render_header(&self) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_5()
            .py_3()
            .bg(rgb(BG_PANEL))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(42.0))
                            .h(px(42.0))
                            .rounded(px(10.0))
                            .bg(rgb(0x163022))
                            .border_2()
                            .border_color(rgb(ACCENT_MINT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_lg()
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(rgb(ACCENT_MINT))
                            .child("繁"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Unturned 台灣繁體中文漢化安裝程式"),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(0x1a3326))
                                            .border_1()
                                            .border_color(rgb(BORDER_STRONG))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(ACCENT_MINT))
                                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(format!(
                                        "對應遊戲 v{}  ·  共 {} 個語系檔  ·  中文優先雙語武器  ·  安全相容 BattlEye",
                                        pack::GAME_VERSION,
                                        pack::PACK_TOTAL_COUNT
                                    )),
                            ),
                    ),
            )
    }

    fn render_path_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let path_display = self
            .game_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "尚未偵測到 Unturned 遊戲資料夾".to_string());

        let (status_text, status_color) = if !self.game_valid {
            (
                "找不到 Unturned.exe，請點右側「瀏覽資料夾」選擇遊戲根目錄。".to_string(),
                rgb(ACCENT_RED),
            )
        } else if self.status.legacy_detected {
            (
                "已偵測到 Unturned  ·  發現舊版或手動安裝的繁體中文檔（點「套用變更」即可升級管理）"
                    .to_string(),
                rgb(ACCENT_AMBER),
            )
        } else {
            let labels = self.status.summary_labels();
            if labels.is_empty() {
                (
                    "已偵測到 Unturned（尚未安裝繁體中文漢化包）".to_string(),
                    rgb(ACCENT_MINT),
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
                        "已偵測到 Unturned  ·  目前已套用{}：{}",
                        ver,
                        labels.join("、")
                    ),
                    rgb(ACCENT_MINT),
                )
            }
        };

        let is_steam_tchinese = self.steam_lang.as_deref() == Some("tchinese");
        let steam_banner = if is_steam_tchinese {
            div()
                .flex()
                .items_center()
                .px_3()
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(rgba(0x16a34a22))
                .border_1()
                .border_color(rgba(0x4ade8044))
                .text_xs()
                .text_color(rgb(ACCENT_MINT))
                .child("Steam 介面語言：繁體中文（安裝後直接啟動遊戲即可生效）")
        } else {
            let lang_note = match self.steam_lang.as_deref() {
                Some(l) => {
                    format!("偵測到 Steam 語言為「{l}」，請在 Steam 啟動選項加入：{LAUNCH_OPT}")
                }
                None => format!("若 Steam 介面非繁體中文，請在遊戲啟動選項加入：{LAUNCH_OPT}"),
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(rgba(0xfbbf2418))
                .border_1()
                .border_color(rgba(0xfbbf2444))
                .child(div().flex_1().min_w_0().text_xs().text_color(rgb(ACCENT_AMBER)).child(lang_note))
                .child(
                    div()
                        .id("copy-launch-opt")
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px_2()
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .bg(rgb(0x2d2817))
                        .border_1()
                        .border_color(rgb(ACCENT_AMBER))
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ACCENT_AMBER))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x3f371e)))
                        .on_click(cx.listener(|this, _, _, cx| this.on_copy_launch_opt(cx)))
                        .child(if self.copied_hint {
                            "已複製 ✓"
                        } else {
                            "複製啟動參數"
                        }),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .p(px(14.0))
            .rounded(px(10.0))
            .bg(rgb(BG_PANEL))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ACCENT_MINT))
                            .child("遊戲位置"),
                    )
                    .child(
                        div()
                            .id("redetect-btn")
                            .px_2()
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .text_xs()
                            .text_color(if self.busy {
                                rgb(TEXT_MUTED)
                            } else {
                                rgb(TEXT_SECONDARY)
                            })
                            .when(!self.busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(rgb(BG_ROW_HOVER)).text_color(rgb(TEXT_PRIMARY)))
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
                            .px_3()
                            .py(px(7.0))
                            .rounded(px(7.0))
                            .bg(rgb(BG_INPUT))
                            .border_1()
                            .border_color(if self.game_valid {
                                rgb(BORDER_STRONG)
                            } else {
                                rgba(0xf8717188)
                            })
                            .text_xs()
                            .text_color(if self.game_path.is_some() {
                                rgb(TEXT_PRIMARY)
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
                            .py(px(7.0))
                            .rounded(px(7.0))
                            .bg(rgb(0x1f2b25))
                            .border_1()
                            .border_color(rgb(BORDER_STRONG))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if self.busy {
                                rgb(TEXT_MUTED)
                            } else {
                                rgb(TEXT_PRIMARY)
                            })
                            .when(!self.busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x283830)))
                                    .on_click(cx.listener(|this, _, _, cx| this.on_browse(cx)))
                            })
                            .child("瀏覽資料夾…"),
                    ),
            )
            .child(div().text_xs().text_color(status_color).child(status_text))
            .child(steam_banner)
    }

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
            .py(px(8.0))
            .rounded(px(8.0))
            .bg(if checked {
                rgba(0x22c55e14)
            } else {
                rgb(BG_INPUT)
            })
            .border_1()
            .border_color(if checked {
                rgba(0x4ade8066)
            } else {
                rgb(BORDER_SUBTLE)
            })
            .when(!self.busy, |el| {
                el.cursor_pointer()
                    .hover(|s| s.bg(rgb(BG_ROW_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_module(module, cx)))
            })
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(20.0))
                    .h(px(20.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if checked {
                        rgb(ACCENT_GREEN)
                    } else {
                        rgb(0x111915)
                    })
                    .border_1()
                    .border_color(if checked {
                        rgb(ACCENT_MINT)
                    } else {
                        rgb(BORDER_STRONG)
                    })
                    .text_xs()
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(rgb(0x052e16))
                    .child(if checked { "✓" } else { "" }),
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
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(module.title()),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(0x1e2a24))
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child(module.badge_label()),
                            )
                            .when(applied, |el| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(rgba(0x22c55e28))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ACCENT_MINT))
                                        .child("已安裝"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(module.description()),
                    ),
            )
    }

    fn render_modules_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .p(px(14.0))
            .rounded(px(10.0))
            .bg(rgb(BG_PANEL))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ACCENT_MINT))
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
            .gap_3()
            .child(
                div()
                    .id("restore-all-btn")
                    .px_4()
                    .py(px(10.0))
                    .rounded(px(8.0))
                    .bg(if can_restore {
                        rgb(0x24191b)
                    } else {
                        rgb(0x161b18)
                    })
                    .border_1()
                    .border_color(if can_restore {
                        rgba(0xf8717166)
                    } else {
                        rgb(BORDER_SUBTLE)
                    })
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if can_restore {
                        rgb(ACCENT_RED)
                    } else {
                        rgb(TEXT_MUTED)
                    })
                    .when(can_restore, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(rgb(0x362023)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_execute(true, cx);
                            }))
                    })
                    .child("全部還原"),
            )
            .child(
                div()
                    .id("github-btn")
                    .px_4()
                    .py(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(BG_PANEL))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .text_sm()
                    .text_color(rgb(TEXT_SECONDARY))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(BG_ROW_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.open_url(REPO_URL);
                    }))
                    .child("GitHub 專案 / 回報問題 ↗"),
            )
            .child(
                div()
                    .id("apply-btn")
                    .flex_1()
                    .px_5()
                    .py(px(10.0))
                    .rounded(px(8.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if can_apply {
                        rgb(ACCENT_GREEN)
                    } else {
                        rgb(0x1b2b22)
                    })
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if can_apply {
                        rgb(0x052e16)
                    } else {
                        rgb(TEXT_MUTED)
                    })
                    .when(can_apply, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(rgb(ACCENT_GREEN_HOVER)).text_color(rgb(TEXT_PRIMARY)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_execute(false, cx);
                            }))
                    })
                    .child(if self.busy {
                        format!("處理中… {}%", (pct * 100.0).round() as u32)
                    } else {
                        "套用變更".to_string()
                    }),
            )
    }

    /// 現代桌面安裝程式風格的狀態橫幅：永遠完整顯示最新結果、免拉視窗，
    /// 內嵌進度條＋一鍵啟動遊戲＋可展開的浮動詳細紀錄抽屜。
    fn render_status_banner(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (latest_text, latest_kind) = self.latest_log();
        let latest_owned = latest_text.to_string();
        let pct = if self.progress_total > 0 {
            ((self.progress_done as f32) / (self.progress_total as f32)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let (badge_icon, accent, bg_tint, border_tint) = if self.busy {
            ("⟳", ACCENT_MINT, rgba(0x22c55e14), rgba(0x4ade8055))
        } else {
            match latest_kind {
                LogKind::Success => ("✓", ACCENT_MINT, rgba(0x16a34a20), rgba(0x4ade8066)),
                LogKind::Warn => ("⚠", ACCENT_AMBER, rgba(0xfbbf2418), rgba(0xfbbf2455)),
                LogKind::Error => ("✕", ACCENT_RED, rgba(0xf8717118), rgba(0xf8717166)),
                LogKind::Info => ("●", TEXT_SECONDARY, rgba(0x151d19ff), rgba(0x25352dff)),
            }
        };

        let show_launch = !self.busy && self.game_valid && self.status.any_installed();
        let log_count = self.logs.len();

        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .rounded(px(10.0))
            .bg(bg_tint)
            .border_1()
            .border_color(border_tint)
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
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(11.0))
                                    .bg(rgb(BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(accent))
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
                                        FontWeight::SEMIBOLD
                                    })
                                    .text_color(if latest_kind == LogKind::Info && !self.busy {
                                        rgb(TEXT_SECONDARY)
                                    } else {
                                        rgb(TEXT_PRIMARY)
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
                                        .rounded(px(6.0))
                                        .bg(rgb(0x163324))
                                        .border_1()
                                        .border_color(rgb(ACCENT_MINT))
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(ACCENT_MINT))
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.bg(rgb(ACCENT_GREEN))
                                                .text_color(rgb(0x052e16))
                                        })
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
                                    .rounded(px(6.0))
                                    .bg(rgb(BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE))
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(rgb(BG_ROW_HOVER)).text_color(rgb(TEXT_PRIMARY))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_log_drawer = !this.show_log_drawer;
                                        cx.notify();
                                    }))
                                    .child(format!("詳細紀錄 ({log_count}) ▴")),
                            ),
                    ),
            )
            .when(self.busy, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(5.0))
                        .rounded(px(3.0))
                        .bg(rgb(0x1a2620))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(pct))
                                .rounded(px(3.0))
                                .bg(rgb(ACCENT_MINT)),
                        ),
                )
            })
    }

    /// 浮動底部抽屜（點擊背景或關閉即收合，最新紀錄在最上方，免拉動視窗大小）
    fn render_log_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("log-drawer-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x050807bb))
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
                    .rounded(px(12.0))
                    .bg(rgb(BG_PANEL))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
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
                            .border_color(rgb(BORDER_SUBTLE))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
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
                                            .px_2()
                                            .py(px(4.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(BG_INPUT))
                                            .border_1()
                                            .border_color(rgb(BORDER_SUBTLE))
                                            .text_xs()
                                            .text_color(if self.copied_logs_hint {
                                                rgb(ACCENT_MINT)
                                            } else {
                                                rgb(TEXT_SECONDARY)
                                            })
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(rgb(BG_ROW_HOVER))
                                                    .text_color(rgb(TEXT_PRIMARY))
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
                                            .px_2()
                                            .py(px(4.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(0x1f2b25))
                                            .border_1()
                                            .border_color(rgb(BORDER_STRONG))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgb(0x2b3c33)))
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
                            .bg(rgb(BG_INPUT))
                            .rounded_b(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .children(self.logs.iter().rev().map(|line| {
                                let (dot, color) = match line.kind {
                                    LogKind::Info => ("•", rgb(TEXT_SECONDARY)),
                                    LogKind::Success => ("✓", rgb(ACCENT_MINT)),
                                    LogKind::Warn => ("⚠", rgb(ACCENT_AMBER)),
                                    LogKind::Error => ("✕", rgb(ACCENT_RED)),
                                };
                                div()
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .px_2()
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(rgba(0x151d1988))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!("#{:02}", line.seq)),
                                    )
                                    .child(div().flex_shrink_0().text_xs().text_color(color).child(dot))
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
            .flex()
            .flex_col()
            .bg(rgb(BG_APP))
            .font_family(FONT_FAMILY)
            .text_color(rgb(TEXT_PRIMARY))
            .child(self.render_header())
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .p(px(14.0))
                    .child(self.render_path_card(cx))
                    .child(self.render_modules_card(cx))
                    .child(self.render_actions(cx))
                    .child(self.render_status_banner(cx)),
            )
            .when(self.show_log_drawer, |el| {
                el.child(self.render_log_drawer(cx))
            })
    }
}

pub fn run() {
    gpui::Application::new().run(|cx: &mut App| {
        let bounds = gpui::Bounds::centered(None, gpui::size(px(800.0), px(720.0)), cx);
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(
                    format!(
                        "Unturned 台灣繁體中文漢化安裝程式 v{}",
                        env!("CARGO_PKG_VERSION")
                    )
                    .into(),
                ),
                ..Default::default()
            }),
            is_resizable: true,
            is_minimizable: true,
            window_min_size: Some(gpui::size(px(700.0), px(670.0))),
            ..Default::default()
        };

        cx.open_window(options, |_, cx| cx.new(InstallerView::new))
            .expect("failed to open installer window");
        cx.activate(true);
    });
}
