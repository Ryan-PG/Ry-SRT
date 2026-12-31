#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod i18n;

use clap::{Parser, Subcommand};
use i18n::{Lang, strings};
use rysrt_core::media::{
    AudioPlayer, TimedCue, decode_audio_f32, extract_thumbnail, extract_waveform, find_ffmpeg,
    probe_duration, transcribe_file_controlled, transcribe_preview_cues,
};
use rysrt_core::models::{
    CATALOG, SILERO_VAD_NAME, fetch_model, import_model, model_languages, valid_model_file,
};
use rysrt_core::queue::{JobStatus, QueueStore};
use rysrt_core::recorder::{MicRecorder, list_input_devices};
use rysrt_core::settings::{AppSettings, resolve_data_dirs};
use rysrt_core::status::{
    ControlCommand, STATUS_SCHEMA_VERSION, StatusSnapshot, clear_worker_lock, now_iso8601,
    poll_control_commands, read_status_safe, send_control_command, write_status_atomic,
    write_worker_lock,
};
use rysrt_core::translate::{
    TranslateConfig, TranslateError, translate_srt_file, translate_srt_file_controlled,
};
use slint::{ComponentHandle, ModelRc, PhysicalPosition, VecModel};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

slint::include_modules!();

#[derive(Parser, Debug)]
#[command(name = "rysrt", version, about = "RySRT offline subtitle generator")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Optional media or subtitle file to open directly in the main window
    file: Option<PathBuf>,

    /// Smoke test: build the window and exit cleanly
    #[arg(long)]
    smoke_test: bool,
    /// Write diagnostic paths to <file> and exit
    #[arg(long)]
    paths: Option<PathBuf>,
    /// Capture a deterministic screenshot to the given PNG path and exit
    #[arg(long)]
    demo_screenshot: Option<PathBuf>,
    /// Demo state for screenshot
    #[arg(long, default_value = "selected")]
    state: String,
    /// Render Persian RTL strings
    #[arg(long)]
    rtl: bool,
    /// Render Light theme
    #[arg(long)]
    light: bool,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Generate subtitles for one or more media files
    Generate {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[arg(long)]
        language: Option<String>,
        #[arg(long, default_value = "srt")]
        format: String,
        #[arg(long = "translate-to")]
        translate_to: Option<String>,
        #[arg(long)]
        compact: bool,
    },
    /// Translate an existing SRT file (currently deferred)
    Translate {
        file: PathBuf,
        #[arg(long, default_value = "fa")]
        target: String,
    },
    /// Read current job status
    Status {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        watch: bool,
    },
    /// Pause an active job
    Pause {
        #[arg(long)]
        job: String,
    },
    /// Resume a paused job
    Resume {
        #[arg(long)]
        job: String,
    },
    /// Cancel an active job
    Cancel {
        #[arg(long)]
        job: String,
    },
    /// Open output subtitle for a known job
    OpenOutput {
        #[arg(long)]
        job: String,
    },
    /// Manage or list models
    Models {
        #[command(subcommand)]
        action: ModelsCmd,
    },
    /// Manage OS file-manager shell integration
    Shell {
        #[command(subcommand)]
        action: ShellCmd,
    },
}

#[derive(Subcommand, Debug)]
enum ShellCmd {
    /// Install per-user context menu actions
    Install,
    /// Detect installed context menu actions
    Detect,
    /// Repair per-user context menu actions
    Repair,
    /// Remove RySRT context menu actions
    Remove,
}

#[derive(Subcommand, Debug)]
enum ModelsCmd {
    /// List available and installed models
    List {
        #[arg(long)]
        json: bool,
    },
}

fn format_duration(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn open_in_os(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
}

fn apply_language(ui: &MainWindow, lang: Lang) {
    let s = strings(lang);
    ui.set_is_rtl(lang.is_rtl());
    ui.set_setting_ui_lang(lang.code().into());
    ui.set_lbl_spoken(s.spoken_language.into());
    ui.set_lbl_translate(s.translate_to.into());
    ui.set_translate_to(s.off.into());
    ui.set_lbl_generate(s.generate_subtitles.into());
    ui.set_lbl_drop(s.drop_prompt.into());
    ui.set_lbl_record_mic(s.record_mic.into());
    ui.set_lbl_open_sub(s.open_subtitle.into());
    ui.set_lbl_open_folder(s.open_folder.into());
    ui.set_lbl_new_file(s.new_file.into());
    ui.set_lbl_retry(s.retry.into());
    ui.set_lbl_back(s.back.into());
    ui.set_lbl_settings(s.settings_title.into());
    ui.set_lbl_models(s.models_title.into());
    ui.set_lbl_mic(s.mic_title.into());
    ui.set_lbl_download(s.download.into());
    ui.set_lbl_delete(s.delete.into());
    ui.set_lbl_installed(s.installed.into());
    ui.set_lbl_import_model(s.import_model.into());
    ui.set_lbl_cancel(s.cancel.into());
    ui.set_lbl_reset(s.reset_defaults.into());
    ui.set_lbl_ui_lang(s.ui_language.into());
}

fn refresh_models(ui: &MainWindow, models_dir: &PathBuf, active_id: &str) {
    let vad_path = models_dir.join(SILERO_VAD_NAME);
    let model_path = models_dir.join(format!("{active_id}.tzf"));
    let vad_ok = valid_model_file(&vad_path);
    let active_ok = valid_model_file(&model_path) && vad_ok;
    ui.set_model_id(active_id.into());
    ui.set_model_ready(active_ok);
    let lang = if ui.get_is_rtl() { Lang::Fa } else { Lang::En };
    let s = strings(lang);
    let pack_label = CATALOG
        .iter()
        .find(|p| p.id == active_id)
        .map(|p| p.label)
        .unwrap_or(active_id);
    ui.set_model_label(
        if active_ok {
            format!("TinyASR · {active_id} ({pack_label})")
        } else {
            format!("{active_id} · {}", s.model_missing)
        }
        .into(),
    );

    if active_ok {
        if let Ok(langs) = model_languages(&model_path, &vad_path) {
            let mut list = vec![slint::SharedString::from("Auto")];
            list.extend(langs.into_iter().map(slint::SharedString::from));
            ui.set_available_languages(ModelRc::new(VecModel::from(list)));
        }
    }

    let items: Vec<ModelItem> = CATALOG
        .iter()
        .map(|pack| {
            let p = models_dir.join(format!("{}.tzf", pack.id));
            let installed = valid_model_file(&p);
            let size_text = if installed {
                let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                format!("{:.1} MiB · {}", bytes as f64 / 1_048_576.0, s.installed)
            } else {
                format!("{:.1} MiB", pack.approx_mib)
            };
            ModelItem {
                id: pack.id.into(),
                label: pack.label.into(),
                size_text: size_text.into(),
                installed,
                active: pack.id == active_id,
            }
        })
        .collect();
    ui.set_model_items(ModelRc::new(VecModel::from(items)));
}

struct AppState {
    data_dir: PathBuf,
    models_dir: PathBuf,
    settings: AppSettings,
    queue: QueueStore,
    selected_file: Option<PathBuf>,
    last_srt: Option<PathBuf>,
    cancel_flag: Option<Arc<AtomicBool>>,
    pause_flag: Option<Arc<AtomicBool>>,
    mic: Option<MicRecorder>,
    dictation_mic: Option<MicRecorder>,
    dictation_target_hwnd: isize,
    hotkey_stop: Option<Arc<AtomicBool>>,
    player: Option<AudioPlayer>,
    preview_cues: Arc<Mutex<Vec<TimedCue>>>,
    preview_cancel: Option<Arc<AtomicBool>>,
}

fn wire_app(
    ui: &MainWindow,
    data_dir: PathBuf,
    models_dir: PathBuf,
    initial_file: Option<PathBuf>,
) {
    let settings = AppSettings::load_or_migrate(&data_dir);
    let queue = QueueStore::load_and_recover(&data_dir);
    let ui_lang = Lang::from_code(&settings.ui_language);
    let active_model = settings.model.clone();
    let dark = settings.ui_theme != "light";

    ui.set_dark_mode(dark);
    ui.set_setting_theme(settings.ui_theme.clone().into());
    ui.set_setting_glass_opacity(settings.glass_opacity);
    ui.set_setting_threads(settings.threads as i32);
    ui.set_setting_beam(settings.beam as i32);
    ui.set_setting_compact_mode(settings.compact_mode.clone().into());
    ui.set_setting_dictation_hotkey(settings.dictation_hotkey.clone().into());
    ui.set_setting_dictation_mode(settings.dictation_mode.clone().into());
    ui.set_setting_shell_menu(settings.shell_context_menu);
    ui.set_setting_shell_lang(settings.shell_default_language.clone().into());
    ui.set_setting_mic_device(settings.mic_device.clone().into());
    ui.set_setting_mic_model(settings.mic_model.clone().into());
    let mut mic_devs = vec![slint::SharedString::from("System default")];
    for d in list_input_devices() {
        mic_devs.push(d.into());
    }
    ui.set_available_mic_devices(ModelRc::new(VecModel::from(mic_devs)));
    ui.set_setting_translate_base_url(settings.translate_base_url.clone().into());
    ui.set_setting_translate_api_key(settings.translate_api_key.clone().into());
    ui.set_setting_translate_model(settings.translate_model.clone().into());
    ui.set_setting_translate_target(settings.translate_target_lang.clone().into());
    ui.set_format_label(settings.output_format.clone().into());
    apply_language(ui, ui_lang);
    refresh_models(ui, &models_dir, &active_model);

    let initial_hotkey = settings.dictation_hotkey.clone();
    let initial_mode = settings.dictation_mode.clone();
    let dictation_enabled = settings.dictation_enabled;

    let state = Arc::new(Mutex::new(AppState {
        data_dir,
        models_dir,
        settings,
        queue,
        selected_file: None,
        last_srt: None,
        cancel_flag: None,
        pause_flag: None,
        mic: None,
        dictation_mic: None,
        dictation_target_hwnd: 0,
        hotkey_stop: None,
        player: None,
        preview_cues: Arc::new(Mutex::new(Vec::new())),
        preview_cancel: None,
    }));

    let ui_weak = ui.as_weak();
    ui.on_close_clicked(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let _ = ui.hide();
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_minimize_clicked(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.window().set_minimized(true);
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_drag_window(move |dx, dy| {
        if let Some(ui) = ui_weak.upgrade() {
            let scale = ui.window().scale_factor();
            let pos = ui.window().position();
            ui.window().set_position(PhysicalPosition::new(
                pos.x + (dx * scale) as i32,
                pos.y + (dy * scale) as i32,
            ));
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_resize_window(move |dw, dh| {
        if let Some(ui) = ui_weak.upgrade() {
            let scale = ui.window().scale_factor();
            let sz = ui.window().size();
            let min_w = (460.0 * scale) as u32;
            let min_h = (480.0 * scale) as u32;
            let new_w = ((sz.width as i32) + (dw * scale) as i32).max(min_w as i32) as u32;
            let new_h = ((sz.height as i32) + (dh * scale) as i32).max(min_h as i32) as u32;
            ui.window().set_size(slint::PhysicalSize::new(new_w, new_h));
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_ui_lang(move |code| {
        let (mdir, active) = {
            let mut g = state_c.lock().unwrap();
            g.settings.ui_language = code.to_string();
            let _ = g.settings.save(&g.data_dir);
            (g.models_dir.clone(), g.settings.model.clone())
        };
        if let Some(ui) = ui_weak.upgrade() {
            apply_language(&ui, Lang::from_code(code.as_str()));
            refresh_models(&ui, &mdir, &active);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_theme(move |mode| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.ui_theme = mode.to_string();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_theme(mode.clone());
            ui.set_dark_mode(mode.as_str() != "light");
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_glass_opacity(move |op| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.glass_opacity = op;
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_glass_opacity(op);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_threads(move |th| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.threads = th.max(1) as usize;
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_threads(th);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_beam(move |bm| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.beam = bm.max(1) as usize;
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_beam(bm);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_compact_mode(move |cm| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.compact_mode = cm.to_string();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_compact_mode(cm);
        }
    });

    // Global dictation orb + hotkey (supports Sticky & Hold modes + target window lock)
    let orb = Rc::new(DictationOrbWindow::new().expect("dictation orb"));
    let orb_timer = Rc::new(slint::Timer::default());

    let start_dictation: Rc<dyn Fn()> = {
        let state_d = state.clone();
        let orb_d = orb.clone();
        let timer_d = orb_timer.clone();
        let ui_d = ui.as_weak();
        Rc::new(move || {
            let mut g = state_d.lock().unwrap();
            if g.dictation_mic.is_some() {
                return;
            }
            let target_hwnd = rysrt_platform::active_window_handle();
            let effective_model = if g.settings.mic_model.trim().is_empty()
                || g.settings.mic_model.eq_ignore_ascii_case("auto")
            {
                &g.settings.model
            } else {
                &g.settings.mic_model
            };
            let is_rtl = g.settings.ui_language == "fa";
            let mut model_path = g.models_dir.join(format!("{effective_model}.tzf"));
            if !model_path.is_file() {
                if let Some(found) = rysrt_core::models::CATALOG
                    .iter()
                    .map(|m| g.models_dir.join(format!("{}.tzf", m.id)))
                    .find(|p| valid_model_file(p))
                {
                    model_path = found;
                }
            }
            let vad_path = g.models_dir.join(SILERO_VAD_NAME);
            let out_dir = g.data_dir.join("subtitles");
            match MicRecorder::start(
                model_path,
                vad_path,
                g.settings.spoken_language.clone(),
                g.settings.beam,
                g.settings.threads,
                g.settings.mic_device.clone(),
                out_dir,
                g.settings.subtitle.clone(),
            ) {
                Ok(rec) => {
                    g.dictation_target_hwnd = target_hwnd;
                    g.dictation_mic = Some(rec);
                    let (wa_l, wa_t, wa_r, wa_b) = rysrt_platform::get_work_area();
                    let s = orb_d.window().scale_factor();
                    let pw = (440.0 * s) as i32;
                    let ph = (52.0 * s) as i32;
                    let x = wa_l + ((wa_r - wa_l) - pw) / 2;
                    let y = (wa_b - ph - (24.0 * s) as i32).max(wa_t);
                    orb_d.window().set_position(PhysicalPosition::new(x, y));
                    orb_d.set_is_rtl(is_rtl);
                    orb_d.set_live_text("".into());
                    let _ = orb_d.show();
                    rysrt_platform::restore_window_focus(target_hwnd);

                    let orb_w = orb_d.as_weak();
                    let st_t = state_d.clone();
                    timer_d.start(
                        slint::TimerMode::Repeated,
                        std::time::Duration::from_millis(80),
                        move || {
                            let snap = st_t
                                .lock()
                                .unwrap()
                                .dictation_mic
                                .as_ref()
                                .map(|m| m.snapshot());
                            if let (Some(snap), Some(o)) = (snap, orb_w.upgrade()) {
                                o.set_level((snap.level * 4.5).clamp(0.15, 1.0));
                                let live = if let Some(err) = snap.error {
                                    err
                                } else {
                                    let mut t = snap.committed_text;
                                    if !snap.partial_text.is_empty() {
                                        if !t.is_empty() {
                                            t.push(' ');
                                        }
                                        t.push_str(&snap.partial_text);
                                    }
                                    t
                                };
                                o.set_live_text(live.into());
                            }
                        },
                    );
                }
                Err(e) => {
                    if let Some(ui) = ui_d.upgrade() {
                        ui.set_error_message(e.into());
                    }
                }
            }
        })
    };

    let stop_dictation: Rc<dyn Fn()> = {
        let state_d = state.clone();
        let orb_d = orb.clone();
        let timer_d = orb_timer.clone();
        Rc::new(move || {
            let mut g = state_d.lock().unwrap();
            let Some(mut rec) = g.dictation_mic.take() else {
                return;
            };
            timer_d.stop();
            let _ = orb_d.hide();
            let hwnd = g.dictation_target_hwnd;
            drop(g);
            rec.stop();
            let snap = rec.snapshot();
            let text = if !snap.committed_text.trim().is_empty() {
                snap.committed_text
            } else {
                snap.partial_text
            };
            if !text.trim().is_empty() {
                let clean = text.trim();
                rysrt_platform::set_clipboard_text(clean);
                rysrt_platform::restore_window_focus(hwnd);
                std::thread::sleep(std::time::Duration::from_millis(75));
                rysrt_platform::send_paste_hotkey();
            }
        })
    };

    {
        let sd = stop_dictation.clone();
        orb.on_stop_clicked(move || sd());
    }

    thread_local! {
        static DICTATION_START: std::cell::RefCell<Option<Rc<dyn Fn()>>> = std::cell::RefCell::new(None);
        static DICTATION_STOP: std::cell::RefCell<Option<Rc<dyn Fn()>>> = std::cell::RefCell::new(None);
    }
    DICTATION_START.with(|slot| *slot.borrow_mut() = Some(start_dictation.clone()));
    DICTATION_STOP.with(|slot| *slot.borrow_mut() = Some(stop_dictation.clone()));

    let start_hotkey_listener = |hk: &str, mode: &str| {
        rysrt_platform::spawn_global_hotkey_listener(
            hk,
            mode,
            move || {
                let _ = slint::invoke_from_event_loop(|| {
                    DICTATION_START.with(|slot| {
                        if let Some(cb) = slot.borrow().as_ref() {
                            cb();
                        }
                    });
                });
            },
            move || {
                let _ = slint::invoke_from_event_loop(|| {
                    DICTATION_STOP.with(|slot| {
                        if let Some(cb) = slot.borrow().as_ref() {
                            cb();
                        }
                    });
                });
            },
        )
    };

    if dictation_enabled {
        let stop = start_hotkey_listener(&initial_hotkey, &initial_mode);
        state.lock().unwrap().hotkey_stop = Some(stop);
    }

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_dictation_hotkey(move |hk| {
        {
            let mut g = state_c.lock().unwrap();
            if let Some(old_stop) = g.hotkey_stop.take() {
                old_stop.store(true, Ordering::Relaxed);
            }
            g.settings.dictation_hotkey = hk.to_string();
            let _ = g.settings.save(&g.data_dir);
            if g.settings.dictation_enabled {
                let m = g.settings.dictation_mode.clone();
                g.hotkey_stop = Some(start_hotkey_listener(hk.as_str(), &m));
            }
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_dictation_hotkey(hk);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_dictation_mode(move |dm| {
        {
            let mut g = state_c.lock().unwrap();
            if let Some(old_stop) = g.hotkey_stop.take() {
                old_stop.store(true, Ordering::Relaxed);
            }
            g.settings.dictation_mode = dm.to_string();
            let _ = g.settings.save(&g.data_dir);
            if g.settings.dictation_enabled {
                let hk = g.settings.dictation_hotkey.clone();
                g.hotkey_stop = Some(start_hotkey_listener(&hk, dm.as_str()));
            }
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_dictation_mode(dm);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_shell_menu(move |enabled| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.shell_context_menu = enabled;
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_shell_menu(enabled);
        }
        std::thread::spawn(move || {
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = rysrt_platform::install_classic_shell(&exe);
                }
            } else {
                let _ = rysrt_platform::remove_classic_shell();
            }
        });
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_shell_lang(move |lang| {
        let clean = lang.trim().to_string();
        let val = if clean.is_empty() {
            "auto".to_string()
        } else {
            clean
        };
        {
            let mut g = state_c.lock().unwrap();
            g.settings.shell_default_language = val.clone();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_shell_lang(val.into());
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_mic_device(move |dev| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.mic_device = dev.to_string();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_mic_device(dev);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_change_mic_model(move |m| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.mic_model = m.to_string();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_mic_model(m);
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_refresh_mic_devices(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut devs = vec![slint::SharedString::from("System default")];
            for d in list_input_devices() {
                devs.push(d.into());
            }
            ui.set_available_mic_devices(ModelRc::new(VecModel::from(devs)));
        }
    });

    let state_c = state.clone();
    ui.on_change_translate_settings(move |base_url, api_key, model, target| {
        let mut g = state_c.lock().unwrap();
        g.settings.translate_base_url = base_url.to_string();
        g.settings.translate_api_key = api_key.to_string();
        g.settings.translate_model = model.to_string();
        g.settings.translate_target_lang = target.to_string();
        let _ = g.settings.save(&g.data_dir);
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_reset_settings_clicked(move || {
        let (mdir, active) = {
            let mut g = state_c.lock().unwrap();
            let lang = g.settings.ui_language.clone();
            let theme = g.settings.ui_theme.clone();
            g.settings = AppSettings::default();
            g.settings.ui_language = lang;
            g.settings.ui_theme = theme;
            let _ = g.settings.save(&g.data_dir);
            (g.models_dir.clone(), g.settings.model.clone())
        };
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_setting_threads(2);
            ui.set_setting_beam(4);
            ui.set_setting_compact_mode("auto".into());
            ui.set_setting_shell_menu(true);
            ui.set_setting_shell_lang("auto".into());
            ui.set_setting_mic_device("".into());
            ui.set_setting_mic_model("auto".into());
            ui.set_setting_translate_base_url("https://api.openai.com/v1".into());
            ui.set_setting_translate_api_key("".into());
            ui.set_setting_translate_model("gpt-4o-mini".into());
            ui.set_setting_translate_target("Persian".into());
            refresh_models(&ui, &mdir, &active);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_select_language(move |lang| {
        state_c.lock().unwrap().settings.spoken_language = lang.to_string();
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_spoken_language(lang);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_select_format(move |fmt| {
        {
            let mut g = state_c.lock().unwrap();
            g.settings.output_format = fmt.to_string();
            let _ = g.settings.save(&g.data_dir);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_format_label(fmt);
        }
    });

    let load_file: Rc<dyn Fn(PathBuf)> = {
        let state_l = state.clone();
        let ui_l = ui.as_weak();
        Rc::new(move |path: PathBuf| {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("media")
                .to_string();
            let is_srt = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("srt"))
                .unwrap_or(false);
            {
                let mut g = state_l.lock().unwrap();
                if let Some(p) = g.player.take() {
                    p.stop();
                }
                if let Some(c) = g.preview_cancel.take() {
                    c.store(true, Ordering::Relaxed);
                }
                g.preview_cues.lock().unwrap().clear();
                g.selected_file = Some(path.clone());
                if is_srt {
                    g.last_srt = Some(path.clone());
                }
            }
            if let Some(ui) = ui_l.upgrade() {
                ui.set_active_view("home".into());
                ui.set_has_file(true);
                ui.set_is_srt_file(is_srt);
                ui.set_has_srt_ready(is_srt);
                ui.set_is_complete(false);
                ui.set_is_playing(false);
                ui.set_is_drag_over(false);
                ui.set_live_caption("".into());
                ui.set_has_preview_image(false);
                ui.set_error_message("".into());
                ui.set_filename(name.into());
                ui.set_duration_text(if is_srt { "SRT" } else { "…" }.into());
            }
            if is_srt {
                return;
            }
            let ui_bg = ui_l.clone();
            let thumb_out =
                std::env::temp_dir().join(format!("rysrt_thumb_{}.png", std::process::id()));
            std::thread::spawn(move || {
                if let Some(ff) = find_ffmpeg() {
                    let dur = probe_duration(&path, &ff)
                        .map(format_duration)
                        .unwrap_or_else(|| "00:00".into());
                    let bars = extract_waveform(&path, &ff, 50);
                    let has_thumb = extract_thumbnail(&path, &ff, &thumb_out);
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_bg.upgrade() {
                            ui.set_duration_text(dur.into());
                            ui.set_waveform_bars(ModelRc::new(VecModel::from(bars)));
                            if has_thumb {
                                if let Ok(img) = slint::Image::load_from_path(&thumb_out) {
                                    ui.set_preview_image(img);
                                    ui.set_has_preview_image(true);
                                }
                            }
                        }
                    });
                }
            });
        })
    };

    if let Some(p) = initial_file {
        load_file(p);
    }

    {
        use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
        let ui_w = ui.as_weak();
        let lf = load_file.clone();
        ui.window().on_winit_window_event(move |_win, ev| {
            match ev {
                WindowEvent::HoveredFile(_) => {
                    if let Some(ui) = ui_w.upgrade() {
                        ui.set_is_drag_over(true);
                    }
                }
                WindowEvent::HoveredFileCancelled => {
                    if let Some(ui) = ui_w.upgrade() {
                        ui.set_is_drag_over(false);
                    }
                }
                WindowEvent::DroppedFile(path) => {
                    lf(path.clone());
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }

    let lf_browse = load_file.clone();
    ui.on_browse_clicked(move || {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Media",
                &[
                    "mp4", "mkv", "mov", "avi", "webm", "mp3", "wav", "m4a", "ogg", "flac", "aac",
                ],
            )
            .pick_file();
        if let Some(path) = picked {
            lf_browse(path);
        }
    });

    // Real audio/video preview playback + live synced captions
    let play_timer = Rc::new(slint::Timer::default());
    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    let play_timer_c = play_timer.clone();
    ui.on_play_clicked(move || {
        let mut g = state_c.lock().unwrap();
        if let Some(player) = &g.player {
            if !player.is_finished() {
                let playing = player.toggle_pause();
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_is_playing(playing);
                }
                return;
            }
            g.player = None;
        }
        let Some(media_path) = g.selected_file.clone() else {
            return;
        };
        let effective_model = if g.settings.mic_model.trim().is_empty()
            || g.settings.mic_model.eq_ignore_ascii_case("auto")
        {
            &g.settings.model
        } else {
            &g.settings.mic_model
        };
        let mut model_path = g.models_dir.join(format!("{effective_model}.tzf"));
        if !model_path.is_file() {
            if let Some(found) = rysrt_core::models::CATALOG
                .iter()
                .map(|m| g.models_dir.join(format!("{}.tzf", m.id)))
                .find(|p| valid_model_file(p))
            {
                model_path = found;
            }
        }
        let vad_path = g.models_dir.join(SILERO_VAD_NAME);
        let lang = g.settings.spoken_language.clone();
        let threads = g.settings.threads;
        let cues_arc = g.preview_cues.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(old_c) = g.preview_cancel.replace(cancel.clone()) {
            old_c.store(true, Ordering::Relaxed);
        }
        cues_arc.lock().unwrap().clear();
        drop(g);

        if let Some(ui) = ui_weak.upgrade() {
            ui.set_is_playing(true);
            ui.set_live_caption("…".into());
        }

        // Start background live cue transcription if model is ready
        if valid_model_file(&model_path) && valid_model_file(&vad_path) {
            let m_path = media_path.clone();
            let cues_bg = cues_arc.clone();
            let cancel_bg = cancel.clone();
            std::thread::spawn(move || {
                let _ = transcribe_preview_cues(
                    &m_path,
                    &model_path,
                    &vad_path,
                    &lang,
                    threads,
                    cancel_bg,
                    |cue| {
                        cues_bg.lock().unwrap().push(cue);
                    },
                );
            });
        }

        // Start caption sync timer on the main thread
        let ui_t = ui_weak.clone();
        let st_t = state_c.clone();
        let t_stop = play_timer_c.clone();
        play_timer_c.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(100),
            move || {
                let mut g = st_t.lock().unwrap();
                let Some(pl) = g.player.as_ref() else {
                    return;
                };
                if pl.is_finished() {
                    g.player = None;
                    t_stop.stop();
                    if let Some(ui) = ui_t.upgrade() {
                        ui.set_is_playing(false);
                        ui.set_live_caption("".into());
                    }
                    return;
                }
                let pos = pl.position_secs();
                let cues = g.preview_cues.lock().unwrap();
                let caption = cues
                    .iter()
                    .find(|c| pos >= c.start && pos <= c.end + 0.35)
                    .map(|c| c.text.clone())
                    .unwrap_or_default();
                if let Some(ui) = ui_t.upgrade() {
                    ui.set_live_caption(caption.into());
                }
            },
        );

        // Decode audio & start cpal playback
        let st_bg = state_c.clone();
        std::thread::spawn(move || {
            let Some(ff) = find_ffmpeg() else {
                return;
            };
            let Ok(samples) = decode_audio_f32(&media_path, &ff) else {
                return;
            };
            let Ok(player) = AudioPlayer::start(samples) else {
                return;
            };
            st_bg.lock().unwrap().player = Some(player);
        });
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_generate_clicked(move || {
        let (media_path, settings, mdir, ddir, job_id, filename, cancel_flag, pause_flag) = {
            let mut g = state_c.lock().unwrap();
            let Some(p) = g.selected_file.clone() else {
                return;
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let pause = Arc::new(AtomicBool::new(false));
            g.cancel_flag = Some(cancel.clone());
            g.pause_flag = Some(pause.clone());
            let m_name = g.settings.model.clone();
            let s_lang = g.settings.spoken_language.clone();
            let o_fmt = g.settings.output_format.clone();
            let job = g.queue.enqueue(p.clone(), m_name, s_lang, o_fmt);
            let _ = g.queue.save(&g.data_dir);
            (
                p,
                g.settings.clone(),
                g.models_dir.clone(),
                g.data_dir.clone(),
                job.id,
                job.filename,
                cancel,
                pause,
            )
        };

        if let Some(ui) = ui_weak.upgrade() {
            ui.set_is_working(true);
            ui.set_is_paused(false);
            ui.set_is_complete(false);
            ui.set_error_message("".into());
            ui.set_progress_value(0.02);
            ui.set_progress_percent(2);
            ui.set_stage_text("Loading model".into());
        }

        let ui_bg = ui_weak.clone();
        let state_bg = state_c.clone();
        std::thread::spawn(move || {
            let _ = write_worker_lock(&ddir, &job_id);
            let seq = Arc::new(Mutex::new(1_u64));
            let model_path = mdir.join(format!("{}.tzf", settings.model));
            let vad_path = mdir.join(SILERO_VAD_NAME);
            let ui_p = ui_bg.clone();
            let ddir_p = ddir.clone();
            let job_id_p = job_id.clone();
            let fname_p = filename.clone();
            let lang_p = settings.spoken_language.clone();
            let cancel_p = cancel_flag.clone();
            let pause_p = pause_flag.clone();
            let seq_p = seq.clone();

            let res = transcribe_file_controlled(
                &media_path,
                &model_path,
                &vad_path,
                &settings.spoken_language,
                settings.beam,
                settings.threads,
                &settings.subtitle,
                &settings.output_format,
                cancel_flag,
                pause_flag,
                &mut |ev| {
                    for cmd in poll_control_commands(&ddir_p) {
                        if cmd.job_id == job_id_p {
                            match cmd.action.as_str() {
                                "pause" => pause_p.store(true, Ordering::Relaxed),
                                "resume" => pause_p.store(false, Ordering::Relaxed),
                                "cancel" => cancel_p.store(true, Ordering::Relaxed),
                                _ => {}
                            }
                        }
                    }
                    let mut s = seq_p.lock().unwrap();
                    *s += 1;
                    let paused = pause_p.load(Ordering::Relaxed);
                    let pct = (ev.fraction * 100.0).round().clamp(0.0, 100.0) as u8;
                    let snap = StatusSnapshot {
                        schema_version: STATUS_SCHEMA_VERSION,
                        sequence: *s,
                        updated_at: now_iso8601(),
                        available: true,
                        active: true,
                        job_id: Some(job_id_p.clone()),
                        status: if paused { "paused" } else { "processing" }.into(),
                        stage: Some(ev.stage.to_lowercase().replace(' ', "_")),
                        filename: Some(fname_p.clone()),
                        progress: Some(pct),
                        remaining_seconds: None,
                        queue_size: 1,
                        source_language: Some(lang_p.clone()),
                        target_language: None,
                        model: Some("TinyASR".into()),
                        can_pause: !paused,
                        can_resume: paused,
                        can_cancel: true,
                        error_code: None,
                    };
                    let _ = write_status_atomic(&ddir_p, &snap);

                    let _ = slint::invoke_from_event_loop({
                        let ui_p = ui_p.clone();
                        move || {
                            if let Some(ui) = ui_p.upgrade() {
                                ui.set_stage_text(ev.stage.into());
                                ui.set_progress_value(ev.fraction);
                                ui.set_progress_percent(pct as i32);
                            }
                        }
                    });
                },
            );

            clear_worker_lock(&ddir);
            let final_status = match &res {
                Ok(out) if out.complete => "completed",
                Ok(_) => "cancelled",
                Err(_) => "failed",
            };
            let _ = write_status_atomic(
                &ddir,
                &StatusSnapshot {
                    schema_version: STATUS_SCHEMA_VERSION,
                    sequence: *seq.lock().unwrap() + 1,
                    updated_at: now_iso8601(),
                    available: true,
                    active: false,
                    job_id: Some(job_id.clone()),
                    status: final_status.into(),
                    stage: Some(final_status.into()),
                    filename: Some(filename),
                    progress: Some(100),
                    remaining_seconds: Some(0),
                    queue_size: 0,
                    source_language: Some(settings.spoken_language.clone()),
                    target_language: None,
                    model: Some("TinyASR".into()),
                    can_pause: false,
                    can_resume: false,
                    can_cancel: false,
                    error_code: res.as_ref().err().map(|e| e.to_string()),
                },
            );

            let _ = slint::invoke_from_event_loop(move || {
                let mut g = state_bg.lock().unwrap();
                if let Some(job) = g.queue.find_mut(&job_id) {
                    match &res {
                        Ok(out) => {
                            let srt_written = out.srt_path.is_file();
                            job.status = if out.complete {
                                JobStatus::Completed
                            } else {
                                JobStatus::Cancelled
                            };
                            job.progress = Some(100);
                            job.output_srt = if srt_written {
                                Some(out.srt_path.clone())
                            } else {
                                None
                            };
                            job.output_txt = out.txt_path.clone();
                        }
                        Err(e) => {
                            job.status = JobStatus::Failed;
                            job.error = Some(e.to_string());
                        }
                    }
                }
                let _ = g.queue.save(&ddir);
                drop(g);

                if let Some(ui) = ui_bg.upgrade() {
                    ui.set_is_working(false);
                    match res {
                        Ok(out) => {
                            if !out.complete {
                                ui.set_is_complete(false);
                                ui.set_has_srt_ready(false);
                                return;
                            }
                            let srt_written = out.srt_path.is_file();
                            let primary_path = if srt_written {
                                out.srt_path.clone()
                            } else if let Some(tp) = &out.txt_path {
                                tp.clone()
                            } else {
                                out.srt_path.clone()
                            };
                            let display_name = match (srt_written, &out.txt_path) {
                                (true, Some(tp)) => {
                                    let s = out
                                        .srt_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("subtitles.srt");
                                    let t = tp
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("subtitles.txt");
                                    format!("{s} + {t}")
                                }
                                (true, None) => out
                                    .srt_path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("subtitles.srt")
                                    .to_string(),
                                (false, Some(tp)) => tp
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("subtitles.txt")
                                    .to_string(),
                                (false, None) => "no speech detected".to_string(),
                            };
                            state_bg.lock().unwrap().last_srt = Some(primary_path);
                            ui.set_has_srt_ready(srt_written);
                            ui.set_is_complete(true);
                            ui.set_output_summary(
                                format!("{} cues → {}", out.cue_count, display_name).into(),
                            );
                        }
                        Err(e) => {
                            ui.set_error_message(e.to_string().into());
                        }
                    }
                }
            });
        });
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_pause_resume_clicked(move || {
        if let Some(flag) = &state_c.lock().unwrap().pause_flag {
            let next = !flag.load(Ordering::Relaxed);
            flag.store(next, Ordering::Relaxed);
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_is_paused(next);
            }
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_stop_clicked(move || {
        if let Some(flag) = &state_c.lock().unwrap().cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_stage_text(
                if ui.get_is_rtl() {
                    "در حال لغو…"
                } else {
                    "Cancelling…"
                }
                .into(),
            );
        }
    });

    let state_c = state.clone();
    ui.on_open_subtitle_clicked(move || {
        if let Some(srt) = &state_c.lock().unwrap().last_srt {
            open_in_os(srt);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_translate_srt_clicked(move || {
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let (srt_path, cfg) = {
            let mut g = state_c.lock().unwrap();
            let path = g
                .last_srt
                .clone()
                .filter(|p| {
                    p.extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.eq_ignore_ascii_case("srt"))
                        .unwrap_or(false)
                })
                .or_else(|| {
                    g.selected_file.clone().filter(|p| {
                        p.extension()
                            .and_then(|s| s.to_str())
                            .map(|s| s.eq_ignore_ascii_case("srt"))
                            .unwrap_or(false)
                    })
                });
            let Some(p) = path else {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_error_message("No .srt file available to translate.".into());
                }
                return;
            };
            g.cancel_flag = Some(cancel_flag.clone());
            let cfg = TranslateConfig {
                base_url: g.settings.translate_base_url.clone(),
                api_key: g.settings.translate_api_key.clone(),
                model: g.settings.translate_model.clone(),
                target_language: g.settings.translate_target_lang.clone(),
            };
            (p, cfg)
        };

        if let Some(ui) = ui_weak.upgrade() {
            ui.set_is_working(true);
            ui.set_is_paused(false);
            ui.set_is_complete(false);
            ui.set_error_message("".into());
            ui.set_progress_value(0.05);
            ui.set_progress_percent(5);
            ui.set_stage_text("Translating".into());
        }

        let ui_bg = ui_weak.clone();
        let st_bg = state_c.clone();
        std::thread::spawn(move || {
            let ui_p = ui_bg.clone();
            let res = translate_srt_file_controlled(&srt_path, &cfg, cancel_flag, |done, total| {
                let frac = if total > 0 {
                    (done as f32 / total as f32).clamp(0.05, 0.99)
                } else {
                    0.5
                };
                let pct = (frac * 100.0).round() as i32;
                let stage = format!("Translating {done}/{total}");
                let _ = slint::invoke_from_event_loop({
                    let ui_p = ui_p.clone();
                    move || {
                        if let Some(ui) = ui_p.upgrade() {
                            ui.set_stage_text(stage.into());
                            ui.set_progress_value(frac);
                            ui.set_progress_percent(pct);
                        }
                    }
                });
            });
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_bg.upgrade() {
                    ui.set_is_working(false);
                    match res {
                        Ok(out) => {
                            let name = out
                                .output_path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("translated.srt")
                                .to_string();
                            st_bg.lock().unwrap().last_srt = Some(out.output_path);
                            ui.set_is_complete(true);
                            ui.set_output_summary(
                                format!("{} cues → {}", out.cue_count, name).into(),
                            );
                        }
                        Err(TranslateError::Cancelled) => {}
                        Err(e) => {
                            ui.set_error_message(e.to_string().into());
                        }
                    }
                }
            });
        });
    });
    let state_c = state.clone();
    ui.on_open_folder_clicked(move || {
        let g = state_c.lock().unwrap();
        if let Some(srt) = &g.last_srt {
            if let Some(p) = srt.parent() {
                open_in_os(p);
            }
        } else if let Some(sel) = &g.selected_file {
            if let Some(p) = sel.parent() {
                open_in_os(p);
            }
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_download_model_clicked(move |id| {
        let mdir = state_c.lock().unwrap().models_dir.clone();
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_model_downloading(true);
            ui.set_downloading_model_id(id.clone());
            ui.set_model_download_progress(0.0);
            ui.set_model_download_status(format!("Downloading {id}…").into());
        }
        let ui_bg = ui_weak.clone();
        let st = state_c.clone();
        let id_str = id.to_string();
        std::thread::spawn(move || {
            let ui_p = ui_bg.clone();
            let r1 = fetch_model(&mdir, &format!("{id_str}.tzf"), |frac, msg| {
                let msg = msg.to_string();
                let _ = slint::invoke_from_event_loop({
                    let ui_p = ui_p.clone();
                    move || {
                        if let Some(ui) = ui_p.upgrade() {
                            ui.set_model_download_progress(frac);
                            ui.set_model_download_status(msg.into());
                        }
                    }
                });
            });
            let r2 = if r1.is_ok() {
                fetch_model(&mdir, SILERO_VAD_NAME, |_, _| {})
            } else {
                Ok(PathBuf::new())
            };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_bg.upgrade() {
                    ui.set_model_downloading(false);
                    ui.set_downloading_model_id("".into());
                    if let Err(e) = r1.and(r2) {
                        ui.set_error_message(e.to_string().into());
                    } else {
                        let mut g = st.lock().unwrap();
                        g.settings.model = id_str.clone();
                        let _ = g.settings.save(&g.data_dir);
                        drop(g);
                        refresh_models(&ui, &mdir, &id_str);
                    }
                }
            });
        });
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_import_model_clicked(move || {
        if let Some(src) = rfd::FileDialog::new()
            .add_filter("TinyASR Model", &["tzf", "onnx"])
            .pick_file()
        {
            let (mdir, active) = {
                let g = state_c.lock().unwrap();
                (g.models_dir.clone(), g.settings.model.clone())
            };
            match import_model(&src, &mdir) {
                Ok(_) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        refresh_models(&ui, &mdir, &active);
                    }
                }
                Err(e) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_error_message(e.to_string().into());
                    }
                }
            }
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_delete_model_clicked(move |id| {
        let (mdir, active) = {
            let g = state_c.lock().unwrap();
            (g.models_dir.clone(), g.settings.model.clone())
        };
        let _ = std::fs::remove_file(mdir.join(format!("{id}.tzf")));
        if let Some(ui) = ui_weak.upgrade() {
            refresh_models(&ui, &mdir, &active);
        }
    });

    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    ui.on_activate_model_clicked(move |id| {
        let mdir = {
            let mut g = state_c.lock().unwrap();
            g.settings.model = id.to_string();
            let _ = g.settings.save(&g.data_dir);
            g.models_dir.clone()
        };
        if let Some(ui) = ui_weak.upgrade() {
            refresh_models(&ui, &mdir, id.as_str());
        }
    });

    let mic_timer = Rc::new(slint::Timer::default());
    let ui_weak = ui.as_weak();
    let state_c = state.clone();
    let mic_timer_c = mic_timer.clone();
    ui.on_toggle_mic_clicked(move || {
        let mut g = state_c.lock().unwrap();
        if let Some(mut rec) = g.mic.take() {
            rec.stop();
            let snap = rec.snapshot();
            mic_timer_c.stop();
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_is_recording(false);
                ui.set_mic_level(0.0);
                ui.set_mic_cues_count(snap.cue_count as i32);
                if let Some(p) = snap.srt_path {
                    g.last_srt = Some(p);
                }
            }
            return;
        }
        let effective_model = if g.settings.mic_model.trim().is_empty()
            || g.settings.mic_model.eq_ignore_ascii_case("auto")
        {
            &g.settings.model
        } else {
            &g.settings.mic_model
        };
        let mut model_path = g.models_dir.join(format!("{effective_model}.tzf"));
        if !model_path.is_file() {
            if let Some(found) = rysrt_core::models::CATALOG
                .iter()
                .map(|m| g.models_dir.join(format!("{}.tzf", m.id)))
                .find(|p| valid_model_file(p))
            {
                model_path = found;
            }
        }
        let vad_path = g.models_dir.join(SILERO_VAD_NAME);
        let out_dir = g.data_dir.join("subtitles");
        match MicRecorder::start(
            model_path,
            vad_path,
            g.settings.spoken_language.clone(),
            g.settings.beam,
            g.settings.threads,
            g.settings.mic_device.clone(),
            out_dir,
            g.settings.subtitle.clone(),
        ) {
            Ok(rec) => {
                g.mic = Some(rec);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_is_recording(true);
                }
                let ui_t = ui_weak.clone();
                let st_t = state_c.clone();
                mic_timer_c.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(120),
                    move || {
                        let snap = st_t.lock().unwrap().mic.as_ref().map(|m| m.snapshot());
                        if let (Some(snap), Some(ui)) = (snap, ui_t.upgrade()) {
                            let secs = snap.elapsed_secs as u64;
                            ui.set_mic_timer(
                                format!(
                                    "{:02}:{:02}:{:02}",
                                    secs / 3600,
                                    (secs % 3600) / 60,
                                    secs % 60
                                )
                                .into(),
                            );
                            ui.set_mic_level(snap.level);
                            ui.set_mic_cues_count(snap.cue_count as i32);
                            let full = if snap.partial_text.is_empty() {
                                snap.committed_text
                            } else if snap.committed_text.is_empty() {
                                snap.partial_text
                            } else {
                                format!("{} {}", snap.committed_text, snap.partial_text)
                            };
                            ui.set_mic_transcript(full.into());
                        }
                    },
                );
            }
            Err(e) => {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_error_message(e.into());
                }
            }
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_copy_mic_clicked(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let txt = ui.get_mic_transcript();
            let clean = txt.trim();
            if !clean.is_empty() {
                rysrt_platform::set_clipboard_text(clean);
            }
        }
    });

    let state_c = state.clone();
    ui.on_save_mic_srt_clicked(move || {
        if let Some(srt) = &state_c.lock().unwrap().last_srt {
            if srt.is_file() {
                if let Some(dst) = rfd::FileDialog::new()
                    .add_filter("SubRip Subtitle", &["srt"])
                    .set_file_name("mic_subtitles.srt")
                    .save_file()
                {
                    let _ = std::fs::copy(srt, dst);
                }
            }
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_popout_compact_clicked(move || {
        let Ok(card) = CompactCardWindow::new() else {
            return;
        };
        let Ok(pill) = CompactPillWindow::new() else {
            return;
        };
        if let Some(main_ui) = ui_weak.upgrade() {
            card.set_filename(main_ui.get_filename());
            card.set_stage_text(main_ui.get_stage_text());
            card.set_percent(main_ui.get_progress_percent());
            card.set_progress(main_ui.get_progress_value());
            pill.set_percent(main_ui.get_progress_percent());
        }
        let card_w = card.as_weak();
        let pill_w = pill.as_weak();
        card.on_collapse_clicked(move || {
            if let Some(c) = card_w.upgrade() {
                let _ = c.hide();
            }
            if let Some(p) = pill_w.upgrade() {
                let _ = p.show();
            }
        });
        let card_w = card.as_weak();
        let pill_w = pill.as_weak();
        pill.on_expand_clicked(move || {
            if let Some(p) = pill_w.upgrade() {
                let _ = p.hide();
            }
            if let Some(c) = card_w.upgrade() {
                let _ = c.show();
            }
        });
        let main_w = ui_weak.clone();
        let card_w = card.as_weak();
        card.on_open_main_clicked(move || {
            if let Some(c) = card_w.upgrade() {
                let _ = c.hide();
            }
            if let Some(m) = main_w.upgrade() {
                let _ = m.show();
            }
        });
        let _ = card.show();
        std::mem::forget(Rc::new((card, pill)));
    });
}

fn save_snapshot<C: ComponentHandle>(win: &C, out_path: PathBuf) {
    let buf = win.window().take_snapshot().expect("snapshot");
    let img = image::RgbaImage::from_raw(buf.width(), buf.height(), buf.as_bytes().to_vec())
        .expect("rgba buffer");
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    img.save(&out_path).expect("save png");
}

fn run_cli_command(cmd: Commands, data_dir: PathBuf, models_dir: PathBuf) -> i32 {
    let settings = AppSettings::load_or_migrate(&data_dir);
    let vad_ok = valid_model_file(&models_dir.join(SILERO_VAD_NAME));
    let model_ok = valid_model_file(&models_dir.join(format!("{}.tzf", settings.model))) && vad_ok;

    match cmd {
        Commands::Status { json, watch } => {
            if watch {
                let mut last_seq = u64::MAX;
                loop {
                    let snap = read_status_safe(&data_dir, Some("TinyASR".into()), model_ok);
                    if snap.sequence != last_seq {
                        last_seq = snap.sequence;
                        let line = if json {
                            serde_json::to_string(&snap).unwrap_or_default()
                        } else {
                            format!(
                                "{} {} {:?}",
                                snap.status,
                                snap.progress.unwrap_or(0),
                                snap.filename
                            )
                        };
                        let mut out = std::io::stdout().lock();
                        if writeln!(out, "{line}").is_err() || out.flush().is_err() {
                            return 0;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            } else {
                let snap = read_status_safe(&data_dir, Some("TinyASR".into()), model_ok);
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&snap).unwrap_or_default()
                    );
                } else {
                    println!(
                        "status={} active={} job_id={}",
                        snap.status,
                        snap.active,
                        snap.job_id.as_deref().unwrap_or("-")
                    );
                }
                0
            }
        }
        Commands::Models { action } => match action {
            ModelsCmd::List { json } => {
                let list: Vec<serde_json::Value> = CATALOG
                    .iter()
                    .map(|p| {
                        let path = models_dir.join(format!("{}.tzf", p.id));
                        let installed = valid_model_file(&path);
                        serde_json::json!({
                            "id": p.id,
                            "label": p.label,
                            "approx_mib": p.approx_mib,
                            "installed": installed,
                            "active": p.id == settings.model,
                        })
                    })
                    .collect();
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&list).unwrap_or_default()
                    );
                } else {
                    for item in list {
                        println!("{}", item);
                    }
                }
                0
            }
        },
        Commands::Pause { job } => {
            if let Err(e) = send_control_command(
                &data_dir,
                &ControlCommand {
                    action: "pause".into(),
                    job_id: job,
                },
            ) {
                eprintln!("pause error: {e}");
                return 1;
            }
            0
        }
        Commands::Resume { job } => {
            if let Err(e) = send_control_command(
                &data_dir,
                &ControlCommand {
                    action: "resume".into(),
                    job_id: job,
                },
            ) {
                eprintln!("resume error: {e}");
                return 1;
            }
            0
        }
        Commands::Cancel { job } => {
            if let Err(e) = send_control_command(
                &data_dir,
                &ControlCommand {
                    action: "cancel".into(),
                    job_id: job,
                },
            ) {
                eprintln!("cancel error: {e}");
                return 1;
            }
            0
        }
        Commands::OpenOutput { job } => {
            let q = QueueStore::load_and_recover(&data_dir);
            if let Some(j) = q.find(&job) {
                if let Some(srt) = &j.output_srt {
                    open_in_os(srt);
                    return 0;
                }
            }
            eprintln!("No completed output found for job {job}");
            1
        }
        Commands::Translate { file, target } => {
            let cfg = TranslateConfig {
                base_url: settings.translate_base_url.clone(),
                api_key: settings.translate_api_key.clone(),
                model: settings.translate_model.clone(),
                target_language: if target.trim().is_empty() {
                    settings.translate_target_lang.clone()
                } else {
                    target
                },
            };
            match translate_srt_file(&file, &cfg, |done, total| {
                eprintln!("Translating {done}/{total} cues...");
            }) {
                Ok(out) => {
                    println!("{}", out.output_path.display());
                    0
                }
                Err(e) => {
                    eprintln!("translate error: {e}");
                    1
                }
            }
        }
        Commands::Shell { action } => match action {
            ShellCmd::Install | ShellCmd::Repair => {
                let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rysrt"));
                match rysrt_platform::install_classic_shell(&exe) {
                    Ok(()) => {
                        println!(
                            "Installed classic per-user shell actions for {}",
                            exe.display()
                        );
                        0
                    }
                    Err(e) => {
                        eprintln!("shell install error: {e}");
                        1
                    }
                }
            }
            ShellCmd::Detect => {
                let st = rysrt_platform::detect_classic_shell();
                println!(
                    "{}",
                    serde_json::json!({
                        "classic_installed": st.classic_installed,
                        "command": st.exe_path,
                    })
                );
                0
            }
            ShellCmd::Remove => {
                if let Err(e) = rysrt_platform::remove_classic_shell() {
                    eprintln!("shell remove error: {e}");
                    1
                } else {
                    println!("Removed RySRT classic shell actions.");
                    0
                }
            }
        },
        Commands::Generate {
            files,
            language,
            format,
            translate_to,
            compact,
        } => {
            let language = language
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if settings.shell_default_language.trim().is_empty() {
                        "auto".to_string()
                    } else {
                        settings.shell_default_language.clone()
                    }
                });
            if let Some(t) = translate_to {
                if !t.eq_ignore_ascii_case("off") && !t.is_empty() {
                    eprintln!(
                        "Note: translation (--translate-to {t}) is deferred and will be skipped."
                    );
                }
            }
            if !model_ok {
                eprintln!(
                    "Missing model {}. Run RySRT setup or download model first.",
                    settings.model
                );
                return 3;
            }
            let model_path = models_dir.join(format!("{}.tzf", settings.model));
            let vad_path = models_dir.join(SILERO_VAD_NAME);
            let mut q = QueueStore::load_and_recover(&data_dir);

            if compact {
                let Ok(card) = CompactCardWindow::new() else {
                    return 1;
                };
                let (wa_l, wa_t, wa_r, wa_b) = rysrt_platform::get_work_area();
                let scale = card.window().scale_factor();
                let card_w = (306.0 * scale) as i32;
                let card_h = (172.0 * scale) as i32;
                let margin = (20.0 * scale) as i32;
                card.window().set_position(PhysicalPosition::new(
                    (wa_r - card_w - margin).max(wa_l),
                    (wa_b - card_h - margin).max(wa_t),
                ));
                let first_name = files
                    .first()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("Media")
                    .to_string();
                card.set_is_rtl(settings.ui_language == "fa");
                card.set_filename(first_name.into());
                card.set_stage_text("Loading model".into());
                card.set_percent(2);
                card.set_progress(0.02);
                card.set_eta_text("".into());

                let cancel = Arc::new(AtomicBool::new(false));
                let pause = Arc::new(AtomicBool::new(false));

                let cw = card.as_weak();
                card.on_drag_window(move |dx, dy| {
                    if let Some(c) = cw.upgrade() {
                        let s = c.window().scale_factor();
                        let pos = c.window().position();
                        c.window().set_position(PhysicalPosition::new(
                            pos.x + (dx * s) as i32,
                            pos.y + (dy * s) as i32,
                        ));
                    }
                });

                let cw = card.as_weak();
                let pause_btn = pause.clone();
                card.on_pause_resume_clicked(move || {
                    let next = !pause_btn.load(Ordering::Relaxed);
                    pause_btn.store(next, Ordering::Relaxed);
                    if let Some(c) = cw.upgrade() {
                        c.set_is_paused(next);
                    }
                });

                let cancel_btn = cancel.clone();
                let cw = card.as_weak();
                card.on_stop_clicked(move || {
                    cancel_btn.store(true, Ordering::Relaxed);
                    if let Some(c) = cw.upgrade() {
                        c.set_stage_text("Cancelling…".into());
                        c.set_can_pause(false);
                    }
                });

                let first_file = files.first().cloned();
                card.on_open_main_clicked(move || {
                    if let Ok(exe) = std::env::current_exe() {
                        let mut cmd = std::process::Command::new(exe);
                        if let Some(f) = &first_file {
                            cmd.arg(f);
                        }
                        let _ = cmd.spawn();
                    }
                });

                let cw_bg = card.as_weak();
                let exit_code = Arc::new(std::sync::atomic::AtomicI32::new(0));
                let exit_bg = exit_code.clone();
                std::thread::spawn(move || {
                    for file in files {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let fname = file
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Media")
                            .to_string();
                        let _ = slint::invoke_from_event_loop({
                            let cw = cw_bg.clone();
                            move || {
                                if let Some(c) = cw.upgrade() {
                                    c.set_filename(fname.into());
                                    c.set_stage_text("Loading model".into());
                                    c.set_percent(2);
                                    c.set_progress(0.02);
                                }
                            }
                        });
                        let job = q.enqueue(
                            file.clone(),
                            settings.model.clone(),
                            language.clone(),
                            format.clone(),
                        );
                        let _ = q.save(&data_dir);
                        let _ = write_worker_lock(&data_dir, &job.id);
                        let res = transcribe_file_controlled(
                            &file,
                            &model_path,
                            &vad_path,
                            &language,
                            settings.beam,
                            settings.threads,
                            &settings.subtitle,
                            &format,
                            cancel.clone(),
                            pause.clone(),
                            &mut |ev| {
                                let pct = (ev.fraction * 100.0).round().clamp(0.0, 100.0) as u8;
                                let stg = ev.stage.clone();
                                let frac = ev.fraction;
                                let _ = slint::invoke_from_event_loop({
                                    let cw = cw_bg.clone();
                                    move || {
                                        if let Some(c) = cw.upgrade() {
                                            c.set_stage_text(stg.into());
                                            c.set_percent(pct as i32);
                                            c.set_progress(frac);
                                        }
                                    }
                                });
                            },
                        );
                        clear_worker_lock(&data_dir);
                        match res {
                            Ok(out) => {
                                let srt_written = out.srt_path.is_file();
                                if let Some(j) = q.find_mut(&job.id) {
                                    j.status = if out.complete {
                                        JobStatus::Completed
                                    } else {
                                        JobStatus::Cancelled
                                    };
                                    j.progress = Some(100);
                                    j.output_srt = if srt_written {
                                        Some(out.srt_path.clone())
                                    } else {
                                        None
                                    };
                                    j.output_txt = out.txt_path.clone();
                                }
                                let _ = q.save(&data_dir);
                            }
                            Err(e) => {
                                exit_bg.store(1, Ordering::Relaxed);
                                let err_msg = e.to_string();
                                let _ = slint::invoke_from_event_loop({
                                    let cw = cw_bg.clone();
                                    move || {
                                        if let Some(c) = cw.upgrade() {
                                            c.set_stage_text(err_msg.into());
                                            c.set_can_pause(false);
                                        }
                                    }
                                });
                                std::thread::sleep(std::time::Duration::from_millis(2500));
                                let _ = slint::invoke_from_event_loop(|| {
                                    let _ = slint::quit_event_loop();
                                });
                                return;
                            }
                        }
                    }
                    let done_label = if cancel.load(Ordering::Relaxed) {
                        "Cancelled"
                    } else {
                        "Done"
                    };
                    let _ = slint::invoke_from_event_loop({
                        let cw = cw_bg.clone();
                        move || {
                            if let Some(c) = cw.upgrade() {
                                c.set_stage_text(done_label.into());
                                c.set_percent(100);
                                c.set_progress(1.0);
                                c.set_can_pause(false);
                            }
                            slint::Timer::single_shot(
                                std::time::Duration::from_millis(1200),
                                || {
                                    let _ = slint::quit_event_loop();
                                },
                            );
                        }
                    });
                });

                let _ = card.show();
                let _ = slint::run_event_loop_until_quit();
                return exit_code.load(Ordering::Relaxed);
            }

            for file in files {
                let job = q.enqueue(
                    file.clone(),
                    settings.model.clone(),
                    language.clone(),
                    format.clone(),
                );
                let _ = q.save(&data_dir);
                let _ = write_worker_lock(&data_dir, &job.id);
                let cancel = Arc::new(AtomicBool::new(false));
                let pause = Arc::new(AtomicBool::new(false));
                let res = transcribe_file_controlled(
                    &file,
                    &model_path,
                    &vad_path,
                    &language,
                    settings.beam,
                    settings.threads,
                    &settings.subtitle,
                    &format,
                    cancel,
                    pause,
                    &mut |ev| {
                        let pct = (ev.fraction * 100.0).round() as u8;
                        let _ = write_status_atomic(
                            &data_dir,
                            &StatusSnapshot {
                                schema_version: STATUS_SCHEMA_VERSION,
                                sequence: pct as u64,
                                updated_at: now_iso8601(),
                                available: true,
                                active: true,
                                job_id: Some(job.id.clone()),
                                status: "processing".into(),
                                stage: Some(ev.stage.to_lowercase().replace(' ', "_")),
                                filename: Some(job.filename.clone()),
                                progress: Some(pct),
                                remaining_seconds: None,
                                queue_size: 1,
                                source_language: Some(language.clone()),
                                target_language: None,
                                model: Some("TinyASR".into()),
                                can_pause: true,
                                can_resume: false,
                                can_cancel: true,
                                error_code: None,
                            },
                        );
                    },
                );
                clear_worker_lock(&data_dir);
                match res {
                    Ok(out) => {
                        let st = if out.complete {
                            "completed"
                        } else {
                            "cancelled"
                        };
                        let _ = write_status_atomic(
                            &data_dir,
                            &StatusSnapshot {
                                schema_version: STATUS_SCHEMA_VERSION,
                                sequence: 101,
                                updated_at: now_iso8601(),
                                available: true,
                                active: false,
                                job_id: Some(job.id.clone()),
                                status: st.into(),
                                stage: Some(st.into()),
                                filename: Some(job.filename.clone()),
                                progress: Some(100),
                                remaining_seconds: Some(0),
                                queue_size: 0,
                                source_language: Some(language.clone()),
                                target_language: None,
                                model: Some("TinyASR".into()),
                                can_pause: false,
                                can_resume: false,
                                can_cancel: false,
                                error_code: None,
                            },
                        );
                        let srt_written = out.srt_path.is_file();
                        if let Some(j) = q.find_mut(&job.id) {
                            j.status = if out.complete {
                                JobStatus::Completed
                            } else {
                                JobStatus::Cancelled
                            };
                            j.progress = Some(100);
                            j.output_srt = if srt_written {
                                Some(out.srt_path.clone())
                            } else {
                                None
                            };
                            j.output_txt = out.txt_path.clone();
                        }
                        let _ = q.save(&data_dir);
                        if srt_written {
                            println!("{}", out.srt_path.display());
                        }
                        if let Some(tp) = &out.txt_path {
                            println!("{}", tp.display());
                        }
                    }
                    Err(e) => {
                        let _ = write_status_atomic(
                            &data_dir,
                            &StatusSnapshot {
                                schema_version: STATUS_SCHEMA_VERSION,
                                sequence: 101,
                                updated_at: now_iso8601(),
                                available: true,
                                active: false,
                                job_id: Some(job.id.clone()),
                                status: "failed".into(),
                                stage: Some("failed".into()),
                                filename: Some(job.filename.clone()),
                                progress: None,
                                remaining_seconds: None,
                                queue_size: 0,
                                source_language: Some(language.clone()),
                                target_language: None,
                                model: Some("TinyASR".into()),
                                can_pause: false,
                                can_resume: false,
                                can_cancel: false,
                                error_code: Some(e.to_string()),
                            },
                        );
                        eprintln!("Failed {}: {e}", file.display());
                        return 1;
                    }
                }
            }
            0
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os().len() > 1 {
        rysrt_platform::attach_parent_console();
    }
    if std::env::var_os("SLINT_BACKEND").is_none() {
        unsafe { std::env::set_var("SLINT_BACKEND", "winit-software") };
    }

    let cli = Cli::parse();
    let (data_dir, models_dir, portable) = resolve_data_dirs();

    if let Some(cmd) = cli.command {
        let code = run_cli_command(cmd, data_dir, models_dir);
        std::process::exit(code);
    }

    if let Some(paths_file) = cli.paths {
        let content = format!(
            "version: {}\nportable: {}\ndata folder: {}\nmodels folder: {}\n",
            env!("CARGO_PKG_VERSION"),
            portable,
            data_dir.display(),
            models_dir.display()
        );
        std::fs::write(paths_file, content)?;
        return Ok(());
    }

    if let Some(out_path) = cli.demo_screenshot {
        let _ = slint::BackendSelector::new()
            .renderer_name("software".into())
            .select();

        match cli.state.as_str() {
            "compact-card" => {
                let card = CompactCardWindow::new()?;
                card.set_is_rtl(cli.rtl);
                card.show()?;
                let cw = card.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(120), move || {
                    if let Some(c) = cw.upgrade() {
                        save_snapshot(&c, out_path);
                        let _ = c.hide();
                    }
                });
                card.run()?;
                return Ok(());
            }
            "compact-pill" => {
                let pill = CompactPillWindow::new()?;
                pill.show()?;
                let pw = pill.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(120), move || {
                    if let Some(p) = pw.upgrade() {
                        save_snapshot(&p, out_path);
                        let _ = p.hide();
                    }
                });
                pill.run()?;
                return Ok(());
            }
            other => {
                let ui = MainWindow::new()?;
                wire_app(&ui, data_dir, models_dir, None);
                if cli.rtl {
                    apply_language(&ui, Lang::Fa);
                }
                if cli.light {
                    ui.set_dark_mode(false);
                    ui.set_setting_theme("light".into());
                }
                match other {
                    "empty" => ui.set_has_file(false),
                    "working" => {
                        ui.set_has_file(true);
                        ui.set_model_ready(true);
                        ui.set_filename("Forest.mkv".into());
                        ui.set_duration_text("07:12".into());
                        ui.set_is_working(true);
                        ui.set_stage_text(
                            if cli.rtl {
                                "در حال تبدیل گفتار"
                            } else {
                                "Transcribing"
                            }
                            .into(),
                        );
                        ui.set_progress_percent(68);
                        ui.set_progress_value(0.68);
                        ui.set_eta_text(
                            if cli.rtl {
                                "02:34 مانده"
                            } else {
                                "02:34 left"
                            }
                            .into(),
                        );
                    }
                    "settings" => ui.set_active_view("settings".into()),
                    "models" => ui.set_active_view("models".into()),
                    _ => {
                        ui.set_has_file(true);
                        ui.set_model_ready(true);
                        ui.set_filename(
                            if cli.rtl {
                                "ایسلند.mp4"
                            } else {
                                "Iceland.mp4"
                            }
                            .into(),
                        );
                        ui.set_duration_text("04:32".into());
                        ui.set_spoken_language(if cli.rtl { "فارسی" } else { "English" }.into());
                    }
                }
                ui.show()?;
                let uw = ui.as_weak();
                slint::Timer::single_shot(std::time::Duration::from_millis(120), move || {
                    if let Some(u) = uw.upgrade() {
                        save_snapshot(&u, out_path);
                        let _ = u.hide();
                    }
                });
                ui.run()?;
                return Ok(());
            }
        }
    }

    let ui = MainWindow::new()?;
    wire_app(&ui, data_dir, models_dir, cli.file.clone());

    if cli.smoke_test {
        let uw = ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(150), move || {
            if let Some(u) = uw.upgrade() {
                let _ = u.hide();
                let _ = slint::quit_event_loop();
            }
        });
        ui.run()?;
        return Ok(());
    }

    if ui.get_setting_shell_menu() {
        std::thread::spawn(|| {
            if let Ok(exe) = std::env::current_exe() {
                let _ = rysrt_platform::ensure_classic_shell(&exe);
            }
        });
    }

    let ui_open = ui.as_weak();
    let tray_stop = rysrt_platform::spawn_tray_icon(
        move || {
            let uw = ui_open.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(u) = uw.upgrade() {
                    u.window().set_minimized(false);
                    let _ = u.show();
                }
            });
        },
        move || {
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
        },
    );

    ui.show()?;
    let hwnd = rysrt_platform::active_window_handle();
    rysrt_platform::apply_window_glass(hwnd);
    slint::run_event_loop_until_quit()?;
    tray_stop.store(true, Ordering::Relaxed);
    Ok(())
}
