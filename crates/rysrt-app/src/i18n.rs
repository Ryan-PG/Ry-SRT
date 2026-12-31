#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fa,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("fa") {
            Self::Fa
        } else {
            Self::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fa => "fa",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Self::Fa)
    }
}

pub struct Strings {
    pub spoken_language: &'static str,
    pub translate_to: &'static str,
    pub off: &'static str,
    pub generate_subtitles: &'static str,
    pub drop_prompt: &'static str,
    pub browse_file: &'static str,
    pub record_mic: &'static str,
    pub open_subtitle: &'static str,
    pub open_folder: &'static str,
    pub new_file: &'static str,
    pub retry: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub stop: &'static str,
    pub cancel: &'static str,
    pub back: &'static str,
    pub settings_title: &'static str,
    pub models_title: &'static str,
    pub mic_title: &'static str,
    pub ui_language: &'static str,
    pub theme_label: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub theme_system: &'static str,
    pub threads_label: &'static str,
    pub beam_label: &'static str,
    pub low_cpu_label: &'static str,
    pub compact_mode_label: &'static str,
    pub reset_defaults: &'static str,
    pub import_model: &'static str,
    pub download: &'static str,
    pub delete: &'static str,
    pub installed: &'static str,
    pub start_recording: &'static str,
    pub stop_recording: &'static str,
    pub save_srt: &'static str,
    pub save_txt: &'static str,
    pub model_offline_ready: &'static str,
    pub model_missing: &'static str,
    pub stage_decoding: &'static str,
    pub stage_loading: &'static str,
    pub stage_transcribing: &'static str,
    pub stage_paused: &'static str,
    pub stage_done: &'static str,
    pub left_suffix: &'static str,
}

pub const EN: Strings = Strings {
    spoken_language: "Spoken language",
    translate_to: "Translate to",
    off: "Off",
    generate_subtitles: "Generate subtitles",
    drop_prompt: "Drop video or audio here, or click to browse",
    browse_file: "Choose file…",
    record_mic: "Record microphone",
    open_subtitle: "Open subtitle",
    open_folder: "Open folder",
    new_file: "New file",
    retry: "Retry",
    pause: "Pause",
    resume: "Resume",
    stop: "Stop",
    cancel: "Cancel",
    back: "Back",
    settings_title: "Settings",
    models_title: "Models (TinyASR)",
    mic_title: "Live Microphone",
    ui_language: "Interface language",
    theme_label: "Theme",
    theme_dark: "Dark",
    theme_light: "Light",
    theme_system: "System",
    threads_label: "CPU threads",
    beam_label: "Beam width",
    low_cpu_label: "Low CPU mode",
    compact_mode_label: "Compact mode",
    reset_defaults: "Reset defaults",
    import_model: "Import .tzf…",
    download: "Download",
    delete: "Delete",
    installed: "Installed",
    start_recording: "Start recording",
    stop_recording: "Stop & finalize",
    save_srt: "Save SRT",
    save_txt: "Save TXT",
    model_offline_ready: "TinyASR · Offline",
    model_missing: "Model missing · Setup",
    stage_decoding: "Decoding audio",
    stage_loading: "Loading model",
    stage_transcribing: "Transcribing",
    stage_paused: "Paused",
    stage_done: "Done",
    left_suffix: "left",
};

pub const FA: Strings = Strings {
    spoken_language: "زبان گفتار",
    translate_to: "ترجمه به",
    off: "خاموش",
    generate_subtitles: "تولید زیرنویس",
    drop_prompt: "فایل ویدیو یا صوت را اینجا رها کنید یا کلیک کنید",
    browse_file: "انتخاب فایل…",
    record_mic: "ضبط از میکروفون",
    open_subtitle: "باز کردن زیرنویس",
    open_folder: "باز کردن پوشه",
    new_file: "فایل جدید",
    retry: "تلاش مجدد",
    pause: "توقف موقت",
    resume: "ادامه",
    stop: "توقف",
    cancel: "لغو",
    back: "بازگشت",
    settings_title: "تنظیمات",
    models_title: "مدل‌ها (TinyASR)",
    mic_title: "ضبط زنده میکروفون",
    ui_language: "زبان رابط کاربری",
    theme_label: "پوسته",
    theme_dark: "تیره",
    theme_light: "روشن",
    theme_system: "سیستم",
    threads_label: "رشته‌های پردازنده",
    beam_label: "پهنای جستجو (Beam)",
    low_cpu_label: "حالت مصرف کم CPU",
    compact_mode_label: "حالت فشرده",
    reset_defaults: "بازنشانی پیش‌فرض‌ها",
    import_model: "وارد کردن فایل .tzf…",
    download: "دانلود",
    delete: "حذف",
    installed: "نصب‌شده",
    start_recording: "شروع ضبط",
    stop_recording: "توقف و ذخیره",
    save_srt: "ذخیره SRT",
    save_txt: "ذخیره TXT",
    model_offline_ready: "TinyASR · آفلاین",
    model_missing: "مدل نصب نیست · تنظیم",
    stage_decoding: "در حال استخراج صدا",
    stage_loading: "در حال بارگذاری مدل",
    stage_transcribing: "در حال تبدیل گفتار",
    stage_paused: "متوقف شده",
    stage_done: "انجام شد",
    left_suffix: "مانده",
};

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Fa => &FA,
    }
}
